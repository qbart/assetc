//! Model properties, shapes, regions, paths and color sets as kept in `.amod` sidecars; see
//! docs/spec/amod.md#properties, docs/features/shapes.md and docs/features/regions.md.

use std::collections::{BTreeMap, BTreeSet};

use crate::amod::locator_color;
use crate::gradient::{self, Stop, format_color, parse_color};

/// A property's value; see docs/features/properties.md#property.
#[derive(Debug, Clone, PartialEq)]
pub enum PropValue {
    Bool(bool),
    Int(i64),
    Float(f64),
    Text(String),
}

impl PropValue {
    pub const TYPES: [&'static str; 4] = ["Bool", "Int", "Float", "Text"];

    /// Index in [`Self::TYPES`].
    pub fn type_index(&self) -> usize {
        match self {
            Self::Bool(_) => 0,
            Self::Int(_) => 1,
            Self::Float(_) => 2,
            Self::Text(_) => 3,
        }
    }

    /// This value as type `index` of [`Self::TYPES`], converted where it can be.
    pub fn converted(&self, index: usize) -> Self {
        let number = match self {
            Self::Bool(b) => Some(f64::from(u8::from(*b))),
            Self::Int(i) => Some(*i as f64),
            Self::Float(f) => Some(*f),
            Self::Text(t) => t.trim().parse::<f64>().ok(),
        };
        match index {
            0 => Self::Bool(match self {
                Self::Text(t) => t.trim() == "true" || number.is_some_and(|n| n != 0.0),
                _ => number.is_some_and(|n| n != 0.0),
            }),
            1 => Self::Int(number.map_or(0, |n| n.round() as i64)),
            2 => Self::Float(number.unwrap_or(0.0)),
            _ => Self::Text(match self {
                Self::Text(t) => t.clone(),
                other => other.to_toml(),
            }),
        }
    }

    fn from_toml(key: &str, value: &toml::Value) -> Result<Self, String> {
        Ok(match value {
            toml::Value::Boolean(b) => Self::Bool(*b),
            toml::Value::Integer(i) => Self::Int(*i),
            toml::Value::Float(f) => Self::Float(*f),
            toml::Value::String(s) => Self::Text(s.clone()),
            _ => {
                return Err(format!(
                    "property {key:?} is not a bool, integer, float or string"
                ));
            }
        })
    }

    pub fn to_toml(&self) -> String {
        match self {
            Self::Bool(b) => b.to_string(),
            Self::Int(i) => i.to_string(),
            Self::Float(f) => toml::Value::Float(*f).to_string(),
            Self::Text(t) => toml::Value::from(t.as_str()).to_string(),
        }
    }
}

/// Key / value pairs, sorted by key.
pub type Properties = BTreeMap<String, PropValue>;

pub fn parse_properties(value: toml::Value) -> Result<Properties, String> {
    let toml::Value::Table(table) = value else {
        return Err("properties is not a table".into());
    };
    table
        .iter()
        .map(|(key, value)| {
            if key.is_empty() {
                return Err("a property has an empty key".into());
            }
            Ok((key.clone(), PropValue::from_toml(key, value)?))
        })
        .collect()
}

/// A TOML key: bare when it can be, quoted otherwise.
fn key(key: &str) -> String {
    let bare = !key.is_empty()
        && key
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-');
    if bare {
        key.to_owned()
    } else {
        toml::Value::from(key).to_string()
    }
}

pub fn write_properties(table: &str, properties: &Properties, out: &mut String) {
    if properties.is_empty() {
        return;
    }
    *out += &format!("\n[{table}]\n");
    for (k, v) in properties {
        *out += &format!("{} = {}\n", key(k), v.to_toml());
    }
}

/// `<base>`, or `<base>_<n>` with the smallest `n` from 2 that `taken` does not hold.
pub fn free_name(base: &str, taken: impl Fn(&str) -> bool) -> String {
    std::iter::once(base.to_owned())
        .chain((2..).map(|n| format!("{base}_{n}")))
        .find(|name| !taken(name))
        .expect("a free name")
}

/// What a shape is, with its size; see docs/features/shapes.md#shape.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ShapeType {
    Box {
        size: [f32; 3],
    },
    Sphere {
        radius: f32,
    },
    Capsule {
        radius: f32,
        height: f32,
    },
    Hull,
    /// A disc in its XZ plane.
    Circle {
        radius: f32,
    },
    /// A rectangle in its XZ plane: its size along X and Z.
    Plane {
        size: [f32; 2],
    },
    Cylinder {
        radius: f32,
        height: f32,
    },
    /// Base at `-height / 2`, apex at `+height / 2`.
    Cone {
        radius: f32,
        height: f32,
    },
}

impl ShapeType {
    pub const NAMES: [&'static str; 8] = [
        "Box",
        "Sphere",
        "Capsule",
        "Convex hull",
        "Circle",
        "Plane",
        "Cylinder",
        "Cone",
    ];
    const KEYS: [&'static str; 8] = [
        "box", "sphere", "capsule", "hull", "circle", "plane", "cylinder", "cone",
    ];
    /// Indices in the order the Type dropdown lists them.
    pub const MENU: [usize; 8] = [0, 1, 2, 6, 7, 5, 4, 3];

