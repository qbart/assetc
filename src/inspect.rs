//! What the Inspector shows for a file, see docs/features/inspector.md.

use std::fs;
use std::path::Path;

use crate::build::{is_noise, is_texture_source, load_source as decode, relative, strip_extension};
use crate::config::Project;
use crate::gradient::{CellGrid, Gradients, is_gradient};
use crate::hash::fnv1a64;
use crate::lut::Lut;
use crate::material::{self, AlphaMode, HeightMode};
use crate::pack::format_size;
use crate::palette::{Palette, is_palette};
use crate::plan::{self, Job, join, split_dir};
use crate::texture::{self, ColorSpace, Image};
use crate::{aanim, amesh, atex, font, manifest, model};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Location {
    Input,
    Output,
}

#[derive(Debug, Default)]
pub struct Inspection {
    pub name: String,
    /// Project-relative path, or the full path outside the project.
    pub path: String,
    pub missing: bool,
    pub rows: Vec<(&'static str, String)>,
    pub preview: Option<Image>,
    /// Which of R, G, B, A the previewed file actually has.
    pub channels: [bool; 4],
    /// Shown instead of a preview, e.g. for unsupported formats.
    pub note: Option<String>,
    /// Environment map faces in cube layer order (+X, −X, +Y, −Y, +Z, −Z).
    pub cubemap: Option<Vec<Image>>,
    /// A parsed color LUT.
    pub lut: Option<Lut>,
    /// `preview` is a rendered font specimen, not an image file: no tiling, channels or 3D.
    pub specimen: bool,
    /// A glTF model that parsed, previewed in 3D by the canvas.
    pub model: bool,
    /// A texture's mip levels after level 0 (which is `preview`): a compiled texture's, or
    /// the ones the build will write for a texture source.
    pub mips: Vec<Image>,
    /// The chain the build writes for a texture source; see
    /// docs/features/mipmaps.md#mipmaps-tab.
    pub mip_chain: Option<MipChain>,
    /// For a texture source only packed into another texture (an opacity file, an ORM
    /// input): that texture's output path.
    pub packed_into: Option<String>,
    /// A compiled mesh's triangles by meshlet, for the canvas.
    pub compiled_mesh: Option<crate::amesh::Preview>,
    /// The compiled mesh file itself, for the Chunks view.
    pub compiled_bytes: Option<Vec<u8>>,
    /// Its material slots, as found in the output (`None` when missing or unreadable).
    pub compiled_materials: Vec<Option<MaterialPreview>>,
    /// `compiled_bytes` is an `.afont.bin`, and `preview` its atlas (if found).
    pub compiled_font: bool,
    /// An atlas' frames (name and rectangle in `preview`), drawn over it; see
    /// docs/features/atlases.md#inspector.
    pub atlas_frames: Vec<(String, [u32; 4])>,
    /// `compiled_bytes` is a compiled schema, data file, graph or tree, shown as its chunks;
    /// see docs/features/inspector.md#compiled-data.
    pub compiled_data: bool,
    /// A compiled animation read back, to play on its companion mesh (`compiled_mesh`), or
    /// why there is no mesh to play it on; see docs/features/models.md#compiled-animation-preview.
    pub compiled_animation: Option<(crate::aanim::Decoded, Option<String>)>,
    /// The file's data as a table, for files without a preview (manifest, `.amat.bin`).
    pub data: Option<DataTable>,
    /// A pack's header and contents, for its views; see docs/features/pack.md#views.
    pub pack: Option<crate::pack::Contents>,
    /// A model's animations: name and duration in seconds.
    pub animations: Vec<(String, f32)>,
    /// A model's first skin's named joints, for its locators.
    pub joints: Vec<String>,
    /// A compiled texture's type and usage (`2D, normal`), for the Assets tab; see
    /// docs/features/inspector.md#assets-tab.
    pub texture_type: Option<String>,
    /// The other glTF models of the input, input-relative and sorted, for locator previews.
    pub models: Vec<String>,
}

/// The mip chain the build writes for a texture source.
#[derive(Debug, Default)]
pub struct MipChain {
    /// One per level written, level 0 first.
    pub levels: Vec<MipLevel>,
    /// The levels of a full chain: the most the texture can have.
    pub full: usize,
    /// Why its `.amipmap` cannot be used, if it has one that cannot.
    pub problem: Option<String>,
    /// The cutoff and method of the mask material it is the base color of, whose coverage it
    /// keeps unless its own `[mipmaps]` says otherwise; see
    /// docs/features/textures.md#alpha-coverage.
    pub material: Option<texture::MaskAlpha>,
}

#[derive(Debug)]
pub struct MipLevel {
    pub width: u32,
    pub height: u32,
    /// The file it comes from, as shown, and whether that was found by name; `None` for
    /// level 0 and generated levels.
    pub file: Option<(String, bool)>,
    /// Why its file cannot be used.
    pub problem: Option<String>,
}

/// A file's data as a table, for the canvas; see docs/features/inspector.md#data-tables.
#[derive(Debug, Clone, Default)]
pub struct DataTable {
    pub header: String,
    pub columns: Vec<&'static str>,
    pub rows: Vec<DataRow>,
    /// Rows can be filtered by text (the manifest view).
    pub filterable: bool,
}

#[derive(Debug, Clone, Default)]
pub struct DataRow {
    pub cells: Vec<String>,
    /// Drawn in `TEXT_WEAK`.
    pub weak: bool,
    /// A color swatch (sRGB) before the text of the cell in this column.
    pub swatch: Option<(usize, [u8; 3])>,
    /// What the filter matches, lowercase.
    pub filter: String,
}

/// Face file stems of an environment map folder, in cube layer order.
pub const CUBE_FACES: [&str; 6] = ["px", "nx", "py", "ny", "pz", "nz"];

/// Whether `dir` is an environment map folder (`*.env`, any case).
pub fn is_environment_map(dir: &Path) -> bool {
    dir.extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("env"))
}

#[derive(Clone, Copy)]
enum Kind {
    SourceTexture,
    Noise,
    Gradient,
    Palette,
    Schema,
    Graph,
    Tree,
    Data,
    Hdr,
    MaterialSource,
    Shader,
    CustomMaterialSource,
    Spirv,
    ColorLut,
    Font,
    Model,
    CompiledTexture,
    CompiledMaterial,
    CompiledMesh,
    CompiledAnimation,
    CompiledFont,
    CompiledSchema,
    CompiledData,
    CompiledGraph,
    CompiledTree,
    CompiledAtlas,
    CompiledGradient,
    CompiledPalette,
    CompiledShader,
    CompiledCustomMaterial,
    CompiledCollider,
    Manifest,
    Pack,
    Ignored,
    File,
}

impl Kind {
    fn name(self) -> &'static str {
        match self {
            Self::SourceTexture => "Source texture",
            Self::Noise => "Noise",
            Self::Gradient => "Gradient",
            Self::Palette => "Palette",
            Self::Schema => "Schema",
            Self::Graph => "Graph",
            Self::Tree => "Tree",
            Self::Data => "Data",
            Self::Hdr => "HDR environment map",
            Self::MaterialSource => "Material source",
            Self::Shader => "Shader",
            Self::CustomMaterialSource => "Custom material",
            Self::Spirv => "SPIR-V",
            Self::ColorLut => "Color LUT",
            Self::Font => "Font",
            Self::Model => "Model",
            Self::CompiledTexture => "Compiled texture",
            Self::CompiledMaterial => "Compiled material",
            Self::CompiledMesh => "Compiled mesh",
            Self::CompiledAnimation => "Compiled animation",
            Self::CompiledFont => "Compiled font",
            Self::CompiledSchema => "Compiled schema",
            Self::CompiledData => "Compiled data",
            Self::CompiledGraph => "Compiled graph",
            Self::CompiledTree => "Compiled tree",
            Self::CompiledAtlas => "Compiled atlas",
            Self::CompiledGradient => "Compiled gradients",
            Self::CompiledPalette => "Compiled palette",
            Self::CompiledShader => "Compiled shader",
            Self::CompiledCustomMaterial => "Compiled custom material",
            Self::CompiledCollider => "Compiled collider",
            Self::Manifest => "Manifest",
            Self::Pack => "Pack",
            Self::Ignored => "Ignored",
            Self::File => "File",
        }
    }
}

