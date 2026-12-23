//! glTF models: inspection and compilation to `.amesh.bin`, `.amat.bin`, `.aanim.bin` and textures; see
//! docs/features/models.md.

use std::collections::HashMap;
use std::path::Path;

use base64::Engine;
use gltf::{Document, Gltf, Node, Primitive, mesh::Mode};
use matma::{float3, float3x3, float4x4, quat};

use crate::aanim;
use crate::amesh::{self, Joint, Vertex};
use crate::hash::fnv1a64;
use crate::material::{AlphaMode, HeightMode, Material, TextureIds};
use crate::texture::ColorSpace;
use crate::vertex_colors;

/// A node's transform in its parent's space.
fn local(node: &Node<'_>) -> float4x4 {
    matrix(node.transform().matrix())
}

/// A glTF matrix: columns of four.
fn matrix(cols: [[f32; 4]; 4]) -> float4x4 {
    float4x4::from_cols(cols.map(Into::into))
}

fn transform_point(m: &float4x4, p: [f32; 3]) -> [f32; 3] {
    (*m * float3::from(p).extend(1.0)).xyz().to_array()
}

/// `v` at length 1, or zero when it has no direction: zero, or not finite as normals under a
/// transform that flattens an axis are.
fn unit(v: float3) -> [f32; 3] {
    let scale = 1.0 / v.length();
    if scale.is_finite() && scale > 0.0 {
        (v * scale).to_array()
    } else {
        [0.0; 3]
    }
}

/// `q` at length 1; `None` for zero.
fn unit_rotation(q: [f32; 4]) -> Option<[f32; 4]> {
    let q = quat::from_array(q);
    (q.length2() != 0.0).then(|| q.normalize().to_array())
}

/// Translation, rotation and scale of `m`, a mirrored one with a negative X scale. Not
/// matma's `decompose`, which has no answer for scales of about 0.01 and smaller. Skewed
/// axes are squared to X; see docs/features/locators.md.
fn decompose(m: &float4x4) -> aanim::Local {
    let basis = m.upper_left();
    let [x, y, z] = [0, 1, 2].map(|c| basis.col(c));
    let mut scale = float3::new(x.length(), y.length(), z.length());
    if basis.determinant() < 0.0 {
        scale.x = -scale.x;
    }
    let x = x / scale.x;
    let z = float3::from(unit(x.cross(y / scale.y)));
    let rotation = float3x3::from_cols([x, z.cross(x), z]);
    (
        m.col(3).xyz().to_array(),
        quat::from_mat3(rotation).normalize().to_array(),
        scale.to_array(),
    )
}

/// Whether `file` is a model assetc reads (`*.gltf`, `*.glb`, any case).
pub fn is_model(file: &Path) -> bool {
    file.extension().is_some_and(|ext| {
        ["gltf", "glb"]
            .iter()
            .any(|known| ext.eq_ignore_ascii_case(known))
    })
}

fn parse(data: &[u8]) -> Result<Gltf, String> {
    Gltf::from_slice(data).map_err(|e| format!("not a valid glTF file: {e}"))
}

/// Inspector rows for the glTF in `data`; see docs/features/models.md#inspector.
pub fn rows(data: &[u8]) -> Result<Vec<(&'static str, String)>, String> {
    let gltf = parse(data)?;
    let asset = &gltf.as_json().asset;
    let mut rows = Vec::new();
    if let Some(generator) = &asset.generator {
        rows.push(("Generator", generator.clone()));
    }
    rows.push(("Version", asset.version.clone()));
    rows.push(("Scenes", gltf.scenes().len().to_string()));
    rows.push(("Nodes", gltf.nodes().len().to_string()));

    let (mut primitives, mut vertices, mut triangles) = (0, 0, 0);
    for primitive in gltf.meshes().flat_map(|m| m.primitives()) {
        primitives += 1;
        let count = primitive
            .get(&gltf::Semantic::Positions)
            .map_or(0, |a| a.count());
        vertices += count;
        let points = primitive.indices().map_or(count, |a| a.count());
        triangles += match primitive.mode() {
            Mode::Triangles => points / 3,
            Mode::TriangleStrip | Mode::TriangleFan => points.saturating_sub(2),
            _ => 0,
        };
    }
    rows.push((
        "Meshes",
        format!("{} ({primitives} primitives)", gltf.meshes().len()),
    ));
    rows.push(("Vertices", vertices.to_string()));
    rows.push(("Triangles", triangles.to_string()));
    rows.push(("Materials", gltf.materials().len().to_string()));
    rows.push(("Textures", gltf.textures().len().to_string()));
    // See docs/features/vertex-colors.md#inspector-info.
    let mut sets: Vec<u32> = gltf
        .meshes()
        .flat_map(|m| m.primitives())
        .flat_map(|p| {
            p.attributes()
                .filter_map(|(semantic, _)| match semantic {
                    gltf::Semantic::Colors(n) => Some(n),
                    _ => None,
                })
                .collect::<Vec<_>>()
        })
        .collect();
    sets.sort_unstable();
    sets.dedup();
    rows.push((
        "Color sets",
        if sets.is_empty() {
            "none".into()
        } else {
            sets.iter()
                .map(|n| format!("COLOR_{n}"))
                .collect::<Vec<_>>()
                .join(", ")
        },
    ));
    rows.push(("Skins", gltf.skins().len().to_string()));
    rows.push(("Animations", gltf.animations().len().to_string()));
    Ok(rows)
}

/// Each animation's name (`Animation <n>` without one) and duration in seconds, in file order;
/// see docs/features/models.md#animations-tab.
pub fn animations(data: &[u8]) -> Result<Vec<(String, f32)>, String> {
    let gltf = parse(data)?;
    Ok(gltf
        .animations()
        .map(|animation| {
            let name = animation.name().map_or_else(
                || format!("Animation {}", animation.index() + 1),
                str::to_owned,
            );
            let duration = animation
                .channels()
                .filter_map(|c| c.sampler().input().max()?.as_array()?.first()?.as_f64())
                .fold(0.0, f64::max);
            (name, duration as f32)
        })
        .collect())
}

/// The first skin's named joints, in skin order; see docs/features/locators.md#locator.
pub fn joint_names(data: &[u8]) -> Result<Vec<String>, String> {
    let gltf = parse(data)?;
    Ok(gltf
        .skins()
        .next()
        .map(|skin| {
            skin.joints()
                .filter_map(|j| j.name().filter(|n| !n.is_empty()).map(str::to_owned))
                .collect()
        })
        .unwrap_or_default())
}

/// The locator a node stands for: `SOCKET_<name>`, or `extras.locator` (`true` for the
/// node's name, or a name); see docs/features/locators.md#from-the-file.
fn node_locator_name(node: &Node<'_>) -> Option<String> {
    let name = node.name().filter(|n| !n.is_empty());
    if let Some(rest) = name.and_then(|n| n.strip_prefix("SOCKET_")) {
        return (!rest.is_empty()).then(|| rest.to_owned());
    }
    let extras = node.extras().as_ref()?;
    let value: gltf::json::Value = gltf::json::deserialize::from_str(extras.get()).ok()?;
    match value.get("locator")? {
        gltf::json::Value::Bool(true) => name.map(str::to_owned),
        gltf::json::Value::String(s) if !s.is_empty() => Some(s.clone()),
        _ => None,
    }
}

/// The locators placed in the glTF itself, in scene order; see
/// docs/features/locators.md#from-the-file.
pub fn file_locators(data: &[u8]) -> Result<Vec<crate::amod::Locator>, String> {
    let gltf = parse(data)?;
    let document = &gltf.document;
    let joints: Vec<(usize, &str)> = document
        .skins()
        .next()
        .map(|skin| {
            skin.joints()
                .filter_map(|j| Some((j.index(), j.name().filter(|n| !n.is_empty())?)))
                .collect()
        })
        .unwrap_or_default();
    /// `to_parent`: the node's parent's transform in the space of `joint` (or the root).
    fn visit(
        node: Node<'_>,
        joint: Option<&str>,
        to_parent: float4x4,
        joints: &[(usize, &str)],
        out: &mut Vec<crate::amod::Locator>,
    ) {
        let transform = to_parent * local(&node);
        if let Some(name) = node_locator_name(&node)
            && out.iter().all(|l| l.name != name)
        {
            let (translation, rotation, scale) = decompose(&transform);
            out.push(crate::amod::Locator {
                joint: joint.map(str::to_owned),
                translation,
                rotation,
                scale,
                ..crate::amod::Locator::new(name)
            });
        }
        // Below a named joint, children hang on it.
        let (joint, to_parent) = match joints.iter().find(|(i, _)| *i == node.index()) {
            Some((_, name)) => (Some(*name), float4x4::identity()),
            None => (joint, transform),
        };
        for child in node.children() {
            visit(child, joint, to_parent, joints, out);
        }
    }
    let mut out = Vec::new();
    if let Some(scene) = document
        .default_scene()
        .or_else(|| document.scenes().next())
    {
        for node in scene.nodes() {
            visit(node, None, float4x4::identity(), &joints, &mut out);
        }
    }
    Ok(out)
}

/// The index of joint `name` among the skin's `joints`, or `-1` for model space.
fn joint_index(name: Option<&str>, joints: Option<&[Option<&str>]>) -> Result<i32, String> {
    match (name, joints) {
        (None, _) => Ok(-1),
        (Some(name), None) => Err(format!("no skeleton for joint {name:?}")),
        (Some(name), Some(joints)) => joints
            .iter()
            .position(|j| *j == Some(name))
            .map(|i| i as i32)
            .ok_or_else(|| format!("no joint {name:?}")),
    }
}

/// The sidecar's paths with joints as skeleton indices, measured and sampled; see
/// docs/features/paths.md#build.
/// Events by clip index; see docs/features/animation-events.md#build.
fn resolve_events(
    events: &[crate::enrich::Event],
    clips: &[aanim::Clip],
) -> Result<Vec<aanim::Event>, String> {
    events
        .iter()
        .map(|e| {
            let clip = clips
                .iter()
                .position(|c| c.name == e.animation)
                .ok_or_else(|| format!("event {:?}: no animation {:?}", e.name, e.animation))?;
            let duration = clips[clip].duration();
            if e.time > duration + 1e-4 {
                return Err(format!(
                    "event {:?}: time {} is past the end of {:?} ({duration} s)",
                    e.name, e.time, e.animation
                ));
            }
            Ok(aanim::Event {
                clip: clip as u32,
                time: e.time.min(duration),
                name: e.name.clone(),
                properties: e.properties.clone(),
            })
        })
        .collect()
}

fn resolve_paths(
    paths: &[crate::enrich::Path],
    joints: Option<&[Option<&str>]>,
) -> Result<Vec<amesh::CompiledPath>, String> {
    paths
        .iter()
        .map(|p| {
            let fail = |problem: String| format!("path {:?}: {problem}", p.name);
            let joint = joint_index(p.joint.as_deref(), joints).map_err(fail)?;
            let curve = crate::path::Curve::new(&p.points, p.closed, p.tension, p.alpha)
                .ok_or_else(|| {
                    fail(format!(
                        "needs at least {} points",
                        crate::path::min_points(p.closed)
                    ))
                })?;
            Ok(amesh::CompiledPath {
                name: p.name.clone(),
                kind: p.kind.clone(),
                joint,
                closed: p.closed,
                tension: p.tension,
                alpha: p.alpha,
                length: curve.length(),
                points: p.points.clone(),
                samples: curve.samples(),
                properties: p.properties.clone(),
            })
        })
        .collect()
}