    /// Index in [`Self::NAMES`], and the `type` field of the compiled record.
    pub fn index(self) -> usize {
        match self {
            Self::Box { .. } => 0,
            Self::Sphere { .. } => 1,
            Self::Capsule { .. } => 2,
            Self::Hull => 3,
            Self::Circle { .. } => 4,
            Self::Plane { .. } => 5,
            Self::Cylinder { .. } => 6,
            Self::Cone { .. } => 7,
        }
    }

    fn radius(self) -> Option<f32> {
        match self {
            Self::Sphere { radius }
            | Self::Circle { radius }
            | Self::Capsule { radius, .. }
            | Self::Cylinder { radius, .. }
            | Self::Cone { radius, .. } => Some(radius),
            _ => None,
        }
    }

    fn height(self) -> Option<f32> {
        match self {
            Self::Capsule { height, .. }
            | Self::Cylinder { height, .. }
            | Self::Cone { height, .. } => Some(height),
            _ => None,
        }
    }

    /// Type `index` keeping the sizes that apply; others are `extent / 10`
    /// (a radius half that).
    pub fn with_index(self, index: usize, extent: f32) -> Self {
        let tenth = extent / 10.0;
        let radius = self.radius().unwrap_or(tenth / 2.0);
        let height = self.height().unwrap_or(tenth);
        let size = match self {
            Self::Box { size } => size,
            Self::Plane { size: [x, z] } => [x, tenth, z],
            _ => [tenth; 3],
        };
        match index {
            0 => Self::Box { size },
            1 => Self::Sphere { radius },
            2 => Self::Capsule { radius, height },
            4 => Self::Circle { radius },
            5 => Self::Plane {
                size: [size[0], size[2]],
            },
            6 => Self::Cylinder { radius, height },
            7 => Self::Cone { radius, height },
            _ => Self::Hull,
        }
    }
}

/// A simple volume on a model; see docs/features/shapes.md.
#[derive(Debug, Clone, PartialEq)]
pub struct Shape {
    pub name: String,
    pub kind: String,
    pub shape: ShapeType,
    pub joint: Option<String>,
    pub translation: [f32; 3],
    pub rotation: [f32; 4],
    pub color: Option<String>,
    pub properties: Properties,
}

impl Shape {
    /// A box of `extent / 10` in model space at the origin.
    pub fn new(name: String, extent: f32) -> Self {
        Self {
            name,
            kind: String::new(),
            shape: ShapeType::Box {
                size: [extent / 10.0; 3],
            },
            joint: None,
            translation: [0.0; 3],
            rotation: [0.0, 0.0, 0.0, 1.0],
            color: None,
            properties: Properties::new(),
        }
    }
}

fn floats<const N: usize>(name: &str, value: &toml::Value) -> Result<[f32; N], String> {
    let items = value
        .as_array()
        .filter(|a| a.len() == N)
        .ok_or_else(|| format!("{name} is not an array of {N} numbers"))?;
    let mut out = [0.0; N];
    for (o, item) in out.iter_mut().zip(items) {
        *o = item
            .as_float()
            .or_else(|| item.as_integer().map(|i| i as f64))
            .ok_or_else(|| format!("{name} is not an array of {N} numbers"))? as f32;
    }
    Ok(out)
}

fn float(name: &str, value: &toml::Value) -> Result<f32, String> {
    value
        .as_float()
        .or_else(|| value.as_integer().map(|i| i as f64))
        .map(|f| f as f32)
        .ok_or_else(|| format!("{name} is not a number"))
}

fn text(name: &str, value: &toml::Value) -> Result<String, String> {
    value
        .as_str()
        .map(str::to_owned)
        .ok_or_else(|| format!("{name} is not a string"))
}

fn color(value: &toml::Value) -> Result<String, String> {
    let color = text("color", value)?;
    locator_color(&color)
        .map(|_| color.clone())
        .ok_or_else(|| format!("color {color:?} is not #rrggbb"))
}

fn tags(value: &toml::Value) -> Result<Vec<String>, String> {
    let items = value.as_array().ok_or("tags is not an array of strings")?;
    let mut out: Vec<String> = Vec::new();
    for item in items {
        let tag = text("a tag", item)?;
        if tag.is_empty() || tag.contains(',') || out.contains(&tag) {
            return Err(format!("tag {tag:?} is empty, has a comma or is repeated"));
        }
        out.push(tag);
    }
    Ok(out)
}

/// The tables of an array of tables named `what`, each with a unique non-empty `name`.
fn named_tables(value: toml::Value, what: &str) -> Result<Vec<(String, toml::Table)>, String> {
    let toml::Value::Array(items) = value else {
        return Err(format!("{what}s is not an array of tables"));
    };
    let mut out: Vec<(String, toml::Table)> = Vec::new();
    for (i, item) in items.into_iter().enumerate() {
        let toml::Value::Table(mut table) = item else {
            return Err(format!("{what} {} is not a table", i + 1));
        };
        let name = match table.remove("name") {
            Some(value) => text("name", &value).map_err(|e| format!("{what} {}: {e}", i + 1))?,
            None => return Err(format!("{what} {}: no name", i + 1)),
        };
        if name.is_empty() {
            return Err(format!("{what} {}: empty name", i + 1));
        }
        if out.iter().any(|(n, _)| *n == name) {
            return Err(format!("{what} {name:?}: name used twice"));
        }
        out.push((name, table));
    }
    Ok(out)
}