pub fn inspect(project: &Project, location: Location, file: &Path) -> Inspection {
    let mut out = Inspection {
        name: file
            .file_name()
            .map_or_else(String::new, |n| n.to_string_lossy().into_owned()),
        path: project
            .root
            .as_deref()
            .and_then(|root| file.strip_prefix(root).ok())
            .unwrap_or(file)
            .display()
            .to_string(),
        ..Default::default()
    };
    let meta = match fs::metadata(file) {
        Ok(meta) if meta.is_file() => meta,
        Ok(meta) if meta.is_dir() => {
            if location == Location::Input && crate::atlas::is_atlas(file) {
                atlas_folder(project, file, &mut out);
            } else {
                folder(location, file, &mut out);
            }
            return out;
        }
        _ => {
            out.missing = true;
            return out;
        }
    };

    // By name: compiled extensions have two parts (`amesh.bin`).
    let has_ext = |ext: &str| {
        file.file_name()
            .and_then(|n| n.to_str())
            .is_some_and(|n| n.to_ascii_lowercase().ends_with(&format!(".{ext}")))
    };
    let dir = match location {
        Location::Input => project.input_dir(),
        Location::Output => project.output_dir(),
    };
    let rel = dir
        .as_deref()
        .and_then(|dir| relative(dir, file).ok())
        .unwrap_or_else(|| out.name.clone());
    let material_name = split_dir(&rel)
        .1
        .strip_suffix(material::SOURCE_SUFFIX)
        .filter(|name| !name.is_empty());
    let kind = match location {
        Location::Input if material_name.is_some() => Kind::MaterialSource,
        Location::Input if crate::shader::is_shader(file) => Kind::Shader,
        Location::Input if crate::acmat::is_custom_material(file) => Kind::CustomMaterialSource,
        Location::Input if crate::shader::is_spirv(file) => Kind::Spirv,
        Location::Input if has_ext("cube") => Kind::ColorLut,
        Location::Input if is_noise(file) => Kind::Noise,
        Location::Input if is_gradient(file) => Kind::Gradient,
        Location::Input if is_palette(file) => Kind::Palette,
        Location::Input if crate::aschema::is_schema(file) => Kind::Schema,
        Location::Input if crate::agraph::is_graph(file) => Kind::Graph,
        Location::Input if crate::atree::is_tree(file) => Kind::Tree,
        Location::Input if crate::adata::is_data(file) => Kind::Data,
        Location::Input if crate::hdr::is_hdr(file) => Kind::Hdr,
        Location::Input if font::is_font(file) => Kind::Font,
        Location::Input if model::is_model(file) => Kind::Model,
        Location::Input if is_texture_source(file) => Kind::SourceTexture,
        Location::Input => Kind::Ignored,
        Location::Output if has_ext(manifest::Kind::Texture.extension()) => Kind::CompiledTexture,
        Location::Output if has_ext(manifest::Kind::Material.extension()) => Kind::CompiledMaterial,
        Location::Output if has_ext(manifest::Kind::Mesh.extension()) => Kind::CompiledMesh,
        Location::Output if has_ext(manifest::Kind::Animation.extension()) => {
            Kind::CompiledAnimation
        }
        Location::Output if has_ext(manifest::Kind::Font.extension()) => Kind::CompiledFont,
        Location::Output if has_ext(manifest::Kind::Schema.extension()) => Kind::CompiledSchema,
        Location::Output if has_ext(manifest::Kind::Data.extension()) => Kind::CompiledData,
        Location::Output if has_ext(manifest::Kind::Graph.extension()) => Kind::CompiledGraph,
        Location::Output if has_ext(manifest::Kind::Tree.extension()) => Kind::CompiledTree,
        Location::Output if has_ext(manifest::Kind::Atlas.extension()) => Kind::CompiledAtlas,
        Location::Output if has_ext(manifest::Kind::Gradient.extension()) => Kind::CompiledGradient,
        Location::Output if has_ext(manifest::Kind::Palette.extension()) => Kind::CompiledPalette,
        Location::Output if has_ext(manifest::Kind::Shader.extension()) => Kind::CompiledShader,
        Location::Output if has_ext(manifest::Kind::CustomMaterial.extension()) => {
            Kind::CompiledCustomMaterial
        }
        Location::Output if has_ext(manifest::Kind::Collider.extension()) => Kind::CompiledCollider,
        Location::Output if rel == manifest::FILE_NAME => Kind::Manifest,
        Location::Output if crate::pack::is_pack(file) => Kind::Pack,
        Location::Output => Kind::File,
    };
    out.rows.push(("Kind", kind.name().into()));
    out.rows.push(("Size", format_size(meta.len())));

    let result = match kind {
        Kind::SourceTexture => source_texture(project, file, &rel, &mut out),
        Kind::Noise => {
            noise_rows(file, &mut out).and_then(|()| source_texture(project, file, &rel, &mut out))
        }
        Kind::Gradient => gradient_rows(file, &mut out)
            .and_then(|()| source_texture(project, file, &rel, &mut out)),
        Kind::Palette => palette_rows(file, &mut out)
            .and_then(|()| source_texture(project, file, &rel, &mut out)),
        Kind::Schema => schema_rows(file, &mut out),
        Kind::Graph => graph_rows(file, &mut out),
        Kind::Tree => tree_rows(file, &mut out),
        Kind::Data => data_rows(project, file, &rel, &mut out),
        Kind::Hdr => hdr_rows(project, file, &rel, &mut out),
        Kind::MaterialSource => material_source(project, file, &rel, &mut out),
        Kind::Shader => shader_rows(project, &rel, &mut out),
        Kind::CustomMaterialSource => custom_material_rows(project, file, &rel, &mut out),
        Kind::Spirv => fs::read(file)
            .map_err(|e| e.to_string())
            .and_then(|bytes| spirv_rows(&bytes, &mut out)),
        Kind::ColorLut => color_lut(project, file, &rel, &mut out),
        Kind::Font => font_rows(project, file, &rel, &mut out),
        Kind::Model => model_rows(project, file, &rel, &mut out),
        Kind::CompiledTexture => compiled_texture(file, &rel, &mut out),
        Kind::CompiledMaterial => compiled_material(project, file, &rel, &mut out),
        Kind::CompiledMesh => fs::read(file)
            .map_err(|e| e.to_string())
            .and_then(|bytes| Ok((amesh::rows(&bytes)?, amesh::preview(&bytes)?, bytes)))
            .map(|(rows, preview, bytes)| {
                out.rows.extend(rows);
                asset_rows(&rel, &mut out);
                out.compiled_materials = compiled_materials(project, &preview.materials);
                out.compiled_mesh = Some(preview);
                out.compiled_bytes = Some(bytes);
            }),
        Kind::CompiledAnimation => fs::read(file)
            .map_err(|e| e.to_string())
            .and_then(|bytes| Ok((aanim::rows(&bytes)?, aanim::decode(&bytes)?)))
            .map(|(rows, decoded)| {
                out.rows.extend(rows);
                asset_rows(&rel, &mut out);
                // The companion mesh, next to it.
                let mesh_path = file.with_file_name(format!(
                    "{}.{}",
                    file.file_name()
                        .and_then(|n| n.to_str())
                        .and_then(|n| n.get(..n.len().checked_sub(".aanim.bin".len())?))
                        .unwrap_or_default(),
                    manifest::Kind::Mesh.extension()
                ));
                let name = mesh_path
                    .file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_default();
                let mesh = fs::read(&mesh_path)
                    .ok()
                    .and_then(|bytes| amesh::preview(&bytes).ok());
                let missing = match &mesh {
                    Some(m) if m.skeleton.is_empty() => {
                        Some(format!("No skinned {name} to play on"))
                    }
                    Some(m) if m.skeleton.len() != decoded.joint_count as usize => Some(format!(
                        "{name} has {} joints, the animation {}",
                        m.skeleton.len(),
                        decoded.joint_count
                    )),
                    Some(_) => None,
                    None => Some(format!("No skinned {name} to play on")),
                };
                if let Some(mesh) = mesh.filter(|_| missing.is_none()) {
                    out.compiled_materials = compiled_materials(project, &mesh.materials);
                    out.compiled_mesh = Some(mesh);
                }
                out.compiled_animation = Some((decoded, missing));
                out.compiled_bytes = fs::read(file).ok();
            }),
        Kind::CompiledFont => compiled_font(project, file, &rel, &mut out),
        Kind::CompiledSchema
        | Kind::CompiledData
        | Kind::CompiledGraph
        | Kind::CompiledTree
        | Kind::CompiledAtlas
        | Kind::CompiledGradient
        | Kind::CompiledPalette
        | Kind::CompiledShader
        | Kind::CompiledCustomMaterial
        | Kind::CompiledCollider => fs::read(file)
            .map_err(|e| e.to_string())
            .and_then(|bytes| Ok((crate::compiled::rows(&bytes)?, bytes)))
            .map(|(rows, bytes)| {
                out.rows.extend(rows);
                asset_rows(&rel, &mut out);
                out.compiled_data = true;
                out.compiled_bytes = Some(bytes);
            }),
        Kind::Manifest => manifest(file, &mut out),
        Kind::Pack => pack_rows(project, file, &mut out),
        Kind::Ignored | Kind::File => Ok(()),
    };
    if let Err(message) = result {
        out.preview = None;
        // A LUT has no image to fall back on, so the canvas shows the error itself.
        out.note = matches!(
            kind,
            Kind::ColorLut
                | Kind::CompiledMesh
                | Kind::CompiledMaterial
                | Kind::Manifest
                | Kind::Pack
        )
        .then(|| message.clone());
        out.rows.push(("Error", message));
    }
    out
}

fn source_texture(
    project: &Project,
    file: &Path,
    rel: &str,
    out: &mut Inspection,
) -> Result<(), String> {
    let (image, color) = decode(file)?;
    let rgb = color.has_color();
    out.channels = [rgb, rgb, rgb, color.has_alpha()];
    let (width, height) = image.dimensions();
    let mut image = image;
    let asset_path = strip_extension(rel);
    out.rows
        .push(("Dimensions", format!("{width} × {height} px")));
    if !is_noise(file)
        && !is_gradient(file)
        && !is_palette(file)
        && let Ok(Some(amod)) = crate::amod::read(file)
        && !amod.modifiers.is_empty()
    {
        out.rows
            .push(("Modifiers", crate::noise::modifier_summary(&amod.modifiers)));
    }
    asset_rows(asset_path, out);

    let color_name = |color| match color {
        ColorSpace::Srgb => "sRGB",
        ColorSpace::Linear => "linear",
    };
    let mut output = None;
    match project
        .input_dir()
        .map(|dir| plan::plan(&dir, &project.config))
    {
        Some(Ok(plan)) => {
            let uses = plan.uses.get(rel).map(Vec::as_slice).unwrap_or_default();
            if !uses.is_empty() {
                let materials: Vec<_> = uses
                    .iter()
                    .map(|u| format!("{} ({})", u.material, u.slot.name()))
                    .collect();
                out.rows.push(("Material", materials.join(", ")));
            }
            let orm_use = uses.iter().find_map(|u| {
                let channel = u.slot.orm_channel()?;
                let orm_path = format!("{}.orm", u.material.strip_suffix(".amat.bin")?);
                Some((plan.by_asset_path(&orm_path)?, channel))
            });
            // The base color texture it is the alpha of; see docs/features/materials.md#opacity.
            let alpha_of = plan.assets.iter().find(|a| {
                matches!(&a.job, Job::Texture { source, alpha: Some(alpha), .. }
                    if alpha == rel && source != rel)
            });
            // What its `.amipmap` fails with; see docs/features/mipmaps.md#build.
            let amipmap = format!("{rel}{}", crate::mipmap::SUFFIX);
            let failure = plan.failures.iter().find(|f| f.source == amipmap);
            let input = project.input_dir().unwrap_or_default();
            if let Some(asset) = plan.texture(rel)
                && let Job::Texture {
                    color,
                    usage,
                    mipmaps,
                    custom,
                    coverage,
                    r16,
                    ..
                } = &asset.job
            {
                out.rows.push(("Color", color_name(*color).into()));
                if *r16 {
                    // See docs/features/textures.md#16-bit-textures.
                    match crate::build::load_red16(file) {
                        Ok((gray, deep)) => {
                            let bits = if deep { 16 } else { 8 };
                            out.rows
                                .push(("Format", format!("R16_UNORM, from {bits} bits")));
                            image = r16_mips(gray, *mipmaps, out);
                        }
                        Err(e) => out.rows.push(("Format", e)),
                    }
                } else if crate::mipmap::applies_to(file) {
                    let own = crate::build::own_mipmaps(file).unwrap_or_default();
                    image = source_mips(
                        &input,
                        image,
                        (*color, *mipmaps),
                        (custom.as_ref(), *coverage, own),
                        out,
                    );
                }
                let levels = match &out.mip_chain {
                    Some(chain) => chain.levels.len(),
                    None if *mipmaps => texture::level_count(width, height),
                    None => 1,
                };
                out.rows.push(("Mip levels", levels.to_string()));
                if let (Some(chain), Some(_)) = (&out.mip_chain, custom) {
                    let problem = chain
                        .problem
                        .clone()
                        .or_else(|| chain.levels.iter().find_map(|l| l.problem.clone()));
                    let files = chain.levels.iter().filter(|l| l.file.is_some()).count();
                    let value =
                        problem.unwrap_or_else(|| format!("{files} of {levels} levels from files"));
                    out.rows.push(("Custom mipmaps", value));
                }
                // See docs/features/textures.md#alpha-coverage.
                if levels > 1
                    && !*r16
                    && let Some(c) = texture::coverage(
                        *coverage,
                        crate::build::own_mipmaps(file).unwrap_or_default().own(),
                    )
                {
                    let method = match c.method {
                        texture::CoverageMethod::Texels => "texels",
                        texture::CoverageMethod::Bilinear => "bilinear",
                    };
                    out.rows.push((
                        "Alpha coverage",
                        format!("{method}, cutoff {:.2}", c.cutoff),
                    ));
                }
                // See docs/features/textures.md#block-size.
                let target = crate::atex::Target::of(&project.config.textures).for_usage(*usage);
                if let Some(warning) = target.block_warning(width, height) {
                    out.rows.push(("Warning", warning));
                }
                output = Some((asset.output.clone(), ""));
            } else if let Some(base) = alpha_of {
                out.rows
                    .push(("Color", color_name(ColorSpace::Linear).into()));
                out.packed_into = Some(base.output.clone());
                output = Some((base.output.clone(), " (alpha)"));
            } else if let Some((orm, channel)) = orm_use {
                out.rows
                    .push(("Color", color_name(ColorSpace::Linear).into()));
                out.packed_into = Some(orm.output.clone());
                if crate::mipmap::applies_to(file) {
                    image = source_mips(
                        &input,
                        image,
                        (ColorSpace::Linear, true),
                        (None, None, Default::default()),
                        out,
                    );
                }
                let levels = texture::level_count(width, height);
                out.rows.push(("Mip levels", levels.to_string()));
                let channel = [" (channel R)", " (channel G)", " (channel B)"][channel];
                output = Some((orm.output.clone(), channel));
            }
            if let Some(failure) = failure {
                out.rows.push(("Custom mipmaps", failure.message.clone()));
                out.mip_chain.get_or_insert_default().problem = Some(failure.message.clone());
            }
        }
        Some(Err(e)) => {
            out.rows.push(("Color", e.to_string()));
            out.rows.push(("Mip levels", e.to_string()));
        }
        None => {}
    }

    let (output_rel, note) =
        output.unwrap_or_else(|| (manifest::Kind::Texture.output_path(asset_path), ""));
    output_row(project, &output_rel, note, out);

    out.preview = Some(image);
    Ok(())
}