/// The sidecar's shapes with joints as skeleton indices and hulls computed; see
/// docs/features/shapes.md#build.
fn resolve_shapes(
    shapes: &[crate::enrich::Shape],
    joints: Option<&[Option<&str>]>,
    geometry: &ModelGeometry,
) -> Result<Vec<amesh::CompiledShape>, String> {
    use crate::enrich::ShapeType;
    shapes
        .iter()
        .map(|s| {
            let fail = |problem: String| format!("shape {:?}: {problem}", s.name);
            let joint = joint_index(s.joint.as_deref(), joints).map_err(fail)?;
            let (size, points) = match s.shape {
                ShapeType::Box { size } => (size, Vec::new()),
                ShapeType::Sphere { radius } | ShapeType::Circle { radius } => {
                    ([radius, 0.0, 0.0], Vec::new())
                }
                ShapeType::Capsule { radius, height }
                | ShapeType::Cylinder { radius, height }
                | ShapeType::Cone { radius, height } => ([radius, height, 0.0], Vec::new()),
                ShapeType::Plane { size: [x, z] } => ([x, 0.0, z], Vec::new()),
                ShapeType::Hull => {
                    let points = geometry
                        .hull_points(s.joint.as_deref())
                        .and_then(|p| assetc_collider::hull(&p))
                        .ok_or_else(|| fail("no hull".into()))?;
                    ([0.0; 3], points.points)
                }
            };
            let (translation, rotation) = if s.shape == ShapeType::Hull {
                ([0.0; 3], [0.0, 0.0, 0.0, 1.0])
            } else {
                let rotation =
                    unit_rotation(s.rotation).ok_or_else(|| fail("zero rotation".into()))?;
                (s.translation, rotation)
            };
            Ok(amesh::CompiledShape {
                name: s.name.clone(),
                kind: s.kind.clone(),
                joint,
                shape: s.shape.index() as u32,
                translation,
                rotation,
                size,
                points,
                properties: s.properties.clone(),
            })
        })
        .collect()
}

/// The sidecar's locators with their joints as skeleton indices; see
/// docs/features/locators.md#build. `joints` are the skeleton's node names, if it has one.
fn resolve_locators(
    locators: &[crate::amod::Locator],
    joints: Option<&[Option<&str>]>,
) -> Result<Vec<amesh::Locator>, String> {
    locators
        .iter()
        .map(|l| {
            let fail = |problem: String| format!("locator {:?}: {problem}", l.name);
            let joint = joint_index(l.joint.as_deref(), joints).map_err(fail)?;
            let rotation = unit_rotation(l.rotation).ok_or_else(|| fail("zero rotation".into()))?;
            Ok(amesh::Locator {
                name: l.name.clone(),
                tags: l.tags.clone(),
                joint,
                translation: l.translation,
                rotation,
                scale: l.scale,
            })
        })
        .collect()
}

/// A name usable as a file name: the glTF name when non-empty, unique among `names` and free
/// of path separators; otherwise `<prefix>_<index>`. See docs/features/models.md#names.
fn leaves(names: &[Option<&str>], prefix: &str) -> Vec<String> {
    names
        .iter()
        .enumerate()
        .map(|(i, name)| match name {
            Some(n)
                if !n.is_empty()
                    && !n.contains(['/', '\\'])
                    && *n != "."
                    && *n != ".."
                    && names.iter().filter(|m| **m == Some(*n)).count() == 1 =>
            {
                (*n).to_owned()
            }
            _ => format!("{prefix}_{i}"),
        })
        .collect()
}

/// A mesh node of the scene with its world transform.
struct Instance<'a> {
    node: Node<'a>,
    world: float4x4,
    /// Bound to the file's first skin: left in mesh space.
    skinned: bool,
}

/// Mesh nodes of the default (or first) scene, depth-first, children in file order.
fn instances(document: &Document) -> Vec<Instance<'_>> {
    fn visit<'a>(node: Node<'a>, parent: float4x4, out: &mut Vec<Instance<'a>>) {
        let world = parent * local(&node);
        if node.mesh().is_some() {
            out.push(Instance {
                skinned: node.skin().is_some_and(|s| s.index() == 0),
                node: node.clone(),
                world,
            });
        }
        for child in node.children() {
            visit(child, world, out);
        }
    }
    let mut out = Vec::new();
    if let Some(scene) = document
        .default_scene()
        .or_else(|| document.scenes().next())
    {
        for node in scene.nodes() {
            visit(node, float4x4::identity(), &mut out);
        }
    }
    out
}

fn is_triangles(primitive: &Primitive<'_>) -> bool {
    matches!(
        primitive.mode(),
        Mode::Triangles | Mode::TriangleStrip | Mode::TriangleFan
    )
}

/// The assets a model compiles to, from its JSON alone; see docs/features/models.md#build.
#[derive(Debug, PartialEq)]
pub struct Outputs {
    /// Used materials the model compiles itself, in first-use order: glTF index and name.
    /// Assigned ones are not among them; see docs/features/models.md#assigned-materials.
    pub materials: Vec<(usize, String)>,
    /// Every material slot in first-use order: a glTF material index, or `None` for the
    /// primitives without one when a material is assigned to them.
    pub slots: Vec<Option<usize>>,
    /// Images used as base color, normal or emissive textures: index, name, color space.
    pub images: Vec<(usize, String, ColorSpace)>,
    /// Names of the used materials that get an ORM texture.
    pub orm: Vec<String>,
    /// Skinned, with animations: an `.aanim.bin` too.
    pub animation: bool,
}

pub fn outputs(data: &[u8], assigned: &crate::amod::Materials) -> Result<Outputs, String> {
    analyze(&parse(data)?.document, assigned)
}

fn analyze(document: &Document, assigned: &crate::amod::Materials) -> Result<Outputs, String> {
    let names: Vec<_> = document.materials().map(|m| m.name()).collect();
    let material_names = leaves(&names, "material");
    let names: Vec<_> = document.images().map(|i| i.name()).collect();
    let image_names = leaves(&names, "image");
    let instances = instances(document);
    let mut used = Vec::new();
    let mut slots = Vec::new();
    let mut triangles = false;
    for instance in &instances {
        for primitive in instance
            .node
            .mesh()
            .into_iter()
            .flat_map(|m| m.primitives())
        {
            if !is_triangles(&primitive) {
                continue;
            }
            triangles = true;
            let material = primitive.material().index();
            if (material.is_some() || assigned.none.is_some()) && !slots.contains(&material) {
                slots.push(material);
            }
            if let Some(i) = material
                && !used.contains(&i)
                && !assigned.replace.contains_key(&material_names[i])
            {
                used.push(i);
            }
        }
    }
    if !triangles {
        return Err("no triangles in the default scene".into());
    }
    let mut images: Vec<(usize, String, ColorSpace)> = Vec::new();
    let mut orm = Vec::new();
    for &i in &used {
        let m = document.materials().nth(i).expect("material index");
        let pbr = m.pbr_metallic_roughness();
        let textures = [
            pbr.base_color_texture()
                .map(|t| (t.texture(), ColorSpace::Srgb)),
            m.normal_texture()
                .map(|t| (t.texture(), ColorSpace::Linear)),
            m.emissive_texture()
                .map(|t| (t.texture(), ColorSpace::Srgb)),
        ];
        // The first use of an image decides its color space.
        for (texture, color) in textures.into_iter().flatten() {
            let image = texture.source().index();
            if !images.iter().any(|(j, _, _)| *j == image) {
                images.push((image, image_names[image].clone(), color));
            }
        }
        if pbr.metallic_roughness_texture().is_some() || m.occlusion_texture().is_some() {
            orm.push(material_names[i].clone());
        }
    }
    Ok(Outputs {
        materials: used
            .iter()
            .map(|&i| (i, material_names[i].clone()))
            .collect(),
        slots,
        images,
        orm,
        animation: instances.iter().any(|i| i.skinned) && document.animations().len() > 0,
    })
}

/// A compiled model, ready to write; see docs/features/models.md#build.
pub struct Compiled {
    pub mesh: Vec<u8>,
    pub animation: Option<Vec<u8>>,
    /// By name: `<P>/<name>.amat.bin`.
    pub materials: Vec<(String, Material)>,
    /// By name: `<P>/<name>.atex.bin`.
    pub images: Vec<(String, crate::imagefile::Image, ColorSpace)>,
    /// By material name: `<P>/<name>.orm.atex.bin`, linear.
    pub orm: Vec<(String, crate::imagefile::Image)>,
    /// Color sets exported as Texture + UV buffer, by name: `<P>/<name>.colors.atex.bin`, sRGB,
    /// without mipmaps.
    pub color_textures: Vec<(String, crate::imagefile::Image)>,
    /// Texture paints, by name: `<P>/<name>.paint.atex.bin`, their mip chains and how to write
    /// them.
    pub paint_textures: Vec<(
        String,
        Vec<crate::texture::Image>,
        crate::texture_paint::Export,
    )>,
    /// For build output.
    pub detail: String,
    /// Problems that do not fail the model; see docs/features/build.md#cli.
    pub warnings: Vec<String>,
}

/// Each material's base color texture, decoded, by build name; materials without one are left
/// out. For the preview's gradient tint, see docs/features/models.md#preview.
pub fn base_color_images(file: &Path) -> Result<HashMap<String, crate::imagefile::Image>, String> {
    let (gltf, buffers) = load(file)?;
    let document = &gltf.document;
    let dir = file.parent().unwrap_or(Path::new("."));
    let names = leaves(
        &document.materials().map(|m| m.name()).collect::<Vec<_>>(),
        "material",
    );
    let mut out = HashMap::new();
    for (material, name) in document.materials().zip(names) {
        let Some(info) = material.pbr_metallic_roughness().base_color_texture() else {
            continue;
        };
        let bytes = match info.texture().source().source() {
            gltf::image::Source::View { view, .. } => buffers
                .get(view.buffer().index())
                .and_then(|b| b.get(view.offset()..view.offset() + view.length()))
                .ok_or("image view out of range")?
                .to_vec(),
            gltf::image::Source::Uri { uri, .. } => load_uri(uri, dir)?,
        };
        let (rgba, _) = crate::imagefile::decode(&bytes, "")?;
        out.insert(name, rgba);
    }
    Ok(out)
}

/// Bytes of a buffer or image URI: a data URI or a file next to the model.
fn load_uri(uri: &str, dir: &Path) -> Result<Vec<u8>, String> {
    if let Some(rest) = uri.strip_prefix("data:") {
        let (_, data) = rest
            .split_once(";base64,")
            .ok_or_else(|| "unsupported data URI (not base64)".to_owned())?;
        return base64::engine::general_purpose::STANDARD
            .decode(data)
            .map_err(|e| format!("bad data URI: {e}"));
    }
    let path = dir.join(uri.replace("%20", " "));
    std::fs::read(&path).map_err(|e| format!("{uri}: {e}"))
}