pub fn parse_shapes(value: toml::Value) -> Result<Vec<Shape>, String> {
    named_tables(value, "shape")?
        .into_iter()
        .map(|(name, mut table)| {
            let fail = |e: String| format!("shape {name:?}: {e}");
            let ty = match table.remove("type") {
                Some(v) => text("type", &v).map_err(fail)?,
                None => return Err(fail("no type".into())),
            };
            let index = ShapeType::KEYS
                .iter()
                .position(|k| *k == ty)
                .ok_or_else(|| {
                    fail(format!(
                        "type {ty:?} is not box, sphere, capsule, cylinder, cone, plane, circle or hull"
                    ))
                })?;
            let positive = |name: &str, v: f32| {
                if v > 0.0 {
                    Ok(v)
                } else {
                    Err(format!("{name} must be more than 0"))
                }
            };
            let radius = table
                .remove("radius")
                .map(|v| float("radius", &v).and_then(|r| positive("radius", r)))
                .transpose()
                .map_err(fail)?;
            let height = table
                .remove("height")
                .map(|v| float("height", &v).and_then(|h| positive("height", h)))
                .transpose()
                .map_err(fail)?;
            // A plane's two values go in X and Z.
            let size = table
                .remove("size")
                .map(|v| {
                    let size = if index == 5 {
                        let [x, z] = floats::<2>("size", &v)?;
                        [x, 1.0, z]
                    } else {
                        floats::<3>("size", &v)?
                    };
                    for s in size {
                        positive("size", s)?;
                    }
                    Ok(size)
                })
                .transpose()
                .map_err(fail)?;
            let translation = table
                .remove("translation")
                .map(|v| floats::<3>("translation", &v))
                .transpose()
                .map_err(fail)?;
            let rotation = table
                .remove("rotation")
                .map(|v| floats::<4>("rotation", &v))
                .transpose()
                .map_err(fail)?;
            if rotation.is_some_and(|r| r == [0.0; 4]) {
                return Err(fail("zero rotation".into()));
            }
            let has_size = matches!(index, 0 | 5);
            let has_radius = matches!(index, 1 | 2 | 4 | 6 | 7);
            let has_height = matches!(index, 2 | 6 | 7);
            let placed = index != 3;
            let misplaced = [
                ("size", size.is_some() && !has_size),
                ("radius", radius.is_some() && !has_radius),
                ("height", height.is_some() && !has_height),
                ("translation", translation.is_some() && !placed),
                ("rotation", rotation.is_some() && !placed),
            ]
            .into_iter()
            .find_map(|(key, wrong)| wrong.then_some(key));
            if let Some(key) = misplaced {
                return Err(fail(format!("{key} does not apply to a {ty}")));
            }
            let shape = match index {
                0 => ShapeType::Box {
                    size: size.unwrap_or([1.0; 3]),
                },
                1 => ShapeType::Sphere {
                    radius: radius.unwrap_or(0.5),
                },
                2 => ShapeType::Capsule {
                    radius: radius.unwrap_or(0.5),
                    height: height.unwrap_or(1.0),
                },
                4 => ShapeType::Circle {
                    radius: radius.unwrap_or(0.5),
                },
                5 => {
                    let [x, _, z] = size.unwrap_or([1.0; 3]);
                    ShapeType::Plane { size: [x, z] }
                }
                6 => ShapeType::Cylinder {
                    radius: radius.unwrap_or(0.5),
                    height: height.unwrap_or(1.0),
                },
                7 => ShapeType::Cone {
                    radius: radius.unwrap_or(0.5),
                    height: height.unwrap_or(1.0),
                },
                _ => ShapeType::Hull,
            };
            let kind = table
                .remove("kind")
                .map(|v| text("kind", &v))
                .transpose()
                .map_err(fail)?;
            let joint = table
                .remove("joint")
                .map(|v| text("joint", &v))
                .transpose()
                .map_err(fail)?;
            let color = table
                .remove("color")
                .map(|v| color(&v))
                .transpose()
                .map_err(fail)?;
            let properties = table
                .remove("properties")
                .map(parse_properties)
                .transpose()
                .map_err(fail)?;
            if let Some(key) = table.keys().next() {
                return Err(fail(format!("unknown key {key:?}")));
            }
            Ok(Shape {
                name: name.clone(),
                kind: kind.unwrap_or_default(),
                shape,
                joint,
                translation: translation.unwrap_or([0.0; 3]),
                rotation: rotation.unwrap_or([0.0, 0.0, 0.0, 1.0]),
                color,
                properties: properties.unwrap_or_default(),
            })
        })
        .collect()
}