/// The levels the build writes for the texture source `base`, for the Mipmaps tab: fills
/// `out.mips` and `out.mip_chain` and returns level 0. A level whose file cannot be used is
/// shown generated, with its problem. `material` is a mask material's alpha, `own` the image's
/// `[mipmaps]`: the alpha coverage the levels keep. See docs/features/mipmaps.md#mipmaps-tab.
fn source_mips(
    input: &Path,
    base: Image,
    (color, mipmaps): (ColorSpace, bool),
    (custom, material, own): (
        Option<&crate::mipmap::Chain>,
        Option<texture::MaskAlpha>,
        crate::amod::Mipmaps,
    ),
    out: &mut Inspection,
) -> Image {
    use crate::mipmap::Level;
    let full = texture::level_count(base.width, base.height);
    let (levels, problem) = match custom {
        Some(chain) => crate::mipmap::levels(base, color, chain, |rel| {
            decode(&input.join(rel)).map(|(image, _)| image)
        }),
        None => {
            let images = if mipmaps {
                texture::mip_chain(base, color)
            } else {
                vec![base]
            };
            let generated = |image| Level {
                image,
                file: None,
                problem: None,
            };
            (images.into_iter().map(generated).collect(), None)
        }
    };
    let mut chain = MipChain {
        levels: Vec::new(),
        full,
        problem,
        material,
    };
    let mut images = Vec::new();
    let from_file: Vec<bool> = levels
        .iter()
        .map(|l| l.file.is_some() && l.problem.is_none())
        .collect();
    for level in levels {
        chain.levels.push(MipLevel {
            width: level.image.width,
            height: level.image.height,
            file: level.file.map(|f| (f.shown, f.named)),
            problem: level.problem,
        });
        images.push(level.image);
    }
    out.mip_chain = Some(chain);
    // As the build writes them; see docs/features/textures.md#alpha-coverage.
    if let Some(c) = texture::coverage(material, own.own()) {
        texture::keep_coverage(&mut images, &from_file, c);
    }
    let base = images.remove(0);
    out.mips = images;
    base
}

/// The levels the build writes for a 16-bit texture, shown in 8 bits: fills `out.mips` and
/// `out.mip_chain` and returns level 0. See docs/features/textures.md#16-bit-textures.
fn r16_mips(base: texture::Gray16, mipmaps: bool, out: &mut Inspection) -> Image {
    let full = texture::level_count(base.width, base.height);
    let levels = if mipmaps {
        texture::mip_chain16(base)
    } else {
        vec![base]
    };
    out.mip_chain = Some(MipChain {
        levels: levels
            .iter()
            .map(|l| MipLevel {
                width: l.width,
                height: l.height,
                file: None,
                problem: None,
            })
            .collect(),
        full,
        ..Default::default()
    });
    let mut images: Vec<Image> = levels.iter().map(texture::Gray16::narrowed).collect();
    let base = images.remove(0);
    out.mips = images;
    base
}

fn compiled_texture(file: &Path, rel: &str, out: &mut Inspection) -> Result<(), String> {
    let bytes = fs::read(file).map_err(|e| e.to_string())?;
    let info = atex::read(&bytes)?;
    let usage = info.usage.clone();
    out.texture_type = Some(format!("{}, {usage}", info.type_name()));
    out.rows.push(("Type", info.type_name()));
    out.rows.push(("Usage", usage));
    out.rows.push((
        "Dimensions",
        if info.depth > 1 {
            format!("{} × {} × {} px", info.width, info.height, info.depth)
        } else {
            format!("{} × {} px", info.width, info.height)
        },
    ));
    out.rows.push(("Format", info.format_name().to_owned()));
    out.rows.push((
        "Color space",
        if info.srgb { "sRGB" } else { "linear" }.into(),
    ));
    out.rows.push(("Mip levels", info.levels.to_string()));
    out.rows.push(("Channels", info.channels()));
    out.rows.push(("Compression", info.compression()));
    asset_rows(manifest::Kind::Texture.asset_path(rel), out);

    match info.level0 {
        Some(level) => {
            out.preview = Some(level);
            out.mips = info.mips;
            out.channels = [true; 4];
        }
        None => out.note = Some("No preview for this format".into()),
    }
    Ok(())
}

fn noise_rows(file: &Path, out: &mut Inspection) -> Result<(), String> {
    let text = fs::read_to_string(file).map_err(|e| e.to_string())?;
    let n = crate::noise::parse(&text)?;
    out.rows.push(("Type", n.kind.name().to_owned()));
    let specs = n.kind.specs();
    for (i, spec) in specs.iter().enumerate() {
        out.rows.push((spec.label, n.params.display(specs, i)));
    }
    out.rows
        .push(("Modifiers", crate::noise::modifier_summary(&n.modifiers)));
    Ok(())
}

fn gradient_rows(file: &Path, out: &mut Inspection) -> Result<(), String> {
    let text = fs::read_to_string(file).map_err(|e| e.to_string())?;
    let gradients = Gradients::parse(&text)?;
    out.rows
        .push(("Gradients", gradients.gradients.len().to_string()));
    grid_rows(&gradients, out);
    Ok(())
}

/// See docs/features/graphs.md#info-tab.
fn graph_rows(file: &Path, out: &mut Inspection) -> Result<(), String> {
    use crate::agraph::{DIALECT, Graph};
    let text = fs::read_to_string(file).map_err(|e| e.to_string())?;
    let graph = Graph::parse(&text)?;
    out.rows.push(("Dialect", DIALECT.into()));
    out.rows.push(("Nodes", graph.nodes.len().to_string()));
    out.rows.push(("Edges", graph.edges.len().to_string()));
    let problems = graph.check().len();
    out.rows.push((
        "Problems",
        match problems {
            0 => "none".into(),
            1 => "1 error".into(),
            n => format!("{n} errors"),
        },
    ));
    Ok(())
}

/// See docs/features/trees.md#info-tab.
fn tree_rows(file: &Path, out: &mut Inspection) -> Result<(), String> {
    use crate::atree::{DIALECT, depth, parse};
    let text = fs::read_to_string(file).map_err(|e| e.to_string())?;
    let tree = parse(&text)?;
    out.rows.push(("Dialect", DIALECT.into()));
    out.rows.push(("Nodes", tree.nodes.len().to_string()));
    out.rows.push(("Depth", depth(&tree).to_string()));
    let problems = tree.check().len();
    out.rows.push((
        "Problems",
        match problems {
            0 => "none".into(),
            1 => "1 error".into(),
            n => format!("{n} errors"),
        },
    ));
    Ok(())
}

/// See docs/features/hdr.md#preview-and-inspector.
fn hdr_rows(project: &Project, file: &Path, rel: &str, out: &mut Inspection) -> Result<(), String> {
    let hdr = crate::hdr::read(file)?;
    let size = crate::hdr::face_size(hdr.height);
    out.rows
        .push(("Dimensions", format!("{} × {} px", hdr.width, hdr.height)));
    out.rows.push(("Face size", format!("{size} px")));
    out.rows
        .push(("Mip levels", (size.trailing_zeros() + 1).to_string()));
    let asset_path = strip_extension(rel);
    asset_rows(asset_path, out);
    output_row(project, &format!("{asset_path}.atex.bin"), "", out);
    // The lighting maps, sized as hdr::specular and hdr::irradiance make them.
    let settings = &project.config.environments;
    if settings.lighting {
        let specular = size
            .max(crate::hdr::MIN_SOURCE)
            .min(settings.specular_size as usize);
        let levels = specular.trailing_zeros() - 1;
        path_row(
            project,
            "Specular map",
            &format!("{asset_path}.specular.atex.bin"),
            &format!(" ({specular} px, {levels} levels)"),
            out,
        );
        path_row(
            project,
            "Irradiance map",
            &format!("{asset_path}.irradiance.atex.bin"),
            &format!(" ({} px)", settings.irradiance_size),
            out,
        );
    }
    out.cubemap = Some(preview_faces(&hdr));
    Ok(())
}

/// An HDR environment map's cube faces for the 3D view: at most 512 px, clamped to 0–1, sRGB.
pub fn hdr_faces(file: &Path) -> Result<Vec<Image>, String> {
    Ok(preview_faces(&crate::hdr::read(file)?))
}

fn preview_faces(hdr: &crate::hdr::Hdr) -> Vec<Image> {
    let size = crate::hdr::face_size(hdr.height);
    let preview = hdr.cubemap(size.min(512));
    let encode = assetc_colors::space::linear_to_srgb_byte;
    let level = &preview[0];
    level
        .faces
        .iter()
        .map(|face| Image {
            width: level.size as u32,
            height: level.size as u32,
            pixels: face
                .iter()
                .flat_map(|t| [encode(t[0]), encode(t[1]), encode(t[2]), 255])
                .collect(),
        })
        .collect()
}

/// See docs/features/instances.md#info-tab.
fn data_rows(project: &Project, file: &Path, _: &str, out: &mut Inspection) -> Result<(), String> {
    use crate::adata::{DataFile, load_schema};
    let text = fs::read_to_string(file).map_err(|e| e.to_string())?;
    let data = DataFile::parse(&text)?;
    out.rows.push(("Dialect", crate::aschema::DIALECT.into()));
    let (_, schema) = load_schema(file, &data);
    let shown = if data.schema.is_empty() {
        "—".into()
    } else if schema.is_err() {
        format!("{} (not found)", data.schema)
    } else {
        data.schema.clone()
    };
    out.rows.push(("Schema", shown));
    out.rows
        .push(("Instances", data.instances.len().to_string()));
    let assets = project
        .input_dir()
        .map(|input| crate::adata::asset_files(&input));
    let others = project
        .input_dir()
        .map(|input| crate::adata::others(&input, file, &data))
        .unwrap_or_default();
    let problems = schema
        .map(|s| data.check_with(&s, assets.as_deref(), &others))
        .unwrap_or_default();
    let warnings = problems.iter().filter(|p| p.warning).count();
    let errors = problems.len() - warnings;
    let plural = |n: usize, one: &str| format!("{n} {one}{}", if n == 1 { "" } else { "s" });
    out.rows.push((
        "Problems",
        match (errors, warnings) {
            (0, 0) => "none".into(),
            (e, 0) => plural(e, "error"),
            (0, w) => plural(w, "warning"),
            (e, w) => format!("{}, {}", plural(e, "error"), plural(w, "warning")),
        },
    ));
    Ok(())
}