/// The glTF in `file` and its buffers.
fn load(file: &Path) -> Result<(Gltf, Vec<Vec<u8>>), String> {
    let data = std::fs::read(file).map_err(|e| e.to_string())?;
    let gltf = parse(&data)?;
    let dir = file.parent().unwrap_or(Path::new("."));
    let buffers: Vec<Vec<u8>> = gltf
        .document
        .buffers()
        .map(|buffer| match buffer.source() {
            gltf::buffer::Source::Bin => gltf
                .blob
                .clone()
                .ok_or_else(|| "missing the GLB binary chunk".to_owned()),
            gltf::buffer::Source::Uri(uri) => load_uri(uri, dir),
        })
        .collect::<Result<_, _>>()?;
    Ok((gltf, buffers))
}

/// A triangle primitive of a mesh node, as compiled.
struct Part {
    primitive: amesh::Primitive,
    /// glTF mesh and primitive index, for regions.
    mesh: u32,
    index: u32,
    /// glTF material index.
    material: Option<usize>,
    /// Bound to the skin: vertices in mesh space with weights.
    skinned: bool,
    /// Its `COLOR_n` sets: `n` and one color per vertex.
    colors: Vec<(u32, Vec<[u8; 4]>)>,
}

/// Every triangle primitive of the default scene, weights renormalized when the model is
/// skinned; and whether they all have tangents.
fn read_parts(
    document: &Document,
    read: &Read<'_>,
    slots: &HashMap<Option<usize>, u32>,
) -> Result<(Vec<Part>, bool), String> {
    let instances = instances(document);
    let skinned = instances.iter().any(|i| i.skinned);
    let mut parts = Vec::new();
    let mut tangents = true;
    for instance in &instances {
        let Some(mesh) = instance.node.mesh() else {
            continue;
        };
        for primitive in mesh.primitives() {
            if !is_triangles(&primitive) {
                continue;
            }
            let (vertices, indices, has_tangents, colors) =
                read_primitive(&primitive, read, instance)?;
            tangents &= has_tangents;
            let material = primitive.material().index();
            parts.push(Part {
                primitive: amesh::Primitive {
                    vertices,
                    indices,
                    material: slots.get(&material).copied(),
                    regions: Vec::new(),
                    colors: Vec::new(),
                    uvs: Vec::new(),
                },
                mesh: mesh.index() as u32,
                index: primitive.index() as u32,
                material,
                skinned: instance.skinned,
                colors,
            });
        }
    }
    if skinned {
        for p in &mut parts {
            for v in &mut p.primitive.vertices {
                let sum: f32 = v.weights.iter().sum();
                if sum > 0.0 {
                    v.weights = v.weights.map(|w| w / sum);
                } else {
                    (v.joints, v.weights) = ([0; 4], [1.0, 0.0, 0.0, 0.0]);
                }
            }
        }
    }
    Ok((parts, tangents))
}

/// A glTF primitive (mesh, primitive) and a color per triangle corner.
pub type Corners = ((u32, u32), Vec<[u8; 4]>);

/// What hulls and the Inspector need of a model's geometry; see docs/features/shapes.md.
#[derive(Debug, Clone, Default)]
pub struct ModelGeometry {
    /// Every vertex in model space (mesh space for skinned ones) and the skin joint (index)
    /// with its largest weight, for vertices of skinned nodes.
    pub points: Vec<([f32; 3], Option<usize>)>,
    /// The first skin's joints: name and inverse bind matrix.
    joints: Vec<(Option<String>, float4x4)>,
    /// Names of the materials triangles use, in file order.
    pub materials: Vec<String>,
    /// Each triangle primitive: glTF mesh, primitive, material name and triangle count.
    pub primitives: Vec<(u32, u32, Option<String>, usize)>,
    /// Each glTF mesh's name, `mesh_<index>` when it has none (or a duplicate).
    pub mesh_names: Vec<String>,
    /// Largest side of the points' bounding box.
    pub extent: f32,
    /// The points' bounding box (zero without points).
    pub bounds: [[f32; 3]; 2],
    /// Each triangle primitive, as its first instance is compiled.
    pub parts: Vec<GeometryPart>,
    /// `n` of every `COLOR_n` set any primitive has, ascending.
    pub color_sets: Vec<u32>,
    /// Some triangle primitive has `TEXCOORD_0`, which texture paints paint through; see
    /// docs/features/texture-paint.md.
    pub uvs: bool,
}

/// A triangle primitive's vertices as compiled; see docs/features/vertex-colors.md#3d-view.
#[derive(Debug, Clone, Default)]
pub struct GeometryPart {
    /// glTF mesh and primitive.
    pub id: (u32, u32),
    /// Model space (mesh space for skinned ones).
    pub positions: Vec<[f32; 3]>,
    /// Triangle list, in the glTF's triangle order.
    pub indices: Vec<u32>,
    /// Its `COLOR_n` sets: `n` and one linear color per vertex.
    pub colors: Vec<(u32, Vec<[u8; 4]>)>,
}

impl ModelGeometry {
    fn new(document: &Document, read: &Read<'_>, parts: &[Part]) -> Self {
        let joints = document
            .skins()
            .next()
            .map(|skin| {
                let binds: Vec<[[f32; 4]; 4]> = skin
                    .reader(read)
                    .read_inverse_bind_matrices()
                    .map(Iterator::collect)
                    .unwrap_or_default();
                skin.joints()
                    .enumerate()
                    .map(|(i, j)| {
                        let bind = binds.get(i).copied().map_or(float4x4::identity(), matrix);
                        (j.name().filter(|n| !n.is_empty()).map(str::to_owned), bind)
                    })
                    .collect()
            })
            .unwrap_or_default();
        let mut points = Vec::new();
        for part in parts {
            for v in &part.primitive.vertices {
                let dominant = part.skinned.then(|| {
                    let k = (0..4)
                        .max_by(|&a, &b| v.weights[a].total_cmp(&v.weights[b]))
                        .unwrap_or(0);
                    v.joints[k] as usize
                });
                points.push((v.position, dominant));
            }
        }
        let (mut min, mut max) = (
            float3::splat(f32::INFINITY),
            float3::splat(f32::NEG_INFINITY),
        );
        for (p, _) in &points {
            let p = float3::from(*p);
            (min, max) = (min.min(p), max.max(p));
        }
        let names: Vec<_> = document.materials().map(|m| m.name()).collect();
        let names = leaves(&names, "material");
        let mut used: Vec<usize> = parts.iter().filter_map(|p| p.material).collect();
        used.sort_unstable();
        used.dedup();
        let mut primitives: Vec<(u32, u32, Option<String>, usize)> = Vec::new();
        for part in parts {
            if !primitives
                .iter()
                .any(|(m, p, _, _)| (*m, *p) == (part.mesh, part.index))
            {
                primitives.push((
                    part.mesh,
                    part.index,
                    part.material.map(|i| names[i].clone()),
                    part.primitive.indices.len() / 3,
                ));
            }
        }
        let mesh_names: Vec<_> = document.meshes().map(|m| m.name()).collect();
        let mut geometry_parts: Vec<GeometryPart> = Vec::new();
        for part in parts {
            if geometry_parts
                .iter()
                .any(|g| g.id == (part.mesh, part.index))
            {
                continue;
            }
            geometry_parts.push(GeometryPart {
                id: (part.mesh, part.index),
                positions: part.primitive.vertices.iter().map(|v| v.position).collect(),
                indices: part.primitive.indices.clone(),
                colors: part.colors.clone(),
            });
        }
        let mut color_sets: Vec<u32> = parts
            .iter()
            .flat_map(|p| p.colors.iter().map(|(n, _)| *n))
            .collect();
        color_sets.sort_unstable();
        color_sets.dedup();
        let uvs = parts.iter().any(|p| {
            document
                .meshes()
                .nth(p.mesh as usize)
                .and_then(|m| m.primitives().nth(p.index as usize))
                .is_some_and(|p| p.get(&gltf::Semantic::TexCoords(0)).is_some())
        });
        let bounded = min.cmp_le(max).all();
        Self {
            parts: geometry_parts,
            color_sets,
            uvs,
            bounds: if bounded {
                [min.to_array(), max.to_array()]
            } else {
                [[0.0; 3]; 2]
            },
            points,
            joints,
            primitives,
            mesh_names: leaves(&mesh_names, "mesh"),
            materials: used.into_iter().map(|i| names[i].clone()).collect(),
            extent: if bounded {
                (max - min).max_component()
            } else {
                1.0
            },
        }
    }

    /// Each primitive's colors of set `i` of the whole list `sets` (linear RGBA8, blended),
    /// one per triangle corner in the glTF's order.
    pub fn corner_colors(&self, sets: &[crate::enrich::ColorSet], i: usize) -> Vec<Corners> {
        self.parts
            .iter()
            .map(|part| {
                let at = vertex_colors::colors(sets, i, &part.positions, &part.colors);
                let corners = part
                    .indices
                    .iter()
                    .map(|&v| at.get(v as usize).copied().unwrap_or([255; 4]))
                    .collect();
                (part.id, corners)
            })
            .collect()
    }

    /// The points a hull on `joint` (by name) is made of, in the joint's space at the bind
    /// pose; every point in model space. `None` for a joint the skin does not have.
    pub fn hull_points(&self, joint: Option<&str>) -> Option<Vec<[f32; 3]>> {
        let Some(name) = joint else {
            return Some(self.points.iter().map(|(p, _)| *p).collect());
        };
        let index = self
            .joints
            .iter()
            .position(|(n, _)| n.as_deref() == Some(name))?;
        let bind = self.joints[index].1;
        Some(
            self.points
                .iter()
                .filter(|(_, j)| *j == Some(index))
                .map(|(p, _)| transform_point(&bind, *p))
                .collect(),
        )
    }
}

/// The geometry of the model in `file`, for hulls and the Inspector.
pub fn geometry(file: &Path) -> Result<ModelGeometry, String> {
    let (gltf, buffers) = load(file)?;
    let read = |buffer: gltf::Buffer<'_>| buffers.get(buffer.index()).map(Vec::as_slice);
    let (parts, _) = read_parts(&gltf.document, &read, &HashMap::new())?;
    Ok(ModelGeometry::new(&gltf.document, &read, &parts))
}

/// Positions, and three of their indices per triangle.
pub type Triangles = (Vec<[f32; 3]>, Vec<[u32; 3]>);

/// Every triangle of the model's default scene, each instance, in model space (mesh space
/// for skinned ones, at the bind pose); see docs/features/colliders.md#how-it-is-made.
pub fn triangles(file: &Path) -> Result<Triangles, String> {
    let (gltf, buffers) = load(file)?;
    let read = |buffer: gltf::Buffer<'_>| buffers.get(buffer.index()).map(Vec::as_slice);
    let (parts, _) = read_parts(&gltf.document, &read, &HashMap::new())?;
    let (mut positions, mut triangles) = (Vec::new(), Vec::new());
    for part in &parts {
        let base = positions.len() as u32;
        positions.extend(part.primitive.vertices.iter().map(|v| v.position));
        triangles.extend(
            part.primitive
                .indices
                .as_chunks::<3>()
                .0
                .iter()
                .map(|t| [base + t[0], base + t[1], base + t[2]]),
        );
    }
    Ok((positions, triangles))
}