fn write_floats(values: &[f32]) -> String {
    let items: Vec<String> = values.iter().map(|v| format!("{v:?}")).collect();
    format!("[{}]", items.join(", "))
}

fn write_strings(values: &[String]) -> String {
    let items: Vec<String> = values
        .iter()
        .map(|v| toml::Value::from(v.as_str()).to_string())
        .collect();
    format!("[{}]", items.join(", "))
}

pub fn write_shapes(shapes: &[Shape], out: &mut String) {
    for shape in shapes {
        let string = |s: &str| toml::Value::from(s).to_string();
        *out += "\n[[shapes]]\n";
        *out += &format!("name = {}\n", string(&shape.name));
        if !shape.kind.is_empty() {
            *out += &format!("kind = {}\n", string(&shape.kind));
        }
        *out += &format!("type = \"{}\"\n", ShapeType::KEYS[shape.shape.index()]);
        if let Some(joint) = &shape.joint {
            *out += &format!("joint = {}\n", string(joint));
        }
        if shape.shape != ShapeType::Hull {
            *out += &format!("translation = {}\n", write_floats(&shape.translation));
            *out += &format!("rotation = {}\n", write_floats(&shape.rotation));
        }
        match shape.shape {
            ShapeType::Box { size } => *out += &format!("size = {}\n", write_floats(&size)),
            ShapeType::Plane { size } => *out += &format!("size = {}\n", write_floats(&size)),
            ShapeType::Sphere { radius } | ShapeType::Circle { radius } => {
                *out += &format!("radius = {radius:?}\n");
            }
            ShapeType::Capsule { radius, height }
            | ShapeType::Cylinder { radius, height }
            | ShapeType::Cone { radius, height } => {
                *out += &format!("radius = {radius:?}\nheight = {height:?}\n");
            }
            ShapeType::Hull => {}
        }
        if let Some(color) = &shape.color {
            *out += &format!("color = {}\n", string(color));
        }
        write_properties("shapes.properties", &shape.properties, out);
    }
}

/// A painted triangle: glTF mesh, primitive and triangle index.
pub type TriangleId = (u32, u32, u32);

/// A named set of triangles; see docs/features/regions.md.
#[derive(Debug, Clone, PartialEq)]
pub struct Region {
    pub name: String,
    pub tags: Vec<String>,
    pub color: String,
    pub materials: Vec<String>,
    /// Whole glTF primitives: mesh and primitive index.
    pub submeshes: BTreeSet<(u32, u32)>,
    pub triangles: BTreeSet<TriangleId>,
}

/// Most regions a model has: one bit each in a `u32`.
pub const MAX_REGIONS: usize = 32;

pub fn parse_regions(value: toml::Value) -> Result<Vec<Region>, String> {
    let tables = named_tables(value, "region")?;
    if tables.len() > MAX_REGIONS {
        return Err(format!("{} regions, at most {MAX_REGIONS}", tables.len()));
    }
    tables
        .into_iter()
        .map(|(name, mut table)| {
            let fail = |e: String| format!("region {name:?}: {e}");
            let color = match table.remove("color") {
                Some(v) => color(&v).map_err(fail)?,
                None => return Err(fail("no color".into())),
            };
            let tags = table
                .remove("tags")
                .map(|v| tags(&v))
                .transpose()
                .map_err(fail)?
                .unwrap_or_default();
            let mut materials: Vec<String> = Vec::new();
            if let Some(v) = table.remove("materials") {
                let items = v
                    .as_array()
                    .ok_or_else(|| fail("materials is not an array of strings".into()))?;
                for item in items {
                    let material = text("a material", item).map_err(fail)?;
                    if materials.contains(&material) {
                        return Err(fail(format!("material {material:?} is listed twice")));
                    }
                    materials.push(material);
                }
            }
            let mut submeshes = BTreeSet::new();
            if let Some(v) = table.remove("submeshes") {
                let items = v
                    .as_array()
                    .ok_or_else(|| fail("submeshes is not an array of pairs".into()))?;
                for item in items {
                    let pair: Option<Vec<u32>> =
                        item.as_array().filter(|r| r.len() == 2).and_then(|r| {
                            r.iter()
                                .map(|n| n.as_integer().and_then(|n| u32::try_from(n).ok()))
                                .collect()
                        });
                    let Some([mesh, primitive]) = pair.and_then(|n| <[u32; 2]>::try_from(n).ok())
                    else {
                        return Err(fail("a submesh is not [mesh, primitive]".into()));
                    };
                    if !submeshes.insert((mesh, primitive)) {
                        return Err(fail(format!(
                            "submesh [{mesh}, {primitive}] is listed twice"
                        )));
                    }
                }
            }
            let mut triangles = BTreeSet::new();
            if let Some(v) = table.remove("triangles") {
                let runs = v
                    .as_array()
                    .ok_or_else(|| fail("triangles is not an array of runs".into()))?;
                for run in runs {
                    let numbers: Option<Vec<u32>> =
                        run.as_array().filter(|r| r.len() == 4).and_then(|r| {
                            r.iter()
                                .map(|n| n.as_integer().and_then(|n| u32::try_from(n).ok()))
                                .collect()
                        });
                    let Some([mesh, primitive, first, count]) =
                        numbers.and_then(|n| <[u32; 4]>::try_from(n).ok())
                    else {
                        return Err(fail(
                            "a triangle run is not [mesh, primitive, first, count]".into(),
                        ));
                    };
                    if count == 0 {
                        return Err(fail("a triangle run has a count of 0".into()));
                    }
                    let end = first
                        .checked_add(count)
                        .ok_or_else(|| fail("a triangle run is too long".into()))?;
                    triangles.extend((first..end).map(|t| (mesh, primitive, t)));
                }
            }
            if let Some(key) = table.keys().next() {
                return Err(fail(format!("unknown key {key:?}")));
            }
            Ok(Region {
                name: name.clone(),
                tags,
                color,
                materials,
                submeshes,
                triangles,
            })
        })
        .collect()
}