/// See docs/features/schemas.md#info-tab.
fn schema_rows(file: &Path, out: &mut Inspection) -> Result<(), String> {
    use crate::aschema::{Body, DIALECT, Schema};
    let text = fs::read_to_string(file).map_err(|e| e.to_string())?;
    let schema = Schema::parse(&text)?;
    out.rows.push(("Dialect", DIALECT.into()));
    let structs = schema
        .types
        .iter()
        .filter(|t| matches!(t.body, Body::Struct { .. }))
        .count();
    let enums = schema.types.len() - structs;
    let plural = |n: usize, one: &str| format!("{n} {one}{}", if n == 1 { "" } else { "s" });
    out.rows.push((
        "Types",
        match (structs, enums) {
            (0, 0) => "none".into(),
            (s, 0) => plural(s, "struct"),
            (0, e) => plural(e, "enum"),
            (s, e) => format!("{}, {}", plural(s, "struct"), plural(e, "enum")),
        },
    ));
    let fields: usize = schema
        .types
        .iter()
        .map(|t| match &t.body {
            Body::Struct { fields, .. } => fields.len(),
            Body::Enum { .. } => 0,
        })
        .sum();
    out.rows.push(("Fields", fields.to_string()));
    let problems = schema.check().len();
    out.rows.push((
        "Problems",
        if problems == 0 {
            "none".into()
        } else {
            plural(problems, "error")
        },
    ));
    Ok(())
}

fn palette_rows(file: &Path, out: &mut Inspection) -> Result<(), String> {
    let text = fs::read_to_string(file).map_err(|e| e.to_string())?;
    let palette = Palette::parse(&text)?;
    out.rows.push(("Colors", palette.colors.len().to_string()));
    grid_rows(&palette, out);
    Ok(())
}

/// Cell, Grid and Layout of an `.agradient` or `.apalette` file.
fn grid_rows(grid: &impl CellGrid, out: &mut Inspection) {
    let [_, _, cell_width, cell_height] = grid.grid();
    out.rows
        .push(("Cell", format!("{cell_width} × {cell_height} px")));
    out.rows
        .push(("Grid", format!("{} × {}", grid.columns(), grid.rows())));
    out.rows.push(("Layout", grid.layout().key().into()));
}

fn font_rows(
    project: &Project,
    file: &Path,
    rel: &str,
    out: &mut Inspection,
) -> Result<(), String> {
    let data = fs::read(file).map_err(|e| e.to_string())?;
    out.rows.extend(font::rows(&data)?);
    // Compiled to an `.afont.bin` and its atlas, see docs/features/fonts.md#build.
    let afont = format!("{}.afont.bin", strip_extension(rel));
    out.rows.push(("Asset path", afont.clone()));
    output_row(project, &afont, "", out);
    out.preview = Some(font::specimen(&data)?);
    out.channels = [true; 4];
    out.specimen = true;
    Ok(())
}

/// See docs/features/fonts.md#compiled-fonts.
fn compiled_font(
    project: &Project,
    file: &Path,
    rel: &str,
    out: &mut Inspection,
) -> Result<(), String> {
    let bytes = fs::read(file).map_err(|e| e.to_string())?;
    let (mut rows, atlas) = font::afont_rows(&bytes)?;
    let entry = project.output_dir().and_then(|output| {
        let entries = manifest::decode(&fs::read(output.join(manifest::FILE_NAME)).ok()?).ok()?;
        let entry = entries.into_iter().find(|e| e.id == atlas)?;
        let level = atex::read(&fs::read(output.join(&entry.path)).ok()?)
            .ok()?
            .level0?;
        Some((entry.path, level))
    });
    let at = rows
        .iter()
        .position(|(k, _)| *k == "Distance range")
        .map_or(rows.len(), |i| i + 1);
    match entry {
        Some((path, level)) => {
            let row = format!("{} × {} px ({path})", level.width, level.height);
            rows.insert(at, ("Atlas", row));
            out.preview = Some(level);
            out.channels = [true; 4];
            out.specimen = true;
        }
        None => {
            rows.insert(at, ("Atlas", "not found".into()));
            out.note = Some("Atlas not found".into());
        }
    }
    out.rows.extend(rows);
    asset_rows(rel, out);
    out.compiled_font = true;
    out.compiled_bytes = Some(bytes);
    Ok(())
}

/// Every glTF model under `input`, input-relative with `/`, sorted.
fn input_models(input: &Path) -> Vec<String> {
    fn walk(dir: &Path, input: &Path, out: &mut Vec<String>) {
        let Ok(entries) = fs::read_dir(dir) else {
            return;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                walk(&path, input, out);
            } else if model::is_model(&path)
                && let Ok(rel) = crate::build::relative(input, &path)
            {
                out.push(rel);
            }
        }
    }
    let mut out = Vec::new();
    walk(input, input, &mut out);
    out.sort();
    out
}

fn model_rows(
    project: &Project,
    file: &Path,
    rel: &str,
    out: &mut Inspection,
) -> Result<(), String> {
    let data = fs::read(file).map_err(|e| e.to_string())?;
    out.rows.extend(model::rows(&data)?);
    out.animations = model::animations(&data)?;
    out.joints = model::joint_names(&data)?;
    out.model = true;
    if let Some(input) = project.input_dir() {
        out.models = input_models(&input);
        out.models.retain(|m| m != rel);
    }
    // Compiled to an `.amesh.bin` and more, see docs/features/models.md#build.
    match mesh_options(project, file, rel) {
        Ok(options) => {
            out.rows.push((
                "Meshlet limits",
                format!(
                    "{} vertices, {} triangles",
                    options.meshlet_max_vertices, options.meshlet_max_triangles
                ),
            ));
            let ratios: Vec<String> = options
                .lod_ratios
                .iter()
                .map(|r| format!("{}%", (r * 100.0).round()))
                .collect();
            out.rows.push((
                "Levels of detail",
                if ratios.is_empty() {
                    "none".into()
                } else {
                    ratios.join(", ")
                },
            ));
        }
        Err(e) => out.rows.push(("Mesh settings", e)),
    }
    // See docs/features/locators.md#inspector-info; a bad sidecar shows as Mesh settings.
    if let Ok(amod) = crate::amod::read(file) {
        let amod = amod.unwrap_or_default();
        let sidecar = amod.locators.clone();
        let inherited = project.input_dir().map_or(Ok(Vec::new()), |input| {
            crate::presets::inherited(&project.config.locators, &input, rel, &data)
        });
        out.rows.push((
            "Locators",
            match inherited {
                Err(e) => e,
                Ok(inherited) => {
                    let merged = crate::presets::merged(&inherited, &sidecar);
                    let count = merged.len();
                    let from = merged
                        .iter()
                        .filter(|l| inherited.iter().any(|i| i.locator.name == l.name))
                        .count();
                    match (count, from) {
                        (0, _) => "none".into(),
                        (n, 0) => n.to_string(),
                        (n, m) => format!("{n} ({m} inherited)"),
                    }
                }
            },
        ));
        // See docs/features/properties.md#inspector-info and the shapes', regions' and paths'.
        let count = |n: usize| if n > 0 { n.to_string() } else { "none".into() };
        out.rows.push(("Properties", count(amod.properties.len())));
        out.rows.push(("Shapes", count(amod.shapes.len())));
        // See docs/features/colliders.md#inspector-info.
        out.rows.push((
            "Collider",
            match crate::acollider::read(file) {
                Ok(None) => "none".into(),
                Ok(Some(s)) => {
                    format!("{} hulls at most, resolution {}", s.max_hulls, s.resolution)
                }
                Err(e) => e,
            },
        ));
        out.rows.push(("Regions", count(amod.regions.len())));
        out.rows.push(("Paths", count(amod.paths.len())));
        out.rows.push(("Paints", count(amod.paints.len())));
        out.rows.push(("Events", count(amod.events.len())));
    }
    let mesh = format!("{}.amesh.bin", strip_extension(rel));
    out.rows.push(("Asset path", mesh.clone()));
    output_row(project, &mesh, "", out);
    Ok(())
}

/// A compiled material with its textures, for the compiled mesh preview.
#[derive(Debug, Clone)]
pub struct MaterialPreview {
    pub material: material::Material,
    pub base_color: Option<Image>,
    pub orm: Option<Image>,
    pub normal: Option<Image>,
    pub emissive: Option<Image>,
}

/// The `.amat.bin` (and its textures) of each asset ID, through the output's manifest; see
/// docs/features/models.md#compiled-mesh-preview.
fn compiled_materials(project: &Project, ids: &[u64]) -> Vec<Option<MaterialPreview>> {
    let Some(output) = project.output_dir() else {
        return vec![None; ids.len()];
    };
    let entries = fs::read(output.join(manifest::FILE_NAME))
        .ok()
        .and_then(|bytes| manifest::decode(&bytes).ok())
        .unwrap_or_default();
    let file = |id: u64| {
        let entry = entries.iter().find(|e| e.id == id && id != 0)?;
        fs::read(output.join(&entry.path)).ok()
    };
    let texture = |id: u64| {
        let level = atex::read(&file(id)?).ok()?.level0?;
        Some(level)
    };
    ids.iter()
        .map(|&id| {
            let material = material::decode(&file(id)?).ok()?;
            let t = material.textures;
            Some(MaterialPreview {
                base_color: texture(t.base_color),
                orm: texture(t.orm),
                normal: texture(t.normal),
                emissive: texture(t.emissive),
                material,
            })
        })
        .collect()
}

/// The meshoptimizer settings a model builds with: `assetc.toml` `[meshes]` and its `.amod`.
pub fn mesh_options(
    project: &Project,
    file: &Path,
    rel: &str,
) -> Result<crate::amesh::MeshOptions, String> {
    let settings = crate::amesh::MeshSettings::new(&project.config.meshes)
        .map_err(|e| format!("assetc.toml [meshes]: {e}"))?;
    let amod = crate::amod::read(file)?;
    settings.options_with(rel, amod.as_ref()).map_err(|e| {
        let name = file.file_name().unwrap_or_default().to_string_lossy();
        format!("{name}.amod: {e}")
    })
}

fn color_lut(
    project: &Project,
    file: &Path,
    rel: &str,
    out: &mut Inspection,
) -> Result<(), String> {
    let text = fs::read_to_string(file).map_err(|e| e.to_string())?;
    let lut = Lut::parse(&text)?;
    let n = lut.size;
    let list = |v: [f32; 3]| v.map(|c| c.to_string()).join(", ");
    out.rows
        .push(("Title", lut.title.clone().unwrap_or_else(|| "—".into())));
    out.rows.push(("LUT size", format!("{n} × {n} × {n}")));
    out.rows.push((
        "Domain",
        format!("{} – {}", list(lut.domain_min), list(lut.domain_max)),
    ));
    // Compiled to a strip texture, see docs/features/lut.md#build.
    let asset_path = strip_extension(rel);
    asset_rows(asset_path, out);
    output_row(
        project,
        &manifest::Kind::Texture.output_path(asset_path),
        "",
        out,
    );
    out.lut = Some(lut);
    Ok(())
}