/// Compiles the model in `file`, whose asset path is `asset_path` (`P`), with the
/// enrichments of its sidecar (its locators already merged with inherited ones).
pub fn compile(
    file: &Path,
    asset_path: &str,
    options: &amesh::MeshOptions,
    sidecar: &crate::amod::Amod,
) -> Result<Compiled, String> {
    let (gltf, buffers) = load(file)?;
    let document = &gltf.document;
    let outputs = analyze(document, &sidecar.materials)?;
    let dir = file.parent().unwrap_or(Path::new("."));
    let read = |buffer: gltf::Buffer<'_>| buffers.get(buffer.index()).map(Vec::as_slice);

    // Material slots, own or assigned; see docs/features/models.md#assigned-materials.
    let names = leaves(
        &document.materials().map(|m| m.name()).collect::<Vec<_>>(),
        "material",
    );
    let model_dir = crate::plan::split_dir(asset_path).0;
    let assigned_id = |key: &str, path: &str| {
        crate::plan::resolve(model_dir, path)
            .filter(|rel| rel.ends_with(crate::material::SOURCE_SUFFIX))
            .map(|rel| {
                let asset = format!("{}.amat.bin", crate::build::strip_extension(&rel));
                fnv1a64(asset.as_bytes())
            })
            .ok_or_else(|| {
                format!("[materials] {key} = {path:?} is not a material (.amat) in input")
            })
    };
    let mut material_ids: Vec<u64> = Vec::new();
    let mut slots: HashMap<Option<usize>, u32> = HashMap::new();
    for key in &outputs.slots {
        let id = match key {
            Some(i) => match sidecar.materials.replace.get(&names[*i]) {
                Some(path) => assigned_id(&names[*i], path)?,
                None => fnv1a64(format!("{asset_path}/{}.amat.bin", names[*i]).as_bytes()),
            },
            None => assigned_id(
                "none",
                sidecar.materials.none.as_deref().unwrap_or_default(),
            )?,
        };
        let slot = match material_ids.iter().position(|x| *x == id) {
            Some(slot) => slot,
            None => {
                material_ids.push(id);
                material_ids.len() - 1
            }
        };
        slots.insert(*key, slot as u32);
    }
    let warnings: Vec<String> = sidecar
        .materials
        .replace
        .keys()
        .filter(|name| !names.contains(name))
        .map(|name| format!("[materials] {name}: no material by that name in the model"))
        .collect();

    // Geometry.
    let (mut parts, tangents) = read_parts(document, &read, &slots)?;
    let skinned = parts.iter().any(|p| p.skinned);
    let skeleton = skinned
        .then(|| document.skins().next())
        .flatten()
        .map(|skin| skeleton(document, &skin, &read));
    let skin_joints: Option<Vec<Option<&str>>> = skeleton.as_ref().and_then(|_| {
        let skin = document.skins().next()?;
        Some(skin.joints().map(|j| j.name()).collect())
    });
    let sidecar_error = |e: String| {
        let name = file.file_name().unwrap_or_default().to_string_lossy();
        format!("{name}.amod: {e}")
    };
    let locators =
        resolve_locators(&sidecar.locators, skin_joints.as_deref()).map_err(sidecar_error)?;
    let geometry = ModelGeometry::new(document, &read, &parts);
    let shapes = resolve_shapes(&sidecar.shapes, skin_joints.as_deref(), &geometry)
        .map_err(sidecar_error)?;

    // Regions, as a mask per triangle; see docs/features/regions.md#build.
    let material_names = leaves(
        &document.materials().map(|m| m.name()).collect::<Vec<_>>(),
        "material",
    );
    if !sidecar.regions.is_empty() {
        for part in &mut parts {
            let material = part.material.map(|i| material_names[i].as_str());
            let count = part.primitive.indices.len() / 3;
            part.primitive.regions = (0..count as u32)
                .map(|t| {
                    sidecar
                        .regions
                        .iter()
                        .enumerate()
                        .filter(|(_, r)| {
                            material.is_some_and(|m| r.materials.iter().any(|n| n == m))
                                || r.submeshes.contains(&(part.mesh, part.index))
                                || r.triangles.contains(&(part.mesh, part.index, t))
                        })
                        .fold(0u32, |mask, (i, _)| mask | 1 << i)
                })
                .collect();
        }
    }
    // The whole list in order, bases left out; see docs/features/vertex-colors.md#build.
    let sets = vertex_colors::full_list(&sidecar.colors, &geometry.color_sets);
    for set in &sets {
        if let Some(n) = set.gltf
            && !geometry.color_sets.contains(&n)
        {
            return Err(sidecar_error(format!(
                "color set {:?}: no COLOR_{n} in the model",
                set.name
            )));
        }
    }
    vertex_colors::check(&sets).map_err(sidecar_error)?;
    // Texture paints; see docs/features/texture-paint.md#build.
    let mut paint_textures = Vec::new();
    for paint in &sidecar.paints {
        let fail = |e: String| sidecar_error(format!("paint {:?}: {e}", paint.name));
        if !geometry.uvs {
            return Err(fail("the model has no TEXCOORD_0".into()));
        }
        let (levels, export) = crate::texture_paint::compile(file, paint).map_err(fail)?;
        paint_textures.push((paint.name.clone(), levels, export));
    }
    // Written sets: as colors, or as a texture and UV set; see
    // docs/features/vertex-colors.md#export.
    let kept: Vec<usize> = vertex_colors::bases(&sets)
        .iter()
        .enumerate()
        .filter(|(_, into)| into.is_none())
        .map(|(i, _)| i)
        .collect();
    let written: Vec<usize> = kept
        .iter()
        .copied()
        .filter(|&i| vertex_colors::colored(&sets[i]))
        .collect();
    let textured: Vec<usize> = kept
        .into_iter()
        .filter(|&i| vertex_colors::textured(&sets[i]))
        .collect();
    for part in &mut parts {
        let positions: Vec<[f32; 3]> = part.primitive.vertices.iter().map(|v| v.position).collect();
        part.primitive.colors = written
            .iter()
            .map(|&i| vertex_colors::colors(&sets, i, &positions, &part.colors))
            .collect();
        part.primitive.uvs = textured
            .iter()
            .map(|&i| vertex_colors::uvs(&sets[i], &positions))
            .collect();
    }
    let texture_name = |i: usize| format!("{}.colors", sets[i].name);
    let uv_sets: Vec<(String, u64)> = textured
        .iter()
        .map(|&i| {
            let id = fnv1a64(format!("{asset_path}/{}", texture_name(i)).as_bytes());
            (sets[i].name.clone(), id)
        })
        .collect();
    let color_textures: Vec<(String, crate::imagefile::Image)> = textured
        .iter()
        .map(|&i| (sets[i].name.clone(), vertex_colors::texture(&sets[i])))
        .collect();
    let set_names: Vec<(String, u32)> = written
        .iter()
        .map(|&i| (sets[i].name.clone(), u32::from(sets[i].gltf.is_none())))
        .collect();
    let primitives: Vec<amesh::Primitive> = parts.into_iter().map(|p| p.primitive).collect();
    let extras = amesh::Extras {
        locators,
        properties: sidecar.properties.clone(),
        shapes,
        regions: sidecar
            .regions
            .iter()
            .map(|r| (r.name.clone(), r.tags.clone()))
            .collect(),
        paths: resolve_paths(&sidecar.paths, skin_joints.as_deref()).map_err(sidecar_error)?,
        color_sets: set_names,
        uv_sets,
        paints: sidecar
            .paints
            .iter()
            .map(|paint| {
                paint.record(fnv1a64(
                    format!("{asset_path}/{}.paint", paint.name).as_bytes(),
                ))
            })
            .collect(),
    };
    let (mesh, summary) = amesh::encode(
        &primitives,
        &material_ids,
        skeleton.as_deref(),
        &extras,
        tangents,
        options,
    );

    // Animations, for the skeleton, with their events; see
    // docs/features/animation-events.md#build.
    let mut clip_count = 0;
    let animation = match (&skeleton, outputs.animation) {
        (Some(joints), true) => {
            let clips = clips(document, &read)?;
            clip_count = clips.len();
            let events = resolve_events(&sidecar.events, &clips).map_err(sidecar_error)?;
            let mesh_id = fnv1a64(format!("{asset_path}.amesh.bin").as_bytes());
            Some(aanim::encode(&clips, &events, joints.len() as u32, mesh_id))
        }
        _ if !sidecar.events.is_empty() => {
            return Err(sidecar_error("events need a skinned model".into()));
        }
        _ => None,
    };

    // Images, decoded once.
    let mut decoded: HashMap<usize, crate::imagefile::Image> = HashMap::new();
    let mut decode = |index: usize| -> Result<crate::imagefile::Image, String> {
        if let Some(image) = decoded.get(&index) {
            return Ok(image.clone());
        }
        let image = document.images().nth(index).expect("image index");
        let bytes = match image.source() {
            gltf::image::Source::View { view, .. } => {
                let buffer = read(view.buffer()).ok_or("missing buffer")?;
                buffer
                    .get(view.offset()..view.offset() + view.length())
                    .ok_or("image view out of range")?
                    .to_vec()
            }
            gltf::image::Source::Uri { uri, .. } => load_uri(uri, dir)?,
        };
        let (rgba, _) =
            crate::imagefile::decode(&bytes, "").map_err(|e| format!("image {index}: {e}"))?;
        decoded.insert(index, rgba.clone());
        Ok(rgba)
    };
    let mut images = Vec::new();
    for (index, name, color) in &outputs.images {
        images.push((name.clone(), decode(*index)?, *color));
    }

    // Materials and their ORM textures.
    let texture_id = |name: &str| fnv1a64(format!("{asset_path}/{name}").as_bytes());
    let image_name = |texture: gltf::Texture<'_>| {
        let index = texture.source().index();
        outputs
            .images
            .iter()
            .find(|(i, _, _)| *i == index)
            .map(|(_, name, _)| name.clone())
    };
    let mut materials = Vec::new();
    let mut orm = Vec::new();
    for (index, name) in &outputs.materials {
        let m = document.materials().nth(*index).expect("material index");
        let pbr = m.pbr_metallic_roughness();
        let id_of = |texture: Option<gltf::Texture<'_>>| {
            texture
                .and_then(image_name)
                .map_or(0, |name| texture_id(&name))
        };
        let occlusion = m.occlusion_texture();
        let metal_rough = pbr.metallic_roughness_texture();
        let mut orm_id = 0;
        if occlusion.is_some() || metal_rough.is_some() {
            let occlusion_image = occlusion
                .as_ref()
                .map(|t| decode(t.texture().source().index()))
                .transpose()?;
            let mr_image = metal_rough
                .as_ref()
                .map(|t| decode(t.texture().source().index()))
                .transpose()?;
            orm.push((name.clone(), pack_orm(occlusion_image, mr_image, name)?));
            orm_id = texture_id(&format!("{name}.orm"));
        }
        let alpha_mode = match m.alpha_mode() {
            gltf::material::AlphaMode::Opaque => AlphaMode::Opaque,
            gltf::material::AlphaMode::Mask => AlphaMode::Mask,
            gltf::material::AlphaMode::Blend => AlphaMode::Blend,
        };
        materials.push((
            name.clone(),
            Material {
                base_color: pbr.base_color_factor(),
                emissive: m.emissive_factor(),
                emissive_strength: m.emissive_strength().unwrap_or(1.0),
                metallic: pbr.metallic_factor(),
                roughness: pbr.roughness_factor(),
                occlusion_strength: occlusion.as_ref().map_or(1.0, |t| t.strength()),
                normal_scale: m.normal_texture().map_or(1.0, |t| t.scale()),
                height_scale: 0.0,
                height_midlevel: 0.5,
                alpha_cutoff: m.alpha_cutoff().unwrap_or(0.5),
                alpha_mode,
                double_sided: m.double_sided(),
                height_mode: HeightMode::Parallax,
                textures: TextureIds {
                    base_color: id_of(pbr.base_color_texture().map(|t| t.texture())),
                    normal: id_of(m.normal_texture().map(|t| t.texture())),
                    orm: orm_id,
                    emissive: id_of(m.emissive_texture().map(|t| t.texture())),
                    height: 0,
                },
            },
        ));
    }

    let plural =
        |n: usize, one: &str, many: &str| format!("{n} {}", if n == 1 { one } else { many });
    let mut detail = vec![
        plural(summary.vertices, "vertex", "vertices"),
        plural(summary.triangles, "triangle", "triangles"),
        plural(summary.submeshes, "submesh", "submeshes"),
        plural(summary.meshlets, "meshlet", "meshlets"),
    ];
    if let Some(joints) = &skeleton {
        detail.push(plural(joints.len(), "joint", "joints"));
    }
    if animation.is_some() {
        detail.push(plural(clip_count, "clip", "clips"));
    }
    detail.push(plural(materials.len(), "material", "materials"));
    detail.push(plural(
        images.len() + orm.len() + color_textures.len() + paint_textures.len(),
        "texture",
        "textures",
    ));
    Ok(Compiled {
        mesh,
        animation,
        materials,
        images,
        orm,
        color_textures,
        paint_textures,
        detail: detail.join(", "),
        warnings,
    })
}