/// `triangles` as runs `[mesh, primitive, first, count]`.
pub fn triangle_runs(triangles: &BTreeSet<TriangleId>) -> Vec<[u32; 4]> {
    let mut runs: Vec<[u32; 4]> = Vec::new();
    for &(mesh, primitive, t) in triangles {
        match runs.last_mut() {
            Some(run) if run[0] == mesh && run[1] == primitive && run[2] + run[3] == t => {
                run[3] += 1;
            }
            _ => runs.push([mesh, primitive, t, 1]),
        }
    }
    runs
}

pub fn write_regions(regions: &[Region], out: &mut String) {
    for region in regions {
        *out += "\n[[regions]]\n";
        *out += &format!("name = {}\n", toml::Value::from(region.name.as_str()));
        if !region.tags.is_empty() {
            *out += &format!("tags = {}\n", write_strings(&region.tags));
        }
        *out += &format!("color = {}\n", toml::Value::from(region.color.as_str()));
        if !region.materials.is_empty() {
            *out += &format!("materials = {}\n", write_strings(&region.materials));
        }
        if !region.submeshes.is_empty() {
            let pairs: Vec<String> = region
                .submeshes
                .iter()
                .map(|(m, p)| format!("[{m}, {p}]"))
                .collect();
            *out += &format!("submeshes = [{}]\n", pairs.join(", "));
        }
        let runs = triangle_runs(&region.triangles);
        if !runs.is_empty() {
            let lines: Vec<String> = runs
                .chunks(4)
                .map(|line| {
                    line.iter()
                        .map(|r| format!("[{}, {}, {}, {}]", r[0], r[1], r[2], r[3]))
                        .collect::<Vec<_>>()
                        .join(", ")
                })
                .collect();
            *out += &if lines.len() == 1 {
                format!("triangles = [{}]\n", lines[0])
            } else {
                format!("triangles = [\n    {},\n]\n", lines.join(",\n    "))
            };
        }
    }
}

/// A curve on a model; see docs/features/paths.md.
#[derive(Debug, Clone, PartialEq)]
pub struct Path {
    pub name: String,
    pub kind: String,
    pub joint: Option<String>,
    pub points: Vec<[f32; 3]>,
    pub closed: bool,
    pub tension: f32,
    pub alpha: f32,
    pub color: Option<String>,
    pub properties: Properties,
}

impl Path {
    /// Two points in model space: the origin and `extent / 10` along X.
    pub fn new(name: String, extent: f32) -> Self {
        Self {
            name,
            kind: String::new(),
            joint: None,
            points: vec![[0.0; 3], [extent / 10.0, 0.0, 0.0]],
            closed: false,
            tension: 0.0,
            alpha: 0.5,
            color: None,
            properties: Properties::new(),
        }
    }
}

pub fn parse_paths(value: toml::Value) -> Result<Vec<Path>, String> {
    named_tables(value, "path")?
        .into_iter()
        .map(|(name, mut table)| {
            let fail = |e: String| format!("path {name:?}: {e}");
            let unit = |key: &str, v: &toml::Value| {
                let f = float(key, v)?;
                if (0.0..=1.0).contains(&f) {
                    Ok(f)
                } else {
                    Err(format!("{key} is not between 0 and 1"))
                }
            };
            let text_key = |table: &mut toml::Table, key: &str| {
                table.remove(key).map(|v| text(key, &v)).transpose()
            };
            let kind = text_key(&mut table, "kind").map_err(fail)?;
            let joint = text_key(&mut table, "joint").map_err(fail)?;
            let points = match table.remove("points") {
                Some(v) => v
                    .as_array()
                    .ok_or_else(|| fail("points is not an array of points".into()))?
                    .iter()
                    .map(|p| floats::<3>("a point", p))
                    .collect::<Result<Vec<_>, _>>()
                    .map_err(fail)?,
                None => Vec::new(),
            };
            let closed = match table.remove("closed") {
                Some(v) => v
                    .as_bool()
                    .ok_or_else(|| fail("closed is not true or false".into()))?,
                None => false,
            };
            let tension = table
                .remove("tension")
                .map(|v| unit("tension", &v))
                .transpose()
                .map_err(fail)?;
            let alpha = table
                .remove("alpha")
                .map(|v| unit("alpha", &v))
                .transpose()
                .map_err(fail)?;
            let color = table
                .remove("color")
                .map(|v| color(&v))
                .transpose()
                .map_err(fail)?;
            let properties = table
                .remove("properties")
                .map(parse_properties)
                .transpose()
                .map_err(fail)?;
            if let Some(key) = table.keys().next() {
                return Err(fail(format!("unknown key {key:?}")));
            }
            Ok(Path {
                name: name.clone(),
                kind: kind.unwrap_or_default(),
                joint,
                points,
                closed,
                tension: tension.unwrap_or(0.0),
                alpha: alpha.unwrap_or(0.5),
                color,
                properties: properties.unwrap_or_default(),
            })
        })
        .collect()
}