/// An atlas folder: packed as the build would, its frames kept for the canvas; see
/// docs/features/atlases.md#inspector.
fn atlas_folder(project: &Project, dir: &Path, out: &mut Inspection) {
    out.rows.push(("Kind", "Atlas".into()));
    let rel = project
        .input_dir()
        .and_then(|input| dir.strip_prefix(input).ok().map(Path::to_path_buf))
        .map(|p| p.to_string_lossy().replace('\\', "/"))
        .unwrap_or_default();
    let (_, packed) = match crate::atlas::build(dir) {
        Ok(built) => built,
        Err(message) => {
            out.rows.push(("Error", message.clone()));
            out.note = Some(message);
            return;
        }
    };
    let (width, height) = packed.image.dimensions();
    out.rows.push(("Frames", packed.frames.len().to_string()));
    out.rows.push(("Size", format!("{width} × {height} px")));
    out.rows.push(("Packing", packed.summary()));
    let asset_path = strip_extension(&rel).to_owned();
    asset_rows(&asset_path, out);
    if let Ok(settings) = crate::texture::Settings::new(&project.config.textures) {
        let color = match settings.color_space(&rel) {
            ColorSpace::Srgb => "sRGB",
            ColorSpace::Linear => "linear",
        };
        out.rows.push(("Color", color.into()));
        let levels = if settings.mipmaps(&rel) {
            texture::level_count(width, height)
        } else {
            1
        };
        out.rows.push(("Mip levels", levels.to_string()));
    }
    output_row(project, &format!("{asset_path}.atex.bin"), "", out);
    out.atlas_frames = packed
        .frames
        .iter()
        .map(|f| (f.name.clone(), [f.x, f.y, f.width, f.height]))
        .collect();
    out.channels = [true; 4];
    out.preview = Some(packed.image);
}

fn folder(location: Location, dir: &Path, out: &mut Inspection) {
    if !is_environment_map(dir) {
        out.rows.push(("Kind", "Folder".into()));
        let items = fs::read_dir(dir).map(|entries| {
            entries
                .flatten()
                .filter(|e| !e.file_name().to_string_lossy().starts_with('.'))
                .count()
        });
        match items {
            Ok(n) => out.rows.push(("Items", n.to_string())),
            Err(e) => out.rows.push(("Error", e.to_string())),
        }
        return;
    }
    out.rows.push(("Kind", "Environment map".into()));
    if let Err(message) = environment_map(location, dir, out) {
        out.rows.push(("Error", message.clone()));
        out.note = Some(message);
    }
}

/// Finds and decodes the six faces; see docs/features/canvas.md#environment-maps.
fn environment_map(location: Location, dir: &Path, out: &mut Inspection) -> Result<(), String> {
    let face_file = |stem: &str| {
        let entries = fs::read_dir(dir).ok()?;
        entries.flatten().map(|e| e.path()).find(|path| {
            path.is_file()
                && match location {
                    Location::Input => {
                        path.file_stem().is_some_and(|s| s == stem) && is_texture_source(path)
                    }
                    // `<stem>.atex.bin`, the extension in any case.
                    Location::Output => {
                        path.file_name().and_then(|n| n.to_str()).is_some_and(|n| {
                            let ext = manifest::Kind::Texture.extension();
                            n.len() == stem.len() + 1 + ext.len()
                                && n.get(..stem.len()) == Some(stem)
                                && n.get(stem.len()..)
                                    .is_some_and(|e| e.eq_ignore_ascii_case(&format!(".{ext}")))
                        })
                    }
                }
        })
    };
    let files = CUBE_FACES.map(face_file);
    let missing: Vec<_> = CUBE_FACES
        .iter()
        .zip(&files)
        .filter(|(_, f)| f.is_none())
        .map(|(stem, _)| *stem)
        .collect();
    let found = 6 - missing.len();
    out.rows.push((
        "Faces",
        if missing.is_empty() {
            "6 of 6".into()
        } else {
            format!("{found} of 6 (missing {})", missing.join(", "))
        },
    ));
    if !missing.is_empty() {
        return Err(format!("Missing faces: {}", missing.join(", ")));
    }

    let mut faces = Vec::with_capacity(6);
    for (stem, file) in CUBE_FACES.iter().zip(files.into_iter().flatten()) {
        let face = match location {
            Location::Input => decode(&file).map(|(image, _)| image),
            Location::Output => fs::read(&file)
                .map_err(|e| e.to_string())
                .and_then(|bytes| atex::read(&bytes))
                .and_then(|info| {
                    info.level0
                        .ok_or_else(|| "no preview for this format".into())
                }),
        }
        .map_err(|e| format!("Face {stem}: {e}"))?;
        faces.push(face);
    }
    let (w, h) = (faces[0].width, faces[0].height);
    out.rows.push(("Face size", format!("{w} × {h} px")));
    if faces.iter().any(|f| (f.width, f.height) != (w, h)) {
        return Err("Faces differ in size".into());
    }
    if w != h || !w.is_power_of_two() {
        return Err(format!(
            "Faces must be square with a power-of-two size, not {w} × {h}"
        ));
    }
    out.cubemap = Some(faces);
    Ok(())
}

/// `Output` row: the output-relative path, `note`, and `(not built)` when missing.
fn output_row(project: &Project, output_rel: &str, note: &str, out: &mut Inspection) {
    path_row(project, "Output", output_rel, note, out);
}

/// A row named `name` holding an output path, as `output_row` writes it.
fn path_row(
    project: &Project,
    name: &'static str,
    output_rel: &str,
    note: &str,
    out: &mut Inspection,
) {
    let built = project
        .output_dir()
        .is_some_and(|dir| dir.join(output_rel).is_file());
    let missing = if built { "" } else { " (not built)" };
    out.rows
        .push((name, format!("{output_rel}{note}{missing}")));
}

fn material_source(
    project: &Project,
    file: &Path,
    rel: &str,
    out: &mut Inspection,
) -> Result<(), String> {
    let (dir, name) = split_dir(rel);
    let name = name.strip_suffix(material::SOURCE_SUFFIX).unwrap_or(name);
    let asset_path = join(dir, &format!("{name}.amat.bin"));
    asset_rows(&asset_path, out);
    output_row(
        project,
        &manifest::Kind::Material.output_path(&asset_path),
        "",
        out,
    );
    let text = fs::read_to_string(file).map_err(|e| e.to_string())?;
    material::Source::parse(&text)?;
    Ok(())
}

/// See docs/features/custom-materials.md#shader-files.
fn shader_rows(project: &Project, rel: &str, out: &mut Inspection) -> Result<(), String> {
    let asset_path = format!(
        "{}.{}",
        crate::build::strip_extension(rel),
        manifest::Kind::Shader.extension()
    );
    let input = project.input_dir().ok_or("no input directory")?;
    let loaded = crate::shader::load(&input, rel);
    if let Ok(l) = &loaded {
        let params = match &l.shader.params {
            Some(p) => format!("{} ({})", p.ty, p.schema),
            None => "none".into(),
        };
        out.rows.push(("Params", params));
        out.rows.push((
            "GPU block",
            match l.block.size {
                0 => "none".into(),
                n => format!("{n} bytes"),
            },
        ));
        out.rows
            .push(("Textures", l.shader.textures.len().to_string()));
        let stages: Vec<&str> = [
            (l.vertex.is_some(), "vertex"),
            (l.fragment.is_some(), "fragment"),
        ]
        .into_iter()
        .filter_map(|(on, s)| on.then_some(s))
        .collect();
        out.rows.push((
            "Stages",
            if stages.is_empty() {
                "none".into()
            } else {
                stages.join(", ")
            },
        ));
    }
    asset_rows(&asset_path, out);
    output_row(project, &asset_path, "", out);
    loaded.map(drop)
}

/// See docs/features/custom-materials.md#custom-materials.
fn custom_material_rows(
    project: &Project,
    file: &Path,
    rel: &str,
    out: &mut Inspection,
) -> Result<(), String> {
    let (dir, name) = split_dir(rel);
    let name = name.strip_suffix(crate::acmat::SUFFIX).unwrap_or(name);
    let source = fs::read_to_string(file)
        .map_err(|e| e.to_string())
        .and_then(|t| crate::acmat::Source::parse(&t));
    if let Ok(source) = &source {
        let shader = match source.shader.as_str() {
            "" => "none chosen".to_owned(),
            s => s.to_owned(),
        };
        out.rows.push(("Shader", shader));
    }
    let asset_path = join(
        dir,
        &format!("{name}.{}", manifest::Kind::CustomMaterial.extension()),
    );
    asset_rows(&asset_path, out);
    output_row(project, &asset_path, "", out);
    source.map(drop)
}

/// A SPIR-V file's header, entry points and resources; see
/// docs/features/custom-materials.md#shader-files.
fn spirv_rows(bytes: &[u8], out: &mut Inspection) -> Result<(), String> {
    let word = |i: usize| {
        bytes
            .get(i * 4..i * 4 + 4)
            .map(|b| u32::from_le_bytes(b.try_into().unwrap()))
    };
    if word(0) != Some(0x0723_0203) {
        return Err("not SPIR-V".into());
    }
    let version = word(1).unwrap_or(0);
    out.rows.push((
        "SPIR-V version",
        format!("{}.{}", version >> 16 & 0xff, version >> 8 & 0xff),
    ));
    let generator = word(2).unwrap_or(0);
    out.rows.push((
        "Generator",
        format!("{} (version {})", generator >> 16, generator & 0xffff),
    ));
    let options = naga::front::spv::Options {
        adjust_coordinate_space: false,
        ..Default::default()
    };
    let module = naga::front::spv::parse_u8_slice(bytes, &options).map_err(|e| e.to_string())?;
    for e in &module.entry_points {
        out.rows.push((
            "Entry point",
            format!("{} ({:?})", e.name, e.stage).to_lowercase(),
        ));
    }
    for (_, var) in module.global_variables.iter() {
        let Some(at) = &var.binding else {
            continue;
        };
        let name = var
            .name
            .clone()
            .or_else(|| module.types[var.ty].name.clone())
            .unwrap_or_else(|| "(no name)".into());
        let kind = match &module.types[var.ty].inner {
            naga::TypeInner::Image { dim, .. } => format!("texture {dim:?}"),
            naga::TypeInner::Sampler { .. } => "sampler".into(),
            naga::TypeInner::Struct { span, .. } => format!("block, {span} bytes"),
            _ => "resource".into(),
        };
        out.rows.push((
            "Binding",
            format!("set {} binding {}: {name} ({kind})", at.group, at.binding),
        ));
    }
    Ok(())
}

fn compiled_material(
    project: &Project,
    file: &Path,
    rel: &str,
    out: &mut Inspection,
) -> Result<(), String> {
    let bytes = fs::read(file).map_err(|e| e.to_string())?;
    let m = material::decode(&bytes)?;
    let entries = project
        .output_dir()
        .and_then(|output| fs::read(output.join(manifest::FILE_NAME)).ok())
        .and_then(|bytes| manifest::decode(&bytes).ok());
    out.data = Some(material_table(&bytes, entries.as_deref()));
    asset_rows(manifest::Kind::Material.asset_path(rel), out);
    let list = |values: &[f32]| {
        values
            .iter()
            .map(|v| format!("{v:.2}"))
            .collect::<Vec<_>>()
            .join(", ")
    };
    let height_mode = match m.height_mode {
        HeightMode::Parallax => "parallax",
        HeightMode::Displacement => "displacement",
    };
    let alpha = match m.alpha_mode {
        AlphaMode::Opaque => "opaque".to_owned(),
        AlphaMode::Mask => format!("mask, cutoff {:.2}", m.alpha_cutoff),
        AlphaMode::Blend => "blend".to_owned(),
    };
    let rows = [
        ("Base color", list(&m.base_color)),
        ("Metallic", format!("{:.2}", m.metallic)),
        ("Roughness", format!("{:.2}", m.roughness)),
        ("Occlusion", format!("{:.2}", m.occlusion_strength)),
        ("Normal scale", format!("{:.2}", m.normal_scale)),
        (
            "Emissive",
            format!("{} × {:.2}", list(&m.emissive), m.emissive_strength),
        ),
        ("Height mode", height_mode.into()),
        ("Height scale", format!("{:.2}", m.height_scale)),
        ("Height midlevel", format!("{:.2}", m.height_midlevel)),
        ("Alpha", alpha),
        (
            "Double-sided",
            if m.double_sided { "yes" } else { "no" }.into(),
        ),
    ];
    out.rows.extend(rows);
    let t = m.textures;
    for (label, id) in [
        ("Base color map", t.base_color),
        ("Normal map", t.normal),
        ("ORM map", t.orm),
        ("Emissive map", t.emissive),
        ("Height map", t.height),
    ] {
        let value = if id == 0 {
            "—".to_owned()
        } else {
            format!("{id:#018x}")
        };
        out.rows.push((label, value));
    }
    Ok(())
}