/// R from the occlusion image, G and B from the metallic-roughness image (255 without one).
fn pack_orm(
    occlusion: Option<crate::imagefile::Image>,
    metal_rough: Option<crate::imagefile::Image>,
    material: &str,
) -> Result<crate::imagefile::Image, String> {
    let size = match (&occlusion, &metal_rough) {
        (Some(o), Some(m)) if o.dimensions() != m.dimensions() => {
            return Err(format!(
                "material {material}: occlusion is {:?} but metallic-roughness is {:?}",
                o.dimensions(),
                m.dimensions()
            ));
        }
        (Some(o), _) => o.dimensions(),
        (_, Some(m)) => m.dimensions(),
        (None, None) => (1, 1),
    };
    Ok(crate::imagefile::Image::from_fn(size.0, size.1, |x, y| {
        let r = occlusion.as_ref().map_or(255, |o| o.pixel(x, y)[0]);
        let [g, b] = metal_rough.as_ref().map_or([255, 255], |m| {
            let p = m.pixel(x, y);
            [p[1], p[2]]
        });
        [r, g, b, 255]
    }))
}

type Read<'s> = dyn Fn(gltf::Buffer<'_>) -> Option<&'s [u8]> + 's;

/// A primitive's `COLOR_n` sets: `n` and one color per vertex.
type ColorSets = Vec<(u32, Vec<[u8; 4]>)>;

/// One primitive's vertices and triangle-list indices; static ones baked into world space.
/// Also says whether it has (or got generated) tangents, and gives its color sets.
fn read_primitive<'s>(
    primitive: &Primitive<'_>,
    read: &Read<'s>,
    instance: &Instance<'_>,
) -> Result<(Vec<Vertex>, Vec<u32>, bool, ColorSets), String> {
    let reader = primitive.reader(read);
    let positions: Vec<[f32; 3]> = reader
        .read_positions()
        .ok_or("primitive without POSITION")?
        .collect();
    let n = positions.len() as u32;
    let raw: Vec<u32> = reader
        .read_indices()
        .map_or_else(|| (0..n).collect(), |i| i.into_u32().collect());
    if raw.iter().any(|&i| i >= n) {
        return Err("index out of range".into());
    }
    let mut indices = match primitive.mode() {
        Mode::TriangleStrip => (2..raw.len())
            .flat_map(|i| {
                if i % 2 == 0 {
                    [raw[i - 2], raw[i - 1], raw[i]]
                } else {
                    [raw[i - 1], raw[i - 2], raw[i]]
                }
            })
            .collect(),
        Mode::TriangleFan => (2..raw.len())
            .flat_map(|i| [raw[i - 1], raw[i], raw[0]])
            .collect(),
        _ => raw[..raw.len() / 3 * 3].to_vec(),
    };
    let normals: Option<Vec<[f32; 3]>> = reader.read_normals().map(Iterator::collect);
    let uvs: Option<Vec<[f32; 2]>> = reader.read_tex_coords(0).map(|t| t.into_f32().collect());
    let tangents: Option<Vec<[f32; 4]>> = reader.read_tangents().map(Iterator::collect);
    let joints: Option<Vec<[u16; 4]>> = reader.read_joints(0).map(|j| j.into_u16().collect());
    let weights: Option<Vec<[f32; 4]>> = reader.read_weights(0).map(|w| w.into_f32().collect());
    // Linear RGBA8, see docs/features/vertex-colors.md#from-gltf.
    let mut colors: ColorSets = primitive
        .attributes()
        .filter_map(|(semantic, _)| match semantic {
            gltf::Semantic::Colors(n) => Some(n),
            _ => None,
        })
        .filter_map(|n| {
            let set: Vec<[u8; 4]> = reader.read_colors(n)?.into_rgba_u8().collect();
            (set.len() == positions.len()).then_some((n, set))
        })
        .collect();
    colors.sort_by_key(|(n, _)| *n);
    let mut vertices: Vec<Vertex> = (0..positions.len())
        .map(|i| Vertex {
            position: positions[i],
            normal: normals.as_ref().map_or([0.0; 3], |v| v[i]),
            tangent: tangents.as_ref().map_or([0.0; 4], |v| v[i]),
            uv: uvs.as_ref().map_or([0.0; 2], |v| v[i]),
            joints: joints.as_ref().map_or([0; 4], |v| v[i]),
            weights: weights.as_ref().map_or([0.0; 4], |v| v[i]),
        })
        .collect();

    // Flat normals: every triangle gets its own vertices.
    if normals.is_none() {
        let mut flat = Vec::with_capacity(indices.len());
        for triangle in indices.as_chunks::<3>().0 {
            let [a, b, c] = triangle.map(|i| float3::from(vertices[i as usize].position));
            let normal = unit((b - a).cross(c - a));
            for &i in triangle {
                flat.push(Vertex {
                    normal,
                    ..vertices[i as usize]
                });
            }
        }
        // Each copy keeps its source vertex's colors.
        for (_, set) in &mut colors {
            *set = indices.iter().map(|&i| set[i as usize]).collect();
        }
        vertices = flat;
        indices = (0..vertices.len() as u32).collect();
    }

    let mut has_tangents = tangents.is_some();
    if !has_tangents
        && uvs.is_some()
        && !indices.is_empty()
        && let Some(generated) = generate_tangents(&vertices, &indices)
    {
        for (v, t) in vertices.iter_mut().zip(generated) {
            v.tangent = t;
        }
        has_tangents = true;
    }

    if !instance.skinned {
        let world = instance.world;
        let linear = world.upper_left();
        let normal_matrix = world.normal_matrix();
        let mirror = if linear.determinant() < 0.0 {
            -1.0
        } else {
            1.0
        };
        for v in &mut vertices {
            v.position = transform_point(&world, v.position);
            v.normal = unit(normal_matrix * float3::from(v.normal));
            let [x, y, z, w] = v.tangent;
            let [x, y, z] = unit(linear * float3::new(x, y, z));
            v.tangent = [x, y, z, w * mirror];
        }
        if mirror < 0.0 {
            // Keep triangles front-facing after a mirroring transform.
            for triangle in indices.as_chunks_mut::<3>().0 {
                triangle.swap(1, 2);
            }
        }
    }
    Ok((vertices, indices, has_tangents, colors))
}

/// Tangents compatible with MikkTSpace; see docs/features/models.md#geometry.
fn generate_tangents(vertices: &[Vertex], indices: &[u32]) -> Option<Vec<[f32; 4]>> {
    const TANGENT: usize = 4;
    let positions: Vec<f32> = vertices.iter().flat_map(|v| v.position).collect();
    let normals: Vec<f32> = vertices.iter().flat_map(|v| v.normal).collect();
    let uvs: Vec<f32> = vertices.iter().flat_map(|v| v.uv).collect();
    let mut corners = vec![0.0; indices.len() * TANGENT];
    meshoptimizer::generate_tangents(
        &mut corners,
        Some(indices),
        indices.len(),
        &positions,
        vertices.len(),
        12,
        &normals,
        12,
        &uvs,
        8,
        meshoptimizer::TANGENT_COMPATIBLE | meshoptimizer::TANGENT_ZERO_FALLBACK,
    )
    .ok()?;
    // One per vertex, from the last of its corners that has one: zero is a corner whose UVs
    // give no direction.
    let mut out = vec![[1.0, 0.0, 0.0, 1.0]; vertices.len()];
    for (&i, &[x, y, z, w]) in indices.iter().zip(corners.as_chunks::<TANGENT>().0) {
        if [x, y, z] != [0.0; 3] {
            // glTF's V runs down, so its bitangents point the other way.
            out[i as usize] = [x, y, z, -w];
        }
    }
    Some(out)
}

/// The first skin's joints: bind pose, inverse bind matrices and parents.
fn skeleton(document: &Document, skin: &gltf::Skin<'_>, read: &Read<'_>) -> Vec<Joint> {
    let mut parents = HashMap::new();
    for node in document.nodes() {
        for child in node.children() {
            parents.insert(child.index(), node.index());
        }
    }
    let joints: Vec<Node<'_>> = skin.joints().collect();
    let index_of = |node: usize| joints.iter().position(|j| j.index() == node);
    let inverse_binds: Vec<[[f32; 4]; 4]> = skin
        .reader(read)
        .read_inverse_bind_matrices()
        .map(Iterator::collect)
        .unwrap_or_default();
    joints
        .iter()
        .enumerate()
        .map(|(i, node)| {
            let (translation, rotation, scale) = node.transform().decomposed();
            let inverse_bind = inverse_binds
                .get(i)
                .copied()
                .map_or(float4x4::identity(), matrix);
            Joint {
                inverse_bind: inverse_bind.to_cols_array(),
                translation,
                rotation,
                scale,
                parent: parents
                    .get(&node.index())
                    .and_then(|&p| index_of(p))
                    .map_or(-1, |p| p as i32),
            }
        })
        .collect()
}