pub fn write_paths(paths: &[Path], out: &mut String) {
    for path in paths {
        let string = |s: &str| toml::Value::from(s).to_string();
        *out += "\n[[paths]]\n";
        *out += &format!("name = {}\n", string(&path.name));
        if !path.kind.is_empty() {
            *out += &format!("kind = {}\n", string(&path.kind));
        }
        if let Some(joint) = &path.joint {
            *out += &format!("joint = {}\n", string(joint));
        }
        if path.points.is_empty() {
            *out += "points = []\n";
        } else {
            *out += "points = [\n";
            for point in &path.points {
                *out += &format!("    {},\n", write_floats(point));
            }
            *out += "]\n";
        }
        *out += &format!("closed = {}\n", path.closed);
        *out += &format!("tension = {:?}\n", path.tension);
        *out += &format!("alpha = {:?}\n", path.alpha);
        if let Some(color) = &path.color {
            *out += &format!("color = {}\n", string(color));
        }
        write_properties("paths.properties", &path.properties, out);
    }
}

/// How an authored color set colors the vertices; see
/// docs/features/vertex-colors.md#authored-sets.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ColorFill {
    Solid,
    #[default]
    Linear,
    Radial,
}

impl ColorFill {
    pub const ALL: [Self; 3] = [Self::Solid, Self::Linear, Self::Radial];

    pub fn key(self) -> &'static str {
        match self {
            Self::Solid => "solid",
            Self::Linear => "linear",
            Self::Radial => "radial",
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Solid => "Solid",
            Self::Linear => "Linear",
            Self::Radial => "Radial",
        }
    }
}

/// How a written color set reaches the game; see docs/features/vertex-colors.md#export.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ColorExport {
    /// A color per vertex.
    #[default]
    Colors,
    /// The gradient as a texture, and a UV set into it.
    Texture,
    /// Colors and the texture with its UV set.
    Both,
}

impl ColorExport {
    pub const ALL: [Self; 3] = [Self::Colors, Self::Texture, Self::Both];

    pub fn key(self) -> &'static str {
        match self {
            Self::Colors => "colors",
            Self::Texture => "texture",
            Self::Both => "both",
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Colors => "Color buffer",
            Self::Texture => "Texture + UV buffer",
            Self::Both => "Both",
        }
    }
}

/// How a color set is laid over the set it blends with; see
/// docs/features/vertex-colors.md#blending. It is assetc-colors'.
pub use assetc_colors::blend::BlendMode;

/// A set an authored color set is laid over.
#[derive(Debug, Clone, PartialEq)]
pub struct Blend {
    /// The base, by name.
    pub with: String,
    pub mode: BlendMode,
    /// 0 to 1.
    pub amount: f32,
}

/// A color set of a model: one of its glTF sets, or one made in assetc; see
/// docs/features/vertex-colors.md.
#[derive(Debug, Clone, PartialEq)]
pub struct ColorSet {
    pub name: String,
    /// `n` of the glTF's `COLOR_n` this set is; `None` for an authored set, which the fields
    /// below describe.
    pub gltf: Option<u32>,
    pub fill: ColorFill,
    /// Solid: sRGB, straight alpha.
    pub color: [u8; 4],
    /// Linear and Radial: the ends, in model space.
    pub from: [f32; 3],
    pub to: [f32; 3],
    /// Linear and Radial: at least two, ordered by position.
    pub stops: Vec<Stop>,
    pub blend: Option<Blend>,
    /// Linear and Radial: how the set is written.
    pub export: ColorExport,
}

fn black_to_white() -> Vec<Stop> {
    vec![
        Stop {
            at: 0.0,
            color: [0, 0, 0, 255],
        },
        Stop {
            at: 1.0,
            color: [255, 255, 255, 255],
        },
    ]
}

impl ColorSet {
    /// Linear, black to white, from `from` to `to`.
    pub fn new(name: String, from: [f32; 3], to: [f32; 3]) -> Self {
        Self {
            name,
            gltf: None,
            fill: ColorFill::Linear,
            color: [255; 4],
            from,
            to,
            stops: black_to_white(),
            blend: None,
            export: ColorExport::Colors,
        }
    }

    /// The glTF's `COLOR_<n>`, named `name`.
    pub fn gltf(n: u32, name: String) -> Self {
        Self {
            gltf: Some(n),
            ..Self::new(name, [0.0; 3], [0.0, 1.0, 0.0])
        }
    }
}