fn manifest(file: &Path, out: &mut Inspection) -> Result<(), String> {
    let bytes = fs::read(file).map_err(|e| e.to_string())?;
    let entries = manifest::decode(&bytes).map_err(|e| e.to_string())?;
    out.rows.push(("Version", manifest::VERSION.to_string()));
    out.rows.push(("Entries", entries.len().to_string()));
    let output = file.parent().unwrap_or(file);
    out.data = Some(DataTable {
        header: format!(
            "{}   v{}   {} entries   {}",
            String::from_utf8_lossy(&manifest::MAGIC),
            manifest::VERSION,
            entries.len(),
            format_size(bytes.len() as u64)
        ),
        columns: vec!["#", "Asset ID", "Kind", "Asset path", "File"],
        rows: entries
            .iter()
            .enumerate()
            .map(|(i, e)| {
                let asset_path = e.kind.asset_path(&e.path).to_owned();
                let missing = !output.join(&e.path).is_file();
                DataRow {
                    filter: format!("{asset_path}\n{}", e.path).to_lowercase(),
                    cells: vec![
                        i.to_string(),
                        format!("{:#018x}", e.id),
                        e.kind.name().into(),
                        asset_path,
                        if missing {
                            format!("{} (missing)", e.path)
                        } else {
                            e.path.clone()
                        },
                    ],
                    weak: missing,
                    swatch: None,
                }
            })
            .collect(),
        filterable: true,
    });
    Ok(())
}

/// A pack's layout, contents by kind and entries; see docs/features/pack.md#inspector.
fn pack_rows(project: &Project, file: &Path, out: &mut Inspection) -> Result<(), String> {
    use crate::pack;
    let contents = pack::read(file)?;
    let n = contents.entries.len();
    out.rows
        .push(("Format", format!("APAK v{}", pack::VERSION)));
    out.rows.push(("Entries", n.to_string()));
    out.rows
        .push(("Alignment", format_size(contents.alignment as u64)));
    out.rows.push((
        "Layout",
        format!(
            "{} header + {} contents + {} data",
            format_size(pack::HEADER_SIZE),
            format_size(contents.toc_bytes),
            format_size(contents.data())
        ),
    ));
    out.rows.push(("Padding", format_size(contents.padding())));
    for (kind, count, bytes) in contents.by_kind() {
        out.rows.push((
            pack::kind_title(kind).1,
            format!("{count} · {}", format_size(bytes)),
        ));
    }
    let output = project.output_dir();
    out.pack = Some(contents.clone());
    out.data = Some(DataTable {
        header: format!(
            "APAK v{}   {n} entries   {}",
            pack::VERSION,
            format_size(contents.bytes)
        ),
        columns: vec!["#", "Kind", "Path", "Size", "Offset", "Asset ID"],
        rows: contents
            .entries
            .iter()
            .enumerate()
            .map(|(i, e)| {
                // The loose file the entry was packed from, compared by size.
                let loose = output
                    .as_ref()
                    .map(|dir| fs::metadata(dir.join(&e.path)).map(|m| m.len()));
                let note = match loose {
                    Some(Err(_)) => " (missing)",
                    Some(Ok(len)) if len != e.size => " (changed)",
                    _ => "",
                };
                DataRow {
                    filter: e.path.to_lowercase(),
                    cells: vec![
                        i.to_string(),
                        pack::kind_title(e.kind).0.into(),
                        format!("{}{note}", e.path),
                        format_size(e.size),
                        e.offset.to_string(),
                        format!("{:#018x}", e.id),
                    ],
                    weak: !note.is_empty(),
                    swatch: None,
                }
            })
            .collect(),
        filterable: true,
    });
    Ok(())
}

/// The `.amat.bin` record field by field; see docs/features/inspector.md#material-view.
fn material_table(bytes: &[u8], entries: Option<&[manifest::Entry]>) -> DataTable {
    let f = |at: usize| {
        bytes
            .get(at..at + 4)
            .map_or(0.0, |b| f32::from_le_bytes(b.try_into().unwrap()))
    };
    let u = |at: usize| {
        bytes
            .get(at..at + 4)
            .map_or(0, |b| u32::from_le_bytes(b.try_into().unwrap()))
    };
    let floats = |at: usize, n: usize| {
        (0..n)
            .map(|k| format!("{:.3}", f(at + k * 4)))
            .collect::<Vec<_>>()
            .join(", ")
    };
    let swatch = |at: usize| {
        [0, 1, 2].map(|k| {
            (crate::texture::linear_to_srgb(f(at + k * 4).clamp(0.0, 1.0)) * 255.0).round() as u8
        })
    };
    let flags = u(68);
    let flag_text = format!(
        "{flags:#04x} ({}, {}, {})",
        ["opaque", "mask", "blend", "reserved"][(flags & 3) as usize],
        if flags & 4 != 0 {
            "double-sided"
        } else {
            "single-sided"
        },
        if flags & 8 != 0 {
            "displacement"
        } else {
            "parallax"
        },
    );
    let texture = |at: usize| {
        let id = bytes
            .get(at..at + 8)
            .map_or(0, |b| u64::from_le_bytes(b.try_into().unwrap()));
        if id == 0 {
            return "—".to_owned();
        }
        let file = entries
            .and_then(|entries| entries.iter().find(|e| e.id == id))
            .map_or("(not in manifest)", |e| e.path.as_str());
        format!("{id:#018x}  {file}")
    };
    let row = |at: usize, name: &str, value: String, color: bool| DataRow {
        cells: vec![at.to_string(), name.into(), value],
        swatch: color.then(|| (2, swatch(at))),
        ..Default::default()
    };
    let mut rows = vec![
        row(
            0,
            "magic",
            String::from_utf8_lossy(&bytes[..4.min(bytes.len())]).into(),
            false,
        ),
        row(4, "version", u(4).to_string(), false),
        row(8, "base_color", floats(8, 4), true),
        row(24, "emissive", floats(24, 3), true),
    ];
    for (at, name) in [
        (36, "emissive_strength"),
        (40, "metallic"),
        (44, "roughness"),
        (48, "occlusion_strength"),
        (52, "normal_scale"),
        (56, "height_scale"),
        (60, "height_midlevel"),
        (64, "alpha_cutoff"),
    ] {
        rows.push(row(at, name, format!("{:.3}", f(at)), false));
    }
    rows.push(row(68, "flags", flag_text, false));
    for (at, name) in [
        (72, "base_color_texture"),
        (80, "normal_texture"),
        (88, "orm_texture"),
        (96, "emissive_texture"),
        (104, "height_texture"),
    ] {
        rows.push(row(at, name, texture(at), false));
    }
    // Attached structs after the record: each as its type and its fields' values; see
    // docs/spec/amat.bin.md#struct-data.
    let trailer = crate::material::struct_data(bytes);
    let astruct = crate::material::ASTRUCT;
    if let Some(trailer) = trailer
        && let Ok(reader) = crate::chunks::Reader::parse(trailer, astruct)
    {
        let start = reader
            .entries()
            .iter()
            .find(|e| e.name == "STRUCTS")
            .map_or(0, |e| e.offset as usize);
        let records = reader.chunk("STRUCTS").unwrap_or_default();
        let values = reader.chunk("SVALUES").unwrap_or_default();
        for i in 0..records.len() / 40 {
            let ty = crate::compiled::cell_in(trailer, astruct, "STRUCTS", i, 1);
            let slot = crate::chunks::u32_at(records, i, 40, 32).unwrap_or(0) as usize;
            let count = crate::chunks::u32_at(values, slot, 24, 12).unwrap_or(0) as usize;
            let first = crate::chunks::u32_at(values, slot, 24, 16).unwrap_or(0) as usize;
            let fields: Vec<String> = (first..first + count)
                .map(|k| crate::compiled::cell_in(trailer, astruct, "SVALUES", k, 4))
                .collect();
            let at = crate::material::SIZE + start + i * 40;
            rows.push(row(at, &format!("struct {ty}"), fields.join(", "), false));
        }
    }
    DataTable {
        header: format!(
            "{}   v{}   {}",
            String::from_utf8_lossy(&bytes[..4.min(bytes.len())]),
            u(4),
            format_size(bytes.len() as u64)
        ),
        columns: vec!["Offset", "Field", "Value"],
        rows,
        filterable: false,
    }
}

fn asset_rows(asset_path: &str, out: &mut Inspection) {
    out.rows.push(("Asset path", asset_path.into()));
    out.rows.push((
        "Asset ID",
        format!("{:#018x}", fnv1a64(asset_path.as_bytes())),
    ));
}