/// Every animation, keeping channels on the first skin's joints.
fn clips(document: &Document, read: &Read<'_>) -> Result<Vec<aanim::Clip>, String> {
    use gltf::animation::{Interpolation, Property, util::ReadOutputs};
    let Some(skin) = document.skins().next() else {
        return Ok(Vec::new());
    };
    let joints: Vec<usize> = skin.joints().map(|j| j.index()).collect();
    let mut clips = Vec::new();
    for (i, animation) in document.animations().enumerate() {
        let mut channels = Vec::new();
        for channel in animation.channels() {
            let Some(joint) = joints
                .iter()
                .position(|&j| j == channel.target().node().index())
            else {
                continue;
            };
            let (path, components) = match channel.target().property() {
                Property::Translation => (0, 3),
                Property::Rotation => (1, 4),
                Property::Scale => (2, 3),
                Property::MorphTargetWeights => continue,
            };
            let reader = channel.reader(read);
            let times: Vec<f32> = reader
                .read_inputs()
                .ok_or("animation channel without input")?
                .collect();
            let mut values: Vec<f32> = match reader
                .read_outputs()
                .ok_or("animation channel without output")?
            {
                ReadOutputs::Translations(t) => t.flatten().collect(),
                ReadOutputs::Rotations(r) => r.into_f32().flatten().collect(),
                ReadOutputs::Scales(s) => s.flatten().collect(),
                ReadOutputs::MorphTargetWeights(_) => continue,
            };
            let cubic = channel.sampler().interpolation() == Interpolation::CubicSpline;
            if cubic {
                // Keep the value of each in-tangent / value / out-tangent triple.
                values = values
                    .chunks(components)
                    .skip(1)
                    .step_by(3)
                    .flatten()
                    .copied()
                    .collect();
            }
            channels.push(aanim::Channel {
                joint: joint as u32,
                path,
                interpolation: u8::from(channel.sampler().interpolation() != Interpolation::Step),
                components: components as u8,
                times,
                values,
            });
        }
        clips.push(aanim::Clip {
            name: animation
                .name()
                .filter(|n| !n.is_empty())
                .map_or_else(|| format!("Animation {}", i + 1), str::to_owned),
            channels,
        });
    }
    Ok(clips)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    const FOX: &[u8] = include_bytes!("../samples/Fox.glb");

    fn row<'a>(rows: &'a [(&str, String)], label: &str) -> &'a str {
        &rows.iter().find(|(l, _)| *l == label).unwrap().1
    }

    #[test]
    fn transforms_decompose_at_any_scale() {
        // A quarter turn around Z.
        let half = std::f32::consts::FRAC_1_SQRT_2;
        let turn = [0.0, 0.0, half, half];
        for scale in [[1.0f32, 2.0, 3.0], [0.001; 3], [-0.5, 0.5, 0.5]] {
            let m = float4x4::from_trs([4.0, 5.0, 6.0].into(), turn.into(), scale.into());
            let (t, r, s) = decompose(&m);
            assert_eq!(t, [4.0, 5.0, 6.0]);
            for (got, want) in r.iter().zip(turn).chain(s.iter().zip(scale)) {
                assert!((got - want).abs() < 1e-6, "{scale:?}: {r:?} {s:?}");
            }
        }
    }

    #[test]
    fn skewed_transforms_keep_their_x_axis() {
        let turn = quat::from_axis_angle(float3::new(1.0, 2.0, 3.0).normalize(), 1.0);
        for scale in [[3.0, 1.0, 0.5], [-3.0, 1.0, 0.5]] {
            let m = float4x4::from_scale(scale.into()) * float4x4::from_quat(turn);
            let (_, r, s) = decompose(&m);
            let r = quat::from_array(r);
            assert!((r.length() - 1.0).abs() < 1e-6);
            let x = r.rotate(float3::X) * s[0];
            assert!((x - m.col(0).xyz()).length() < 1e-5, "{x:?} {m:?}");
        }
    }

    #[test]
    fn directions_without_length_are_zero() {
        assert_eq!(unit(float3::new(0.0, 3.0, 4.0)), [0.0, 0.6, 0.8]);
        assert_eq!(unit(float3::ZERO), [0.0; 3]);
        // Normals under a transform that flattens an axis.
        let flat = float4x4::from_scale(float3::new(1.0, 1.0, 0.0));
        assert_eq!(
            unit(flat.normal_matrix() * float3::new(1.0, 0.0, 0.0)),
            [0.0; 3]
        );
    }

    #[test]
    fn tangents_follow_u_as_gltf_has_it() {
        let vertex = |x: f32, y: f32, uv: [f32; 2]| Vertex {
            position: [x, y, 0.0],
            normal: [0.0, 0.0, 1.0],
            tangent: [0.0; 4],
            uv,
            joints: [0; 4],
            weights: [0.0; 4],
        };
        // A quad with U to the right and V down, then a triangle on its last vertex whose UVs
        // are all the same.
        let vertices = [
            vertex(0.0, 0.0, [0.0, 1.0]),
            vertex(1.0, 0.0, [1.0, 1.0]),
            vertex(1.0, 1.0, [1.0, 0.0]),
            vertex(0.0, 1.0, [0.0, 0.0]),
            vertex(0.0, 2.0, [0.0, 0.0]),
            vertex(-1.0, 1.0, [0.0, 0.0]),
        ];
        let tangents = generate_tangents(&vertices, &[0, 1, 2, 0, 2, 3, 3, 4, 5]).unwrap();
        // Normal × tangent · w is up, against V.
        assert_eq!(tangents, [[1.0, 0.0, 0.0, 1.0]; 6]);
        let mirrored = vertices.map(|v| Vertex {
            uv: [1.0 - v.uv[0], v.uv[1]],
            ..v
        });
        let tangents = generate_tangents(&mirrored, &[0, 1, 2, 0, 2, 3]).unwrap();
        assert_eq!(tangents[..4], [[-1.0, 0.0, 0.0, -1.0]; 4]);
        assert_eq!(tangents[4], [1.0, 0.0, 0.0, 1.0]);
    }

    #[test]
    fn models_by_extension() {
        assert!(is_model(Path::new("a/Fox.GLB")));
        assert!(is_model(Path::new("scene.gltf")));
        assert!(!is_model(Path::new("mesh.obj")));
    }

    #[test]
    fn rows_count_the_document() {
        let rows = rows(FOX).unwrap();
        assert_eq!(row(&rows, "Version"), "2.0");
        assert_eq!(row(&rows, "Meshes"), "1 (1 primitives)");
        assert_eq!(row(&rows, "Skins"), "1");
        assert_eq!(row(&rows, "Animations"), "3");
        assert!(row(&rows, "Vertices").parse::<u32>().unwrap() > 0);
        assert!(row(&rows, "Triangles").parse::<u32>().unwrap() > 0);
    }

    #[test]
    fn json_without_buffers_is_enough() {
        let json = r#"{
            "asset": {"version": "2.0", "generator": "hand"},
            "buffers": [{"byteLength": 36, "uri": "missing.bin"}],
            "bufferViews": [{"buffer": 0, "byteLength": 36}],
            "accessors": [{"bufferView": 0, "componentType": 5126, "count": 3, "type": "VEC3",
                           "min": [0, 0, 0], "max": [1, 1, 0]}],
            "meshes": [{"primitives": [{"attributes": {"POSITION": 0}}]}],
            "nodes": [{"mesh": 0}, {"mesh": 0}],
            "scenes": [{"nodes": [0, 1]}]
        }"#;
        let rows = rows(json.as_bytes()).unwrap();
        assert_eq!(row(&rows, "Generator"), "hand");
        assert_eq!(row(&rows, "Nodes"), "2");
        // Per mesh, not per instance.
        assert_eq!(row(&rows, "Vertices"), "3");
        assert_eq!(row(&rows, "Triangles"), "1");
    }

    #[test]
    fn animations_have_names_and_durations() {
        let animations = animations(FOX).unwrap();
        let names: Vec<_> = animations.iter().map(|(n, _)| n.as_str()).collect();
        assert_eq!(names, ["Survey", "Walk", "Run"]);
        assert!(animations.iter().all(|(_, d)| *d > 0.0));
    }

    /// One triangle without normals, under a node moved by +10 on X, with a named material.
    pub(crate) fn static_triangle() -> String {
        let floats: Vec<u8> = [0.0f32, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0]
            .iter()
            .flat_map(|f| f.to_le_bytes())
            .collect();
        let data = base64::engine::general_purpose::STANDARD.encode(floats);
        format!(
            r#"{{
            "asset": {{"version": "2.0"}},
            "buffers": [{{"byteLength": 36, "uri": "data:application/octet-stream;base64,{data}"}}],
            "bufferViews": [{{"buffer": 0, "byteLength": 36}}],
            "accessors": [{{"bufferView": 0, "componentType": 5126, "count": 3, "type": "VEC3",
                           "min": [0, 0, 0], "max": [1, 1, 0]}}],
            "materials": [{{"name": "Paint", "pbrMetallicRoughness": {{"baseColorFactor": [1, 0, 0, 1]}}}},
                          {{"name": "unused"}}],
            "meshes": [{{"primitives": [{{"attributes": {{"POSITION": 0}}, "material": 0}}]}}],
            "nodes": [{{"mesh": 0, "translation": [10, 0, 0]}}],
            "scenes": [{{"nodes": [0]}}]
        }}"#
        )
    }

    #[test]
    fn color_sets_follow_their_vertices() {
        // Positions, RGB float colors (red, green, blue) and indices 2, 1, 0 (no normals, so
        // the vertices are split per triangle in that order).
        let mut bytes: Vec<u8> = [0.0f32, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0]
            .iter()
            .chain(&[1.0f32, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0])
            .flat_map(|f| f.to_le_bytes())
            .collect();
        bytes.extend([2u16, 1, 0, 0].iter().flat_map(|i| i.to_le_bytes()));
        let data = base64::engine::general_purpose::STANDARD.encode(&bytes);
        let gltf = format!(
            r#"{{
            "asset": {{"version": "2.0"}},
            "buffers": [{{"byteLength": 80, "uri": "data:application/octet-stream;base64,{data}"}}],
            "bufferViews": [{{"buffer": 0, "byteLength": 36}},
                            {{"buffer": 0, "byteOffset": 36, "byteLength": 36}},
                            {{"buffer": 0, "byteOffset": 72, "byteLength": 6}}],
            "accessors": [{{"bufferView": 0, "componentType": 5126, "count": 3, "type": "VEC3",
                           "min": [0, 0, 0], "max": [1, 1, 0]}},
                          {{"bufferView": 1, "componentType": 5126, "count": 3, "type": "VEC3"}},
                          {{"bufferView": 2, "componentType": 5123, "count": 3, "type": "SCALAR"}}],
            "meshes": [{{"primitives": [
                {{"attributes": {{"POSITION": 0, "COLOR_0": 1}}, "indices": 2}},
                {{"attributes": {{"POSITION": 0}}}}]}}],
            "nodes": [{{"mesh": 0}}],
            "scenes": [{{"nodes": [0]}}]
        }}"#
        );
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("colors.gltf");
        std::fs::write(&file, &gltf).unwrap();
        assert_eq!(
            row(&rows(gltf.as_bytes()).unwrap(), "Color sets"),
            "COLOR_0"
        );
        let options = amesh::MeshOptions::default();
        let compiled = compile(&file, "colors", &options, &Default::default()).unwrap();
        let mesh = &compiled.mesh;
        assert_eq!(amesh::cell(mesh, "COLORSET", 0, 1), "COLOR_0");
        assert_eq!(amesh::cell(mesh, "COLORSET", 0, 3), "RGBA8");
        // The first primitive's vertices in index order, the second's white.
        let colors: Vec<String> = (0..6).map(|v| amesh::cell(mesh, "COLORS", v, 1)).collect();
        assert_eq!(
            colors,
            [
                "0, 0, 255, 255",
                "0, 255, 0, 255",
                "255, 0, 0, 255",
                "255, 255, 255, 255",
                "255, 255, 255, 255",
                "255, 255, 255, 255",
            ]
        );
        let info = amesh::rows(mesh).unwrap();
        assert!(info.contains(&("Color sets", "COLOR_0".into())));
        // No TEXCOORD_0 to paint through; see docs/features/texture-paint.md#build.
        let paint = crate::amod::Amod::parse("[[paints]]\nname = \"p\"\n").unwrap();
        let err = compile(&file, "colors", &options, &paint).err().unwrap();
        assert_eq!(
            err,
            "colors.gltf.amod: paint \"p\": the model has no TEXCOORD_0"
        );
        // The preview's first level carries COLOR_0, linear.
        let preview = amesh::preview(mesh).unwrap();
        assert_eq!(preview.color_sets, [("COLOR_0".to_owned(), 0)]);
        assert_eq!(preview.levels[0].colors.len(), 1);
        assert_eq!(preview.levels[0].colors[0].len(), 6);

        // Renamed, and an authored gradient along X after it; see
        // docs/features/vertex-colors.md#build.
        use crate::enrich::{Blend, BlendMode, ColorSet};
        let mut sidecar = crate::amod::Amod::default();
        sidecar.colors.push(ColorSet::gltf(0, "tint".into()));
        sidecar
            .colors
            .push(ColorSet::new("along_x".into(), [0.0; 3], [1.0, 0.0, 0.0]));
        let compiled = compile(&file, "colors", &options, &sidecar).unwrap();
        let mesh = &compiled.mesh;
        assert_eq!(amesh::cell(mesh, "COLORSET", 0, 1), "tint");
        assert_eq!(amesh::cell(mesh, "COLORSET", 0, 4), "glTF");
        assert_eq!(amesh::cell(mesh, "COLORSET", 1, 1), "along_x");
        assert_eq!(amesh::cell(mesh, "COLORSET", 1, 4), "assetc");
        let along: Vec<String> = (0..6).map(|v| amesh::cell(mesh, "COLORS", v, 2)).collect();
        let (black, white) = ("0, 0, 0, 255", "255, 255, 255, 255");
        assert_eq!(along, [black, white, black, black, white, black]);
        // The preview has every set, one color per corner.
        let preview = amesh::preview(mesh).unwrap();
        let names: Vec<&str> = preview.color_sets.iter().map(|(n, _)| n.as_str()).collect();
        assert_eq!(names, ["tint", "along_x"]);
        assert_eq!(preview.levels[0].colors[1].len(), 6);
        // The 3D view's colors, per corner in the glTF's order.
        let geometry = geometry(&file).unwrap();
        assert_eq!(geometry.color_sets, [0]);
        let sets = vertex_colors::full_list(&sidecar.colors, &geometry.color_sets);
        let corners = geometry.corner_colors(&sets, 1);
        assert_eq!(corners[0].0, (0, 0));
        assert_eq!(corners[0].1, [[0, 0, 0, 255], [255; 4], [0, 0, 0, 255]]);
        let corners = geometry.corner_colors(&sets, 0);
        assert_eq!(corners[0].1[0], [0, 0, 255, 255]);
        assert_eq!(corners[1].1, [[255; 4]; 3]);

        // Blended over the glTF set, which is then not written; see
        // docs/features/vertex-colors.md#blending.
        sidecar.colors[1].blend = Some(Blend {
            with: "tint".into(),
            mode: BlendMode::Multiply,
            amount: 1.0,
        });
        let compiled = compile(&file, "colors", &options, &sidecar).unwrap();
        let mesh = &compiled.mesh;
        assert_eq!(
            amesh::rows(mesh)
                .unwrap()
                .iter()
                .find(|r| r.0 == "Color sets")
                .unwrap()
                .1,
            "along_x"
        );
        assert_eq!(amesh::cell(mesh, "COLORSET", 0, 4), "assetc");
        let blended: Vec<String> = (0..6).map(|v| amesh::cell(mesh, "COLORS", v, 1)).collect();
        assert_eq!(
            blended,
            [black, "0, 255, 0, 255", black, black, white, black]
        );
        let preview = amesh::preview(mesh).unwrap();
        assert_eq!(preview.color_sets, [("along_x".to_owned(), 1)]);

        sidecar.colors[1].blend.as_mut().unwrap().with = "nothing".into();
        let error = compile(&file, "colors", &options, &sidecar).err().unwrap();
        assert!(error.contains("blends with no set \"nothing\""), "{error}");
        sidecar.colors[1].blend = None;
        sidecar.colors[1].name = "tint".into();
        let error = compile(&file, "colors", &options, &sidecar).err().unwrap();
        assert!(
            error.contains("color set \"tint\": name used twice"),
            "{error}"
        );
        sidecar.colors = vec![ColorSet::gltf(1, "other".into())];
        let error = compile(&file, "colors", &options, &sidecar).err().unwrap();
        assert!(
            error.contains("color set \"other\": no COLOR_1 in the model"),
            "{error}"
        );

        // Without colors, no color chunks.
        std::fs::write(&file, static_triangle()).unwrap();
        let plain = compile(&file, "tri", &options, &Default::default()).unwrap();
        let reader = crate::chunks::Reader::parse(&plain.mesh, "AMESH").unwrap();
        assert!(reader.chunk("COLORSET").is_none() && reader.chunk("COLORS").is_none());
    }

    #[test]
    fn names_are_unique_and_safe() {
        let names = leaves(
            &[Some("Wood"), None, Some("a/b"), Some("Dup"), Some("Dup")],
            "m",
        );
        assert_eq!(names, ["Wood", "m_1", "m_2", "m_3", "m_4"]);
    }

    #[test]
    fn static_models_bake_transforms_and_flat_normals() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("tri.gltf");
        std::fs::write(&file, static_triangle()).unwrap();
        let outputs = outputs(&std::fs::read(&file).unwrap(), &Default::default()).unwrap();
        // Only used materials.
        assert_eq!(outputs.materials, [(0, "Paint".to_owned())]);
        assert!(!outputs.animation);

        let compiled = compile(
            &file,
            "props/tri",
            &amesh::MeshOptions::default(),
            &Default::default(),
        )
        .unwrap();
        assert!(compiled.animation.is_none());
        assert_eq!(compiled.materials[0].0, "Paint");
        assert_eq!(compiled.materials[0].1.base_color, [1.0, 0.0, 0.0, 1.0]);
        let reader = crate::chunks::Reader::parse(&compiled.mesh, "AMESH").unwrap();
        let vertices = reader.require("VERTICES").unwrap();
        assert_eq!(vertices.len(), 3 * 28);
        let xs: Vec<f32> = (0..3)
            .map(|i| crate::chunks::f32_at(vertices, i, 28, 0).unwrap())
            .collect();
        assert!(xs.iter().all(|&x| x >= 10.0), "{xs:?}");
        // Flat normal +Z encodes as (0, 0).
        assert_eq!(&vertices[12..16], &[0, 0, 0, 0]);
        assert_eq!(
            reader.require("MATERIAL").unwrap(),
            fnv1a64(b"props/tri/Paint.amat.bin").to_le_bytes()
        );
        assert!(
            compiled
                .detail
                .starts_with("3 vertices, 1 triangle, 1 submesh, 1 meshlet")
        );
    }

    #[test]
    fn assigned_materials_replace_the_models_own() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("tri.gltf");
        std::fs::write(&file, static_triangle()).unwrap();
        let options = amesh::MeshOptions::default();
        let mut sidecar = crate::amod::Amod::default();
        sidecar
            .materials
            .replace
            .insert("Paint".into(), "../materials/steel.amat".into());
        sidecar
            .materials
            .replace
            .insert("Gone".into(), "steel.amat".into());
        let outputs = outputs(&std::fs::read(&file).unwrap(), &sidecar.materials).unwrap();
        assert!(outputs.materials.is_empty());
        let compiled = compile(&file, "props/tri", &options, &sidecar).unwrap();
        assert!(compiled.materials.is_empty());
        assert!(
            compiled.detail.contains("0 materials"),
            "{}",
            compiled.detail
        );
        let reader = crate::chunks::Reader::parse(&compiled.mesh, "AMESH").unwrap();
        assert_eq!(
            reader.require("MATERIAL").unwrap(),
            fnv1a64(b"materials/steel.amat.bin").to_le_bytes()
        );
        assert_eq!(
            compiled.warnings,
            ["[materials] Gone: no material by that name in the model"]
        );

        // Primitives without a material get `none`, or none.
        let bare = static_triangle().replace(r#", "material": 0"#, "");
        std::fs::write(&file, bare).unwrap();
        let plain = compile(&file, "props/tri", &options, &Default::default()).unwrap();
        let reader = crate::chunks::Reader::parse(&plain.mesh, "AMESH").unwrap();
        assert!(reader.require("MATERIAL").unwrap().is_empty());
        let none = crate::amod::Amod {
            materials: crate::amod::Materials {
                none: Some("plastic.amat".into()),
                ..Default::default()
            },
            ..Default::default()
        };
        let assigned = compile(&file, "props/tri", &options, &none).unwrap();
        let reader = crate::chunks::Reader::parse(&assigned.mesh, "AMESH").unwrap();
        assert_eq!(
            reader.require("MATERIAL").unwrap(),
            fnv1a64(b"props/plastic.amat.bin").to_le_bytes()
        );
    }

    #[test]
    fn locators_resolve_joints_by_name() {
        use crate::amod::Locator;
        let mut hand = Locator::new("hand".into());
        hand.joint = Some("b".into());
        hand.rotation = [0.0, 0.0, 0.0, 2.0];
        let joints = [Some("a"), None, Some("b"), Some("b")];
        let resolved =
            resolve_locators(&[hand.clone(), Locator::new("root".into())], Some(&joints)).unwrap();
        assert_eq!(resolved[0].joint, 2, "the first joint with the name");
        assert_eq!(resolved[0].rotation, [0.0, 0.0, 0.0, 1.0], "normalized");
        assert_eq!(resolved[1].joint, -1);

        hand.joint = Some("c".into());
        let err = resolve_locators(std::slice::from_ref(&hand), Some(&joints)).err();
        assert_eq!(err.as_deref(), Some(r#"locator "hand": no joint "c""#));
        let err = resolve_locators(std::slice::from_ref(&hand), None).err();
        assert_eq!(
            err.as_deref(),
            Some(r#"locator "hand": no skeleton for joint "c""#)
        );
        let mut zero = Locator::new("z".into());
        zero.rotation = [0.0; 4];
        assert!(resolve_locators(&[zero], None).is_err());

        // The Fox's joints, by name.
        let names = joint_names(FOX).unwrap();
        assert_eq!(names.len(), 24);
        hand.joint = Some(names[5].clone());
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("Fox.glb");
        std::fs::write(&file, FOX).unwrap();
        let compiled = compile(
            &file,
            "Fox",
            &amesh::MeshOptions::default(),
            &crate::amod::Amod {
                locators: vec![hand],
                ..Default::default()
            },
        )
        .unwrap();
        let reader = crate::chunks::Reader::parse(&compiled.mesh, "AMESH").unwrap();
        let locators = reader.require("LOCATORS").unwrap();
        assert_eq!(crate::chunks::u32_at(locators, 0, 64, 16), Some(5));
        let mut static_hand = Locator::new("hand".into());
        static_hand.joint = Some("x".into());
        let tri = dir.path().join("tri.gltf");
        std::fs::write(&tri, static_triangle()).unwrap();
        let err = compile(
            &tri,
            "tri",
            &amesh::MeshOptions::default(),
            &crate::amod::Amod {
                locators: vec![static_hand],
                ..Default::default()
            },
        )
        .err();
        assert_eq!(
            err.as_deref(),
            Some(r#"tri.gltf.amod: locator "hand": no skeleton for joint "x""#)
        );
    }

    #[test]
    fn paints_on_the_fox() {
        let amod = crate::amod::Amod::parse(
            "[[paints]]\nname = \"wear\"\nmode = \"channels\"\nsize = 256\nchannels = \"rg\"\n",
        )
        .unwrap();
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("Fox.glb");
        std::fs::write(&file, FOX).unwrap();
        assert!(geometry(&file).unwrap().uvs);
        let options = amesh::MeshOptions::default();
        // Without a file: unpainted.
        let compiled = compile(&file, "Fox", &options, &amod).unwrap();
        let (name, levels, export) = &compiled.paint_textures[0];
        assert_eq!(name, "wear");
        assert_eq!(*export, crate::texture_paint::Export::Unorm(2));
        assert_eq!((levels[0].width, levels.len()), (256, 9));
        // The mesh lists it; see docs/spec/amesh.bin.md#texture-paints.
        let reader = crate::chunks::Reader::parse(&compiled.mesh, amesh::FORMAT).unwrap();
        let record = reader.chunk("PAINTS").unwrap();
        assert_eq!(record.len(), 64);
        let u32_at = |at: usize| crate::chunks::u32_at(record, 0, 64, at).unwrap();
        assert_eq!(
            record[16..24],
            crate::hash::fnv1a64(b"Fox/wear.paint").to_le_bytes()
        );
        assert_eq!([u32_at(24), u32_at(28), u32_at(32)], [1, 2, 256]);
        let rows = amesh::rows(&compiled.mesh).unwrap();
        assert!(rows.contains(&("Paints", "wear".into())));
        // A distance map's range: Range, else the farthest distance it was measured with.
        let reach = crate::amod::Amod::parse(
            "[[paints]]\nname = \"reach\"\nmode = \"distance\"\nchannels = \"rg\"\nsize = 256\npoints = [\n    { channel = \"g\", triangle = [0, 0, 1], at = [0.0, 0.0], farthest = 4.5 },\n]\n",
        )
        .unwrap();
        let mesh = compile(&file, "Fox", &options, &reach).unwrap().mesh;
        let reader = crate::chunks::Reader::parse(&mesh, amesh::FORMAT).unwrap();
        let record = reader.chunk("PAINTS").unwrap();
        let range: Vec<f32> = (0..4)
            .map(|k| crate::chunks::f32_at(record, 0, 64, 40 + k * 4).unwrap())
            .collect();
        assert_eq!(range, [0.0, 4.5, 0.0, 0.0]);
        assert_eq!(crate::chunks::u32_at(record, 0, 64, 24).unwrap(), 3);
        // A file of another size fails.
        let paint = crate::texture_paint::file_for(&file, "wear");
        crate::texture_paint::write_file(&paint, 512, &crate::texture_paint::blank(512)).unwrap();
        let err = compile(&file, "Fox", &options, &amod).err().unwrap();
        assert_eq!(
            err,
            "Fox.glb.amod: paint \"wear\": Fox.glb.wear.apaint is 512 × 512, not 256 × 256"
        );
    }

    #[test]
    fn shapes_and_regions_on_the_fox() {
        let amod = crate::amod::Amod::parse(
            r##"[[shapes]]
name = "head"
type = "hull"
joint = "b_Head_05"

[[shapes]]
name = "neck"
type = "capsule"
joint = "b_Neck_04"

[[shapes]]
name = "floor"
type = "plane"
size = [2.0, 3.0]

[[shapes]]
name = "sight"
type = "cone"
radius = 0.5
height = 2.0

[[regions]]
name = "fur"
color = "#f97316"
materials = ["fox_material"]

[[regions]]
name = "spot"
color = "#22c55e"
triangles = [[0, 0, 5, 1], [9, 9, 0, 3]]

[[regions]]
name = "body"
color = "#3b82f6"
submeshes = [[0, 0], [3, 1]]
"##,
        )
        .unwrap();
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("Fox.glb");
        std::fs::write(&file, FOX).unwrap();

        // The head's hull is made of the head's vertices, in its bind space.
        let geometry = geometry(&file).unwrap();
        let head = geometry.hull_points(Some("b_Head_05")).unwrap();
        assert!(head.len() > 10 && head.len() < geometry.points.len());
        assert!(geometry.hull_points(Some("nope")).is_none());
        assert_eq!(geometry.materials, ["fox_material"]);
        assert_eq!(geometry.mesh_names, ["fox1"]);
        assert!(geometry.extent > 0.0);

        let compiled = compile(&file, "Fox", &amesh::MeshOptions::default(), &amod).unwrap();
        let mesh = &compiled.mesh;
        let reader = crate::chunks::Reader::parse(mesh, "AMESH").unwrap();
        let points = reader.require("SHAPEPTS").unwrap().len() / 12;
        assert!(points >= 4 && points <= head.len(), "{points}");
        assert_eq!(amesh::cell(mesh, "SHAPES", 0, 3), "6");
        assert_eq!(amesh::cell(mesh, "SHAPES", 1, 4), "capsule");
        // A plane's size is X, 0, Z; a cone's radius, height, 0.
        assert_eq!(amesh::cell(mesh, "SHAPES", 2, 4), "plane");
        assert_eq!(amesh::cell(mesh, "SHAPES", 2, 7), "2.000, 0.000, 3.000");
        assert_eq!(amesh::cell(mesh, "SHAPES", 3, 4), "cone");
        assert_eq!(amesh::cell(mesh, "SHAPES", 3, 7), "0.500, 2.000, 0.000");
        // Every triangle is fur; one is also the spot (the run on a missing mesh is ignored).
        let masks = reader.require("TRIREGN").unwrap();
        let masks: Vec<u32> = (0..masks.len() / 4)
            .map(|t| crate::chunks::u32_at(masks, t, 4, 0).unwrap())
            .collect();
        assert_eq!(masks.len(), 576);
        assert!(masks.iter().all(|m| m & 1 == 1));
        assert_eq!(masks.iter().filter(|m| **m & 2 != 0).count(), 1);
        // The one submesh is the body (a missing one is ignored).
        assert!(masks.iter().all(|m| m & 4 != 0));

        let bad = crate::amod::Amod::parse(
            "[[shapes]]\nname = \"x\"\ntype = \"box\"\njoint = \"nope\"\n",
        )
        .unwrap();
        let err = compile(&file, "Fox", &amesh::MeshOptions::default(), &bad).err();
        assert_eq!(
            err.as_deref(),
            Some(r#"Fox.glb.amod: shape "x": no joint "nope""#)
        );
    }

    #[test]
    fn paths_on_the_fox() {
        let amod = crate::amod::Amod::parse(
            "[[paths]]\nname = \"tail\"\njoint = \"b_Tail01_012\"\n\
             points = [[0.0, 0.0, 0.0], [0.0, 10.0, 0.0], [5.0, 20.0, 0.0]]\n",
        )
        .unwrap();
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("Fox.glb");
        std::fs::write(&file, FOX).unwrap();
        let compiled = compile(&file, "Fox", &amesh::MeshOptions::default(), &amod).unwrap();
        let mesh = &compiled.mesh;
        assert_eq!(amesh::cell(mesh, "PATHS", 0, 1), "tail");
        assert_ne!(amesh::cell(mesh, "PATHS", 0, 3), "—");
        assert_eq!(amesh::cell(mesh, "PATHS", 0, 9), "33");

        let short = crate::amod::Amod::parse(
            "[[paths]]\nname = \"loop\"\nclosed = true\npoints = [[0.0, 0.0, 0.0], [1.0, 0.0, 0.0]]\n",
        )
        .unwrap();
        let err = compile(&file, "Fox", &amesh::MeshOptions::default(), &short).err();
        assert_eq!(
            err.as_deref(),
            Some(r#"Fox.glb.amod: path "loop": needs at least 3 points"#)
        );
    }

    #[test]
    fn events_on_the_fox() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("Fox.glb");
        std::fs::write(&file, FOX).unwrap();
        let names: Vec<String> = animations(FOX).unwrap().into_iter().map(|a| a.0).collect();
        let event = |animation: &str, name: &str, time: f32| crate::enrich::Event {
            animation: animation.into(),
            name: name.into(),
            time,
            properties: Default::default(),
        };
        let mut amod = crate::amod::Amod {
            events: vec![event(&names[1], "step", 0.5), event(&names[0], "look", 0.1)],
            ..Default::default()
        };
        let options = amesh::MeshOptions::default();
        let compiled = compile(&file, "Fox", &options, &amod).unwrap();
        let anim = compiled.animation.unwrap();
        let reader = crate::chunks::Reader::parse(&anim, aanim::FORMAT).unwrap();
        let records = reader.require("EVENTS").unwrap();
        // Sorted by clip: the first animation's event first.
        assert_eq!(crate::chunks::u32_at(records, 0, 32, 0), Some(0));
        assert_eq!(crate::chunks::u32_at(records, 1, 32, 0), Some(1));
        assert_eq!(reader.require("EVTEXT").unwrap(), b"lookstep");

        amod.events = vec![event("Dance", "x", 0.0)];
        let err = compile(&file, "Fox", &options, &amod).err().unwrap();
        assert!(err.contains(r#"event "x": no animation "Dance""#), "{err}");
        amod.events = vec![event(&names[0], "x", 99.0)];
        let err = compile(&file, "Fox", &options, &amod).err().unwrap();
        assert!(err.contains("is past the end of"), "{err}");
        // A model without a skin has no .aanim.bin for them.
        std::fs::write(&file, static_triangle()).unwrap();
        let err = compile(&file, "Fox", &options, &amod).err().unwrap();
        assert!(err.contains("events need a skinned model"), "{err}");
    }

    #[test]
    fn invalid_files_fail() {
        assert!(
            rows(b"nope")
                .unwrap_err()
                .starts_with("not a valid glTF file")
        );
    }
}