pub fn parse_colors(value: toml::Value) -> Result<Vec<ColorSet>, String> {
    let sets: Vec<ColorSet> = named_tables(value, "color set")?
        .into_iter()
        .map(|(name, mut table)| {
            let fail = |e: String| format!("color set {name:?}: {e}");
            if let Some(v) = table.remove("gltf") {
                let key = text("gltf", &v).map_err(fail)?;
                let n = color_attribute(&key)
                    .ok_or_else(|| fail(format!("gltf {key:?} is not COLOR_<n>")))?;
                if let Some(key) = table.keys().next() {
                    return Err(fail(format!("unknown key {key:?} for a glTF set")));
                }
                return Ok(ColorSet::gltf(n, name.clone()));
            }
            let fill = match table.remove("fill") {
                Some(v) => {
                    let key = text("fill", &v).map_err(fail)?;
                    ColorFill::ALL
                        .into_iter()
                        .find(|f| f.key() == key)
                        .ok_or_else(|| {
                            fail(format!(
                                "unknown fill {key:?} (use solid, linear or radial)"
                            ))
                        })?
                }
                None => ColorFill::Linear,
            };
            let color = match table.remove("color") {
                Some(v) => {
                    let text = text("color", &v).map_err(fail)?;
                    parse_color(&text)
                        .filter(|_| text.starts_with('#'))
                        .ok_or_else(|| {
                            fail(format!("color {text:?} is not #rrggbb or #rrggbbaa"))
                        })?
                }
                None => [255; 4],
            };
            let point = |table: &mut toml::Table, key: &str, default: [f32; 3]| {
                table
                    .remove(key)
                    .map(|v| floats::<3>(key, &v))
                    .transpose()
                    .map(|p| p.unwrap_or(default))
            };
            let from = point(&mut table, "from", [0.0; 3]).map_err(fail)?;
            let to = point(&mut table, "to", [0.0, 1.0, 0.0]).map_err(fail)?;
            let stops = table
                .remove("stops")
                .map(gradient::parse_stops)
                .transpose()
                .map_err(fail)?
                .unwrap_or_else(black_to_white);
            let blend = table
                .remove("blend")
                .map(parse_blend)
                .transpose()
                .map_err(fail)?;
            let export = match table.remove("export") {
                Some(v) => {
                    let key = text("export", &v).map_err(fail)?;
                    ColorExport::ALL
                        .into_iter()
                        .find(|e| e.key() == key)
                        .ok_or_else(|| {
                            fail(format!(
                                "unknown export {key:?} (use colors, texture or both)"
                            ))
                        })?
                }
                None => ColorExport::Colors,
            };
            if let Some(key) = table.keys().next() {
                return Err(fail(format!("unknown key {key:?}")));
            }
            Ok(ColorSet {
                name: name.clone(),
                gltf: None,
                fill,
                color,
                from,
                to,
                stops,
                blend,
                export,
            })
        })
        .collect::<Result<_, String>>()?;
    for (i, set) in sets.iter().enumerate() {
        if let Some(n) = set.gltf
            && sets[..i].iter().any(|s| s.gltf == Some(n))
        {
            return Err(format!("color set {:?}: COLOR_{n} listed twice", set.name));
        }
    }
    Ok(sets)
}

fn parse_blend(value: toml::Value) -> Result<Blend, String> {
    let toml::Value::Table(mut table) = value else {
        return Err("blend is not a table".into());
    };
    let with = match table.remove("with") {
        Some(v) => text("blend with", &v)?,
        None => return Err("blend has no with".into()),
    };
    if with.is_empty() {
        return Err("blend with is empty".into());
    }
    let mode = match table.remove("mode") {
        Some(v) => {
            let key = text("blend mode", &v)?;
            BlendMode::ALL
                .into_iter()
                .find(|m| m.key() == key)
                .ok_or_else(|| format!("unknown blend mode {key:?}"))?
        }
        None => BlendMode::Mix,
    };
    let amount = match table.remove("amount") {
        Some(v) => float("blend amount", &v)?,
        None => 1.0,
    };
    if !(0.0..=1.0).contains(&amount) {
        return Err("blend amount is not between 0 and 1".into());
    }
    if let Some(key) = table.keys().next() {
        return Err(format!("unknown blend key {key:?}"));
    }
    Ok(Blend { with, mode, amount })
}

pub fn write_colors(sets: &[ColorSet], out: &mut String) {
    for set in sets {
        let string = |s: &str| toml::Value::from(s).to_string();
        *out += "\n[[colors]]\n";
        *out += &format!("name = {}\n", string(&set.name));
        if let Some(n) = set.gltf {
            *out += &format!("gltf = \"COLOR_{n}\"\n");
            continue;
        }
        *out += &format!("fill = \"{}\"\n", set.fill.key());
        if set.fill == ColorFill::Solid {
            *out += &format!("color = \"{}\"\n", format_color(set.color));
        } else {
            *out += &format!("from = {}\n", write_floats(&set.from));
            *out += &format!("to = {}\n", write_floats(&set.to));
            gradient::write_stops(&set.stops, out);
            if set.export != ColorExport::Colors {
                *out += &format!("export = \"{}\"\n", set.export.key());
            }
        }
        if let Some(blend) = &set.blend {
            *out += &format!(
                "blend = {{ with = {}, mode = \"{}\", amount = {:?} }}\n",
                string(&blend.with),
                blend.mode.key(),
                blend.amount
            );
        }
    }
}