/// Downscales `image` (aspect kept) so neither side exceeds `max_side`, e.g. the GPU limit.
pub fn fit_within(image: Image, max_side: u32) -> Image {
    let (w, h) = (image.width, image.height);
    if w.max(h) <= max_side {
        return image;
    }
    let scale = max_side as f64 / w.max(h) as f64;
    let (nw, nh) = (
        ((w as f64 * scale).round() as u32).clamp(1, max_side),
        ((h as f64 * scale).round() as u32).clamp(1, max_side),
    );
    crate::imagefile::resize(&image, nw, nh, crate::imagefile::Resample::Bilinear)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{build, config};

    fn project(dir: &Path, textures: config::Textures) -> Project {
        Project {
            root: Some(dir.to_path_buf()),
            config: config::Config {
                textures,
                ..Default::default()
            },
        }
    }

    fn png(path: &Path, w: u32, h: u32) {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        crate::testing::png(path, &crate::imagefile::Image::filled(w, h, [1, 2, 3, 255]));
    }

    #[test]
    fn hdr_maps_list_their_lighting_maps() {
        let dir = tempfile::tempdir().unwrap();
        let mut project = project(dir.path(), config::Textures::default());
        let input = project.input_dir().unwrap();
        let file = input.join("env/sky.exr");
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        crate::testing::exr(&file, 64, 32, [1.0; 3]);

        let i = inspect(&project, Location::Input, &file);
        assert_eq!(row(&i, "Face size"), "16 px");
        assert_eq!(row(&i, "Output"), "env/sky.atex.bin (not built)");
        assert_eq!(
            row(&i, "Specular map"),
            "env/sky.specular.atex.bin (16 px, 3 levels) (not built)"
        );
        assert_eq!(
            row(&i, "Irradiance map"),
            "env/sky.irradiance.atex.bin (32 px) (not built)"
        );

        let output = project.output_dir().unwrap();
        build::run(&input, &output, &project.config).unwrap();
        let i = inspect(&project, Location::Input, &file);
        assert_eq!(
            row(&i, "Specular map"),
            "env/sky.specular.atex.bin (16 px, 3 levels)"
        );
        assert_eq!(
            row(&i, "Irradiance map"),
            "env/sky.irradiance.atex.bin (32 px)"
        );

        project.config.environments.lighting = false;
        let i = inspect(&project, Location::Input, &file);
        assert!(i.rows.iter().all(|(label, _)| !label.ends_with(" map")));
    }

    #[test]
    fn source_textures_show_their_mip_chain() {
        let dir = tempfile::tempdir().unwrap();
        let project = project(dir.path(), config::Textures::default());
        let input = project.input_dir().unwrap();
        let file = input.join("rock.png");
        png(&file, 8, 8);
        png(&input.join("rock.mip1.png"), 4, 4);
        png(&input.join("rock.mip2.png"), 3, 3);

        // Generated: every level, nothing from files.
        let i = inspect(&project, Location::Input, &file);
        assert_eq!(row(&i, "Mip levels"), "4");
        assert!(i.rows.iter().all(|(label, _)| *label != "Custom mipmaps"));
        let chain = i.mip_chain.as_ref().unwrap();
        assert_eq!((chain.levels.len(), chain.full, i.mips.len()), (4, 4, 3));
        assert!(chain.levels.iter().all(|l| l.file.is_none()));

        fs::write(input.join("rock.png.amipmap"), "levels = 3\n").unwrap();
        let i = inspect(&project, Location::Input, &file);
        assert_eq!(row(&i, "Mip levels"), "3");
        // The level that does not fit is shown generated, with its problem.
        assert_eq!(
            row(&i, "Custom mipmaps"),
            "level 2 (rock.mip2.png) is 3 × 3, not 2 × 2"
        );
        let chain = i.mip_chain.as_ref().unwrap();
        let levels: Vec<_> = chain
            .levels
            .iter()
            .map(|l| (l.width, l.file.clone(), l.problem.is_some()))
            .collect();
        assert_eq!(
            levels,
            [
                (8, None, false),
                (4, Some(("rock.mip1.png".into(), true)), false),
                (2, Some(("rock.mip2.png".into(), true)), true),
            ]
        );
        assert_eq!(i.mips.len(), 2);
        assert_eq!(i.preview.as_ref().map(|p| p.width), Some(8));

        png(&input.join("rock.mip2.png"), 2, 2);
        let i = inspect(&project, Location::Input, &file);
        assert_eq!(row(&i, "Custom mipmaps"), "2 of 3 levels from files");

        // A file that does not parse: the chain as built without it, and why.
        fs::write(input.join("rock.png.amipmap"), "levels = 0\n").unwrap();
        let i = inspect(&project, Location::Input, &file);
        assert_eq!(row(&i, "Custom mipmaps"), "levels must be 1 or more");
        let chain = i.mip_chain.as_ref().unwrap();
        assert_eq!(chain.problem.as_deref(), Some("levels must be 1 or more"));
        assert_eq!(chain.levels.len(), 4);
    }

    fn row<'a>(inspection: &'a Inspection, label: &str) -> &'a str {
        inspection
            .rows
            .iter()
            .find(|(l, _)| *l == label)
            .map(|(_, v)| v.as_str())
            .unwrap_or_else(|| panic!("no {label} row in {:?}", inspection.rows))
    }

    #[test]
    fn source_textures_not_in_whole_blocks_warn() {
        let dir = tempfile::tempdir().unwrap();
        let project = project(dir.path(), config::Textures::default());
        let file = dir.path().join("assets/odd.png");
        png(&file, 869, 4);
        let i = inspect(&project, Location::Input, &file);
        assert!(row(&i, "Warning").starts_with("869 × 4 px is not a multiple of 4"));
    }

    #[test]
    fn source_texture_before_and_after_build() {
        let dir = tempfile::tempdir().unwrap();
        let textures = config::Textures {
            linear: vec!["**/*_n.png".into()],
            no_mipmaps: vec![],
            ..Default::default()
        };
        let project = project(dir.path(), textures);
        let file = dir.path().join("assets/textures/rock_n.png");
        png(&file, 8, 4);

        let i = inspect(&project, Location::Input, &file);
        assert_eq!(i.name, "rock_n.png");
        assert_eq!(i.path, "assets/textures/rock_n.png");
        assert_eq!(row(&i, "Kind"), "Source texture");
        assert_eq!(row(&i, "Dimensions"), "8 × 4 px");
        assert!(i.rows.iter().all(|(label, _)| *label != "Warning"));
        assert_eq!(row(&i, "Asset path"), "textures/rock_n");
        assert_eq!(
            row(&i, "Asset ID"),
            format!("{:#018x}", fnv1a64(b"textures/rock_n"))
        );
        assert_eq!(row(&i, "Color"), "linear");
        assert_eq!(row(&i, "Mip levels"), "4");
        assert_eq!(row(&i, "Output"), "textures/rock_n.atex.bin (not built)");
        assert_eq!(
            i.preview.as_ref().map(|p| (p.width, p.height)),
            Some((8, 4))
        );
        assert_eq!(i.channels, [true; 4]);

        let input = project.input_dir().unwrap();
        let output = project.output_dir().unwrap();
        build::run(&input, &output, &project.config).unwrap();
        let i = inspect(&project, Location::Input, &file);
        assert_eq!(row(&i, "Output"), "textures/rock_n.atex.bin");

        let compiled = inspect(
            &project,
            Location::Output,
            &output.join("textures/rock_n.atex.bin"),
        );
        assert_eq!(row(&compiled, "Kind"), "Compiled texture");
        assert_eq!(row(&compiled, "Format"), "BC7_UNORM_BLOCK");
        assert_eq!(row(&compiled, "Mip levels"), "4");
        assert_eq!(row(&compiled, "Asset ID"), row(&i, "Asset ID"));
        let sizes: Vec<_> = compiled.mips.iter().map(|m| (m.width, m.height)).collect();
        assert_eq!(sizes.len(), 3);
        // Decoded from BC7, the build's default format: close to the source.
        let texel = &compiled.preview.unwrap().pixels[..4];
        assert!(
            texel
                .iter()
                .zip([1u8, 2, 3, 255])
                .all(|(a, b)| a.abs_diff(b) <= 3),
            "{texel:?}"
        );

        let m = inspect(
            &project,
            Location::Output,
            &output.join(manifest::FILE_NAME),
        );
        assert_eq!(row(&m, "Kind"), "Manifest");
        assert_eq!(row(&m, "Entries"), "1");
        let data = m.data.unwrap();
        assert!(
            data.header.starts_with("AMAN   v1   1 entries"),
            "{}",
            data.header
        );
        assert_eq!(data.rows.len(), 1);
        assert_eq!(data.rows[0].cells[2], "Texture");
        assert!(!data.rows[0].weak);
    }

    #[test]
    fn channels_follow_the_source_color_type() {
        let dir = tempfile::tempdir().unwrap();
        let project = project(dir.path(), Default::default());
        fs::create_dir_all(dir.path().join("assets")).unwrap();
        let file = |name: &str| dir.path().join("assets").join(name);
        fs::write(file("rgb.jpg"), crate::testing::JPEG).unwrap();
        crate::testing::gray_png(&file("gray.png"), 2, 2, 0, false);
        crate::testing::gray_png(&file("gray_alpha.png"), 2, 2, 0, true);
        let channels = |name| inspect(&project, Location::Input, &file(name)).channels;
        assert_eq!(channels("rgb.jpg"), [true, true, true, false]);
        assert_eq!(channels("gray.png"), [false; 4]);
        assert_eq!(channels("gray_alpha.png"), [false, false, false, true]);
    }

    #[test]
    fn noise_sources() {
        let dir = tempfile::tempdir().unwrap();
        let project = project(dir.path(), Default::default());
        let file = dir.path().join("assets/clouds.anoise");
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(
            &file,
            "type = \"noise/value\"\nsize = 16\n\n[noise.value]\nseed = 3\n\n[[modifiers]]\ntype = \"blur\"\nenabled = false\n",
        )
        .unwrap();
        let i = inspect(&project, Location::Input, &file);
        assert_eq!(row(&i, "Kind"), "Noise");
        assert_eq!(row(&i, "Type"), "Value");
        assert_eq!(row(&i, "Seed"), "3");
        assert_eq!(row(&i, "Frequency X"), "8");
        assert_eq!(row(&i, "Interpolation"), "quintic");
        assert_eq!(row(&i, "Modifiers"), "Blur (off)");
        assert_eq!(row(&i, "Dimensions"), "16 × 16 px");
        assert_eq!(row(&i, "Asset path"), "clouds");
        assert_eq!(row(&i, "Color"), "linear");
        assert_eq!(i.channels, [false, false, false, false]);
        assert!(i.preview.is_some());

        fs::write(&file, "type = \"noise/fbm\"\n[noise.fbm]\noctaves = 99\n").unwrap();
        let i = inspect(&project, Location::Input, &file);
        assert!(row(&i, "Error").contains("octaves"));
        assert!(i.preview.is_none());
    }

    #[test]
    fn gradient_sources() {
        let dir = tempfile::tempdir().unwrap();
        let project = project(dir.path(), Default::default());
        let file = dir.path().join("assets/sky.agradient");
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(&file, Gradients::new().to_toml()).unwrap();
        let i = inspect(&project, Location::Input, &file);
        assert_eq!(row(&i, "Kind"), "Gradient");
        assert_eq!(row(&i, "Gradients"), "1");
        assert_eq!(row(&i, "Cell"), "16 × 64 px");
        assert_eq!(row(&i, "Grid"), "16 × 4");
        assert_eq!(row(&i, "Layout"), "rows");
        assert_eq!(row(&i, "Dimensions"), "256 × 256 px");
        assert_eq!(row(&i, "Asset path"), "sky");
        assert_eq!(row(&i, "Color"), "sRGB");
        // Never mipmapped: levels would blend cells.
        assert_eq!(row(&i, "Mip levels"), "1");
        assert_eq!(i.channels, [true, true, true, false]);

        fs::write(&file, "cell_width = 999\n").unwrap();
        let i = inspect(&project, Location::Input, &file);
        assert!(row(&i, "Error").contains("cell_width"));
        assert!(i.preview.is_none());
    }

    #[test]
    fn palette_sources() {
        let dir = tempfile::tempdir().unwrap();
        let project = project(dir.path(), Default::default());
        let file = dir.path().join("assets/ui/theme.apalette");
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(&file, Palette::new().to_toml()).unwrap();
        let i = inspect(&project, Location::Input, &file);
        assert_eq!(row(&i, "Kind"), "Palette");
        assert_eq!(row(&i, "Colors"), "2");
        assert_eq!(row(&i, "Cell"), "16 × 16 px");
        assert_eq!(row(&i, "Grid"), "8 × 8");
        assert_eq!(row(&i, "Layout"), "rows");
        assert_eq!(row(&i, "Dimensions"), "128 × 128 px");
        assert_eq!(row(&i, "Asset path"), "ui/theme");
        assert_eq!(row(&i, "Color"), "sRGB");
        // Never mipmapped: levels would blend cells.
        assert_eq!(row(&i, "Mip levels"), "1");
        assert_eq!(i.channels, [true, true, true, false]);

        fs::write(
            &file,
            "[[colors]]
name = \"x\"\n",
        )
        .unwrap();
        let i = inspect(&project, Location::Input, &file);
        assert_eq!(row(&i, "Error"), "color 1: missing color");
        assert!(i.preview.is_none());
    }

    #[test]
    fn color_luts() {
        let dir = tempfile::tempdir().unwrap();
        let project = project(dir.path(), Default::default());
        let file = dir.path().join("assets/grade.lut.CUBE");
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        let mut text = String::from("TITLE \"Warm\"\nLUT_3D_SIZE 2\n");
        for i in 0..8 {
            text += &format!("{} {} {}\n", i & 1, (i >> 1) & 1, (i >> 2) & 1);
        }
        fs::write(&file, text).unwrap();
        let i = inspect(&project, Location::Input, &file);
        assert_eq!(row(&i, "Kind"), "Color LUT");
        assert_eq!(row(&i, "Title"), "Warm");
        assert_eq!(row(&i, "LUT size"), "2 × 2 × 2");
        assert_eq!(row(&i, "Domain"), "0, 0, 0 – 1, 1, 1");
        assert_eq!(row(&i, "Asset path"), "grade.lut");
        assert_eq!(row(&i, "Output"), "grade.lut.atex.bin (not built)");
        assert!(i.lut.is_some());

        fs::write(&file, "LUT_3D_SIZE 2\n").unwrap();
        let i = inspect(&project, Location::Input, &file);
        assert!(row(&i, "Error").contains("expected 8 entries"));
        assert_eq!(i.note.as_deref(), Some(row(&i, "Error")));
    }

    #[test]
    fn folders_and_environment_maps() {
        let dir = tempfile::tempdir().unwrap();
        let project = project(dir.path(), Default::default());
        let env = dir.path().join("assets/sky.ENV");
        for face in CUBE_FACES {
            png(&env.join(format!("{face}.png")), 4, 4);
        }
        fs::write(env.join(".hidden"), "").unwrap();

        let plain = inspect(&project, Location::Input, &dir.path().join("assets"));
        assert_eq!(
            plain.rows,
            [("Kind", "Folder".into()), ("Items", "1".into())]
        );
        assert!(plain.cubemap.is_none());

        let i = inspect(&project, Location::Input, &env);
        assert_eq!(row(&i, "Kind"), "Environment map");
        assert_eq!(row(&i, "Faces"), "6 of 6");
        assert_eq!(row(&i, "Face size"), "4 × 4 px");
        assert_eq!(i.cubemap.as_ref().map(Vec::len), Some(6));

        fs::remove_file(env.join("nz.png")).unwrap();
        fs::remove_file(env.join("pz.png")).unwrap();
        let i = inspect(&project, Location::Input, &env);
        assert_eq!(row(&i, "Faces"), "4 of 6 (missing pz, nz)");
        assert_eq!(i.note.as_deref(), Some("Missing faces: pz, nz"));
        assert!(i.cubemap.is_none());

        png(&env.join("pz.png"), 4, 4);
        png(&env.join("nz.png"), 3, 3);
        let i = inspect(&project, Location::Input, &env);
        assert_eq!(row(&i, "Error"), "Faces differ in size");

        // Output side: compiled faces.
        let output = dir.path().join("build");
        png(&env.join("nz.png"), 4, 4);
        build::run(&project.input_dir().unwrap(), &output, &Default::default()).unwrap();
        let i = inspect(&project, Location::Output, &output.join("sky.ENV"));
        assert_eq!(row(&i, "Faces"), "6 of 6");
        assert!(i.cubemap.is_some());
    }

    #[test]
    fn previews_are_full_resolution() {
        let dir = tempfile::tempdir().unwrap();
        let project = project(dir.path(), Default::default());
        let file = dir.path().join("assets/big.png");
        png(&file, 1024, 256);
        let i = inspect(&project, Location::Input, &file);
        let preview = i.preview.unwrap();
        assert_eq!((preview.width, preview.height), (1024, 256));

        let fitted = fit_within(preview, 512);
        assert_eq!((fitted.width, fitted.height), (512, 128));
        assert_eq!(fitted.pixels.len(), 512 * 128 * 4);
        let small = Image {
            width: 3,
            height: 1,
            pixels: vec![0; 12],
        };
        assert_eq!(fit_within(small.clone(), 512), small);
    }

    #[test]
    fn material_sources_and_outputs() {
        let dir = tempfile::tempdir().unwrap();
        let project = project(dir.path(), Default::default());
        png(&dir.path().join("assets/brick/brick.png"), 4, 4);
        png(&dir.path().join("assets/brick/brick.r.png"), 4, 4);
        fs::write(
            dir.path().join("assets/brick/brick.amat"),
            "roughness = 0.5\nalpha_mode = \"mask\"\n",
        )
        .unwrap();
        let file = |p: &str| dir.path().join(p);

        let r = inspect(&project, Location::Input, &file("assets/brick/brick.r.png"));
        assert_eq!(row(&r, "Material"), "brick/brick.amat.bin (roughness)");
        assert_eq!(row(&r, "Color"), "linear");
        assert_eq!(
            row(&r, "Output"),
            "brick/brick.orm.atex.bin (channel G) (not built)"
        );
        let base = inspect(&project, Location::Input, &file("assets/brick/brick.png"));
        assert_eq!(row(&base, "Material"), "brick/brick.amat.bin (base_color)");
        assert_eq!(row(&base, "Color"), "sRGB");
        let toml = inspect(&project, Location::Input, &file("assets/brick/brick.amat"));
        assert_eq!(row(&toml, "Kind"), "Material source");
        assert_eq!(row(&toml, "Asset path"), "brick/brick.amat.bin");
        assert_eq!(row(&toml, "Output"), "brick/brick.amat.bin (not built)");

        let input = project.input_dir().unwrap();
        let output = project.output_dir().unwrap();
        build::run(&input, &output, &project.config).unwrap();
        let r = inspect(&project, Location::Input, &file("assets/brick/brick.r.png"));
        assert_eq!(row(&r, "Output"), "brick/brick.orm.atex.bin (channel G)");

        let mat = inspect(
            &project,
            Location::Output,
            &file("build/brick/brick.amat.bin"),
        );
        assert_eq!(row(&mat, "Kind"), "Compiled material");
        assert_eq!(row(&mat, "Asset path"), "brick/brick.amat.bin");
        assert_eq!(row(&mat, "Roughness"), "0.50");
        assert_eq!(row(&mat, "Alpha"), "mask, cutoff 0.50");
        assert_eq!(
            row(&mat, "ORM map"),
            format!("{:#018x}", fnv1a64(b"brick/brick.orm"))
        );
        assert_eq!(row(&mat, "Normal map"), "—");
        let data = mat.data.unwrap();
        let field = |name: &str| {
            data.rows
                .iter()
                .find(|r| r.cells[1] == name)
                .unwrap()
                .clone()
        };
        assert_eq!(field("roughness").cells[2], "0.500");
        assert_eq!(
            field("flags").cells[2],
            "0x01 (mask, single-sided, parallax)"
        );
        assert_eq!(
            field("orm_texture").cells[2],
            format!(
                "{:#018x}  brick/brick.orm.atex.bin",
                fnv1a64(b"brick/brick.orm")
            )
        );
        assert_eq!(field("normal_texture").cells[2], "—");
        assert!(field("base_color").swatch.is_some());

        fs::write(file("assets/brick/brick.amat"), "roughness = 3.0").unwrap();
        let bad = inspect(&project, Location::Input, &file("assets/brick/brick.amat"));
        assert!(row(&bad, "Error").contains("out of range"));
    }

    #[test]
    fn fonts() {
        let dir = tempfile::tempdir().unwrap();
        let project = project(dir.path(), Default::default());
        fs::create_dir_all(dir.path().join("assets")).unwrap();
        let font = dir.path().join("assets/monogram.ttf");
        fs::copy(
            concat!(env!("CARGO_MANIFEST_DIR"), "/samples/monogram.ttf"),
            &font,
        )
        .unwrap();
        let i = inspect(&project, Location::Input, &font);
        assert_eq!(row(&i, "Kind"), "Font");
        assert_eq!(row(&i, "Outlines"), "TrueType");
        assert!(i.specimen);
        assert!(i.preview.is_some());

        let broken = dir.path().join("assets/broken.otf");
        fs::write(&broken, "nope").unwrap();
        let i = inspect(&project, Location::Input, &broken);
        assert_eq!(row(&i, "Kind"), "Font");
        assert!(row(&i, "Error").starts_with("not a valid font"));
        assert!(i.preview.is_none());

        // Fonts are only inspected as sources.
        let i = inspect(&project, Location::Output, &font);
        assert_eq!(row(&i, "Kind"), "File");
    }

    #[test]
    fn models() {
        let dir = tempfile::tempdir().unwrap();
        let project = project(dir.path(), Default::default());
        fs::create_dir_all(dir.path().join("assets")).unwrap();
        let fox = dir.path().join("assets/Fox.glb");
        fs::copy(
            concat!(env!("CARGO_MANIFEST_DIR"), "/samples/Fox.glb"),
            &fox,
        )
        .unwrap();
        let i = inspect(&project, Location::Input, &fox);
        assert_eq!(row(&i, "Kind"), "Model");
        assert_eq!(row(&i, "Animations"), "3");
        assert_eq!(row(&i, "Meshlet limits"), "64 vertices, 124 triangles");
        assert_eq!(row(&i, "Asset path"), "Fox.amesh.bin");
        assert_eq!(i.animations.len(), 3);
        assert!(i.model);

        let broken = dir.path().join("assets/broken.gltf");
        fs::write(&broken, "{").unwrap();
        let i = inspect(&project, Location::Input, &broken);
        assert!(row(&i, "Error").starts_with("not a valid glTF file"));
        assert!(!i.model);
    }

    #[test]
    fn other_files_missing_files_and_errors() {
        let dir = tempfile::tempdir().unwrap();
        let project = project(dir.path(), Default::default());
        fs::create_dir_all(dir.path().join("assets")).unwrap();
        fs::create_dir_all(dir.path().join("build")).unwrap();

        let notes = dir.path().join("assets/notes.txt");
        fs::write(&notes, "hello").unwrap();
        let i = inspect(&project, Location::Input, &notes);
        assert_eq!(i.rows, [("Kind", "Ignored".into()), ("Size", "5 B".into())]);

        let broken = dir.path().join("assets/broken.png");
        fs::write(&broken, "not a png").unwrap();
        let i = inspect(&project, Location::Input, &broken);
        assert_eq!(row(&i, "Kind"), "Source texture");
        assert!(i.preview.is_none());
        assert!(!row(&i, "Error").is_empty());

        let fake = dir.path().join("build/fake.atex.bin");
        fs::write(&fake, "nope").unwrap();
        let i = inspect(&project, Location::Output, &fake);
        assert_eq!(row(&i, "Error"), "not an ATEX file");

        let nested_manifest = dir.path().join("build/sub/assetc.aman.bin");
        fs::create_dir_all(nested_manifest.parent().unwrap()).unwrap();
        fs::write(&nested_manifest, "x").unwrap();
        let i = inspect(&project, Location::Output, &nested_manifest);
        assert_eq!(row(&i, "Kind"), "File");

        let gone = inspect(
            &project,
            Location::Input,
            &dir.path().join("assets/gone.png"),
        );
        assert!(gone.missing);
        assert_eq!(gone.name, "gone.png");
    }
}