/// `COLOR_<n>` as `n`.
pub fn color_attribute(name: &str) -> Option<u32> {
    let n = name.strip_prefix("COLOR_")?;
    (!n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()) && (n == "0" || !n.starts_with('0')))
        .then(|| n.parse().ok())
        .flatten()
}

/// A named moment of an animation; see docs/features/animation-events.md.
#[derive(Debug, Clone, PartialEq)]
pub struct Event {
    /// The animation, by name.
    pub animation: String,
    pub name: String,
    /// Seconds from the animation's start.
    pub time: f32,
    pub properties: Properties,
}

pub fn parse_events(value: toml::Value) -> Result<Vec<Event>, String> {
    let toml::Value::Array(items) = value else {
        return Err("events is not an array of tables".into());
    };
    items
        .into_iter()
        .enumerate()
        .map(|(i, item)| {
            let fail = |e: String| format!("event {}: {e}", i + 1);
            let toml::Value::Table(mut table) = item else {
                return Err(fail("is not a table".into()));
            };
            let mut required =
                |key: &str| table.remove(key).ok_or_else(|| fail(format!("no {key}")));
            let animation = text("animation", &required("animation")?).map_err(fail)?;
            let name = text("name", &required("name")?).map_err(fail)?;
            let time = float("time", &required("time")?).map_err(fail)?;
            let properties = table
                .remove("properties")
                .map(parse_properties)
                .transpose()
                .map_err(fail)?
                .unwrap_or_default();
            if name.is_empty() {
                return Err(fail("empty name".into()));
            }
            if time < 0.0 || time.is_nan() {
                return Err(fail("time is below 0".into()));
            }
            if let Some(key) = table.keys().next() {
                return Err(fail(format!("unknown key {key:?}")));
            }
            Ok(Event {
                animation,
                name,
                time,
                properties,
            })
        })
        .collect()
}

pub fn write_events(events: &[Event], out: &mut String) {
    for event in events {
        let string = |s: &str| toml::Value::from(s).to_string();
        *out += "\n[[events]]\n";
        *out += &format!("animation = {}\n", string(&event.animation));
        *out += &format!("name = {}\n", string(&event.name));
        *out += &format!("time = {:?}\n", event.time);
        write_properties("events.properties", &event.properties, out);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shape_types_keep_the_sizes_that_apply() {
        let cone = ShapeType::Cone {
            radius: 0.3,
            height: 2.0,
        };
        assert_eq!(
            cone.with_index(6, 10.0),
            ShapeType::Cylinder {
                radius: 0.3,
                height: 2.0
            }
        );
        assert_eq!(cone.with_index(4, 10.0), ShapeType::Circle { radius: 0.3 });
        assert_eq!(
            cone.with_index(5, 10.0),
            ShapeType::Plane { size: [1.0, 1.0] }
        );
        let plane = ShapeType::Plane { size: [2.0, 3.0] };
        assert_eq!(
            plane.with_index(0, 10.0),
            ShapeType::Box {
                size: [2.0, 1.0, 3.0]
            }
        );
        assert_eq!(
            plane.with_index(7, 10.0),
            ShapeType::Cone {
                radius: 0.5,
                height: 1.0
            }
        );
        let mut menu = ShapeType::MENU;
        menu.sort();
        assert_eq!(menu, [0, 1, 2, 3, 4, 5, 6, 7]);
    }

    #[test]
    fn values_convert_between_types() {
        let v = PropValue::Text(" 2.6 ".into());
        assert_eq!(v.converted(1), PropValue::Int(3));
        assert_eq!(v.converted(2), PropValue::Float(2.6));
        assert_eq!(v.converted(0), PropValue::Bool(true));
        assert_eq!(
            PropValue::Text("x".into()).converted(2),
            PropValue::Float(0.0)
        );
        assert_eq!(
            PropValue::Bool(true).converted(3),
            PropValue::Text("true".into())
        );
        assert_eq!(
            PropValue::Float(1.5).converted(3),
            PropValue::Text("1.5".into())
        );
        assert_eq!(PropValue::Int(0).converted(0), PropValue::Bool(false));
    }

    #[test]
    fn runs_merge_neighbours() {
        let triangles: BTreeSet<TriangleId> = [
            (0, 0, 1),
            (0, 0, 2),
            (0, 0, 3),
            (0, 0, 7),
            (0, 1, 8),
            (1, 0, 0),
        ]
        .into();
        assert_eq!(
            triangle_runs(&triangles),
            [[0, 0, 1, 3], [0, 0, 7, 1], [0, 1, 8, 1], [1, 0, 0, 1]]
        );
    }

    #[test]
    fn free_names_skip_taken() {
        assert_eq!(free_name("shape", |n| n == "shape"), "shape_2");
    }
}
