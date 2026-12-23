//! `.amod` sidecars: per-file settings next to an input file, see docs/spec/amod.md.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde::Deserialize;

use crate::amesh::MeshPatch;
use crate::enrich::{self, Properties, Region, Shape};
use crate::noise::{self, Modifier};

#[derive(Debug, Default, Clone, PartialEq)]
pub struct Amod {
    /// `[mipmaps]`: how an image's generated mip levels keep its alpha coverage.
    pub mipmaps: Mipmaps,
    /// `[mesh]`: meshoptimizer settings of a glTF model.
    pub mesh: MeshPatch,
    /// `[materials]`: materials from the input in place of a glTF model's own, see
    /// docs/features/models.md#assigned-materials.
    pub materials: Materials,
    /// `[properties]`: a glTF model's properties, see docs/features/properties.md.
    pub properties: Properties,
    /// `[[locators]]`: a glTF model's locators, see docs/features/locators.md.
    pub locators: Vec<Locator>,
    /// `[[shapes]]`: a glTF model's shapes, see docs/features/shapes.md.
    pub shapes: Vec<Shape>,
    /// `[[regions]]`: a glTF model's regions, see docs/features/regions.md.
    pub regions: Vec<Region>,
    /// `[[paths]]`: a glTF model's paths, see docs/features/paths.md.
    pub paths: Vec<enrich::Path>,
    /// `[[colors]]`: a glTF model's color sets, see docs/features/vertex-colors.md.
    pub colors: Vec<enrich::ColorSet>,
    /// `[[paints]]`: a glTF model's texture paints, see docs/features/texture-paint.md.
    pub paints: Vec<crate::texture_paint::Paint>,
    /// `[[events]]`: a glTF model's animation events, see docs/features/animation-events.md.
    pub events: Vec<enrich::Event>,
    /// `[[modifiers]]`: an image's modifier stack, as in `.anoise` files.
    pub modifiers: Vec<Modifier>,
    /// `[[structs]]` and `[values]`: a glTF model's attached structs and their values, see
    /// docs/features/structs.md.
    pub structs: Vec<crate::structs::Attachment>,
    pub values: crate::structs::Values,
}

/// `[mipmaps]` of an image's sidecar; see docs/spec/amod.md#mipmaps.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Mipmaps {
    pub alpha_coverage: Option<crate::texture::AlphaCoverage>,
    pub alpha_cutoff: Option<f32>,
}

impl Mipmaps {
    pub fn is_empty(&self) -> bool {
        self.alpha_coverage.is_none() && self.alpha_cutoff.is_none()
    }

    /// As [`crate::texture::coverage`] takes it.
    pub fn own(&self) -> (Option<crate::texture::AlphaCoverage>, Option<f32>) {
        (self.alpha_coverage, self.alpha_cutoff)
    }

    fn parse(value: toml::Value) -> Result<Self, String> {
        let toml::Value::Table(mut table) = value else {
            return Err("[mipmaps] must be a table".into());
        };
        let mut out = Self::default();
        if let Some(v) = table.remove("alpha_coverage") {
            let found = v.as_str().and_then(crate::texture::AlphaCoverage::from_key);
            let message = "[mipmaps] alpha_coverage must be \"off\", \"texels\" or \"bilinear\"";
            out.alpha_coverage = Some(found.ok_or(message)?);
        }
        if let Some(v) = table.remove("alpha_cutoff") {
            let c = match v {
                toml::Value::Float(f) => f,
                toml::Value::Integer(i) => i as f64,
                _ => return Err("[mipmaps] alpha_cutoff must be a number".into()),
            };
            if !(0.0..=1.0).contains(&c) {
                return Err(format!("[mipmaps] alpha_cutoff {c} is not between 0 and 1"));
            }
            out.alpha_cutoff = Some(c as f32);
        }
        if let Some(key) = table.keys().next() {
            return Err(format!("[mipmaps] has an unknown key {key}"));
        }
        Ok(out)
    }

    fn write_to(self, out: &mut String) {
        if self.is_empty() {
            return;
        }
        *out += "\n[mipmaps]\n";
        if let Some(c) = self.alpha_coverage {
            *out += &format!("alpha_coverage = \"{}\"\n", c.key());
        }
        if let Some(c) = self.alpha_cutoff {
            *out += &format!("alpha_cutoff = {}\n", crate::material::float(c));
        }
    }
}

/// A named transform on a model, in its joint's space or the model's.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Locator {
    pub name: String,
    /// Names the game can group locators by; see docs/features/locators.md#locator.
    #[serde(default)]
    pub tags: Vec<String>,
    /// The first skin's joint, by node name; `None` is model space.
    #[serde(default)]
    pub joint: Option<String>,
    #[serde(default)]
    pub translation: [f32; 3],
    #[serde(default = "identity")]
    pub rotation: [f32; 4],
    #[serde(default = "unit")]
    pub scale: [f32; 3],
    /// An input-relative glTF model the 3D view shows at the locator; not compiled.
    #[serde(default)]
    pub preview: Option<String>,
    /// The `preview` model's locator put on this one; `None` is its origin.
    #[serde(default)]
    pub preview_locator: Option<String>,
    /// `#rrggbb`, the marker's color in the 3D view; not compiled.
    #[serde(default)]
    pub color: Option<String>,
}

fn identity() -> [f32; 4] {
    [0.0, 0.0, 0.0, 1.0]
}

fn unit() -> [f32; 3] {
    [1.0; 3]
}

impl Locator {
    /// At the model's origin, unrotated, scale 1.
    pub fn new(name: String) -> Self {
        Self {
            name,
            tags: Vec::new(),
            joint: None,
            translation: [0.0; 3],
            rotation: identity(),
            scale: unit(),
            preview: None,
            preview_locator: None,
            color: None,
        }
    }
}

/// Tags typed as `text`: split at commas, trimmed, without empty or repeated ones.
pub fn parse_tags(text: &str) -> Vec<String> {
    let mut tags: Vec<String> = Vec::new();
    for tag in text.split(',').map(str::trim) {
        if !tag.is_empty() && !tags.iter().any(|t| t == tag) {
            tags.push(tag.to_owned());
        }
    }
    tags
}

/// The RGB of a locator's `#rrggbb` color.
pub fn locator_color(text: &str) -> Option<[u8; 3]> {
    let hex = text.strip_prefix('#')?;
    if hex.len() != 6 || !hex.chars().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    let byte = |i: usize| u8::from_str_radix(&hex[i..i + 2], 16).ok();
    Some([byte(0)?, byte(2)?, byte(4)?])
}

/// `locator`, or `locator_<n>` with the smallest free `n` from 2.
pub fn free_locator_name(locators: &[Locator]) -> String {
    let taken = |name: &str| locators.iter().any(|l| l.name == name);
    std::iter::once("locator".to_owned())
        .chain((2..).map(|n| format!("locator_{n}")))
        .find(|name| !taken(name))
        .expect("a free name")
}

/// The tables read with serde.
#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct Tables {
    mesh: MeshPatch,
    materials: Materials,
    locators: Vec<Locator>,
}

/// `[materials]` of a glTF model's sidecar; paths relative to the model's folder.
#[derive(Debug, Default, Clone, PartialEq, Eq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Materials {
    /// For the triangle primitives without a material.
    pub none: Option<String>,
    /// By the model material's build name.
    pub replace: std::collections::BTreeMap<String, String>,
}

impl Materials {
    pub fn is_empty(&self) -> bool {
        self.none.is_none() && self.replace.is_empty()
    }

    /// The written form, see docs/spec/amod.md#written-form.
    fn to_toml(&self, out: &mut String) {
        if self.is_empty() {
            return;
        }
        out.push_str("\n[materials]\n");
        if let Some(none) = &self.none {
            *out += &format!("none = {}\n", toml::Value::from(none.as_str()));
        }
        if !self.replace.is_empty() {
            out.push_str("\n[materials.replace]\n");
            for (name, path) in &self.replace {
                *out += &format!(
                    "{} = {}\n",
                    toml_key(name),
                    toml::Value::from(path.as_str())
                );
            }
        }
    }
}

/// `name` as a TOML key: bare when it can be, else quoted.
fn toml_key(name: &str) -> String {
    let bare = !name.is_empty()
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-');
    if bare {
        name.to_owned()
    } else {
        toml::Value::from(name).to_string()
    }
}

impl Amod {
    pub fn is_empty(&self) -> bool {
        self.mipmaps.is_empty()
            && self.mesh.is_empty()
            && self.materials.is_empty()
            && self.properties.is_empty()
            && self.locators.is_empty()
            && self.shapes.is_empty()
            && self.regions.is_empty()
            && self.paths.is_empty()
            && self.colors.is_empty()
            && self.paints.is_empty()
            && self.events.is_empty()
            && self.modifiers.is_empty()
            && self.structs.is_empty()
            && self.values.is_empty()
    }

    pub fn parse(text: &str) -> Result<Self, String> {
        let mut table: toml::Table = text
            .parse()
            .map_err(|e: toml::de::Error| e.message().to_owned())?;
        let mipmaps = table
            .remove("mipmaps")
            .map(Mipmaps::parse)
            .transpose()?
            .unwrap_or_default();
        let modifiers = match table.remove("modifiers") {
            None => Vec::new(),
            Some(value) => noise::parse_modifiers(value)?,
        };
        let properties = table
            .remove("properties")
            .map(enrich::parse_properties)
            .transpose()?
            .unwrap_or_default();
        let shapes = table
            .remove("shapes")
            .map(enrich::parse_shapes)
            .transpose()?
            .unwrap_or_default();
        let regions = table
            .remove("regions")
            .map(enrich::parse_regions)
            .transpose()?
            .unwrap_or_default();
        let paths = table
            .remove("paths")
            .map(enrich::parse_paths)
            .transpose()?
            .unwrap_or_default();
        let colors = table
            .remove("colors")
            .map(enrich::parse_colors)
            .transpose()?
            .unwrap_or_default();
        let paints = table
            .remove("paints")
            .map(crate::texture_paint::parse)
            .transpose()?
            .unwrap_or_default();
        let events = table
            .remove("events")
            .map(enrich::parse_events)
            .transpose()?
            .unwrap_or_default();
        let structs = crate::structs::take_toml_attachments(&mut table, "structs")?;
        let values = crate::structs::take_toml_values(&mut table)?;
        let Tables {
            mesh,
            materials,
            locators,
        } = toml::Value::Table(table)
            .try_into()
            .map_err(|e: toml::de::Error| e.message().to_owned())?;
        for (i, locator) in locators.iter().enumerate() {
            if locator.name.is_empty() {
                return Err(format!("locator {}: empty name", i + 1));
            }
            if locators[..i].iter().any(|l| l.name == locator.name) {
                return Err(format!("locator {:?}: name used twice", locator.name));
            }
            for (k, tag) in locator.tags.iter().enumerate() {
                if tag.is_empty() || tag.contains(',') || locator.tags[..k].contains(tag) {
                    return Err(format!(
                        "locator {:?}: tag {tag:?} is empty, has a comma or is repeated",
                        locator.name
                    ));
                }
            }
            match (&locator.preview_locator, &locator.preview) {
                (Some(at), _) if at.is_empty() => {
                    return Err(format!("locator {:?}: empty preview_locator", locator.name));
                }
                (Some(_), None) => {
                    return Err(format!(
                        "locator {:?}: preview_locator without preview",
                        locator.name
                    ));
                }
                _ => {}
            }
            if let Some(color) = &locator.color
                && locator_color(color).is_none()
            {
                return Err(format!(
                    "locator {:?}: color {color:?} is not #rrggbb",
                    locator.name
                ));
            }
        }
        Ok(Self {
            mipmaps,
            mesh,
            materials,
            properties,
            locators,
            shapes,
            regions,
            paths,
            colors,
            paints,
            events,
            modifiers,
            structs,
            values,
        })
    }

    /// The written form, see docs/spec/amod.md#written-form.
    pub fn to_toml(&self) -> String {
        let mut out = String::new();
        if !self.mesh.is_empty() {
            out += "[mesh]\n";
            out += &self.mesh.to_toml();
        }
        self.materials.to_toml(&mut out);
        self.mipmaps.write_to(&mut out);
        enrich::write_properties("properties", &self.properties, &mut out);
        for locator in &self.locators {
            let floats = |values: &[f32]| {
                let items: Vec<String> = values.iter().map(|v| format!("{v:?}")).collect();
                format!("[{}]", items.join(", "))
            };
            out += "\n[[locators]]\n";
            out += &format!("name = {}\n", toml::Value::from(locator.name.as_str()));
            if !locator.tags.is_empty() {
                let tags: Vec<String> = locator
                    .tags
                    .iter()
                    .map(|t| toml::Value::from(t.as_str()).to_string())
                    .collect();
                out += &format!("tags = [{}]\n", tags.join(", "));
            }
            if let Some(joint) = &locator.joint {
                out += &format!("joint = {}\n", toml::Value::from(joint.as_str()));
            }
            out += &format!("translation = {}\n", floats(&locator.translation));
            out += &format!("rotation = {}\n", floats(&locator.rotation));
            out += &format!("scale = {}\n", floats(&locator.scale));
            if let Some(preview) = &locator.preview {
                out += &format!("preview = {}\n", toml::Value::from(preview.as_str()));
            }
            if let Some(at) = &locator.preview_locator {
                out += &format!("preview_locator = {}\n", toml::Value::from(at.as_str()));
            }
            if let Some(color) = &locator.color {
                out += &format!("color = {}\n", toml::Value::from(color.as_str()));
            }
        }
        enrich::write_shapes(&self.shapes, &mut out);
        enrich::write_regions(&self.regions, &mut out);
        enrich::write_paths(&self.paths, &mut out);
        enrich::write_colors(&self.colors, &mut out);
        crate::texture_paint::write(&self.paints, &mut out);
        enrich::write_events(&self.events, &mut out);
        noise::write_modifiers(&self.modifiers, &mut out);
        crate::structs::write_toml_attachments(&mut out, "structs", &self.structs);
        crate::structs::write_toml_values(&mut out, "values", &self.values);
        // Each table after a blank line, but not the first.
        out.trim_start_matches('\n').to_owned()
    }
}

/// `<file name>.amod` next to `file`.
pub fn path_for(file: &Path) -> PathBuf {
    let mut name = file.file_name().unwrap_or_default().to_os_string();
    name.push(".amod");
    file.with_file_name(name)
}

/// Whether `path` is a sidecar (`*.amod`).
pub fn is_sidecar(path: &Path) -> bool {
    path.extension().is_some_and(|ext| ext == "amod")
}

/// The sidecar of `file`, if it has one; errors name the sidecar.
pub fn read(file: &Path) -> Result<Option<Amod>, String> {
    let path = path_for(file);
    let name = path
        .file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned();
    match fs::read_to_string(&path) {
        Ok(text) => Amod::parse(&text)
            .map(Some)
            .map_err(|e| format!("{name}: {e}")),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(format!("{name}: {e}")),
    }
}

/// Writes the sidecar of `file`, or deletes it when `amod` holds nothing.
pub fn write(file: &Path, amod: &Amod) -> io::Result<()> {
    // Renamed texture paints take their files along; see
    // docs/features/texture-paint.md#texture-paint-tab.
    if let Ok(Some(old)) = read(file)
        && old.paints.len() == amod.paints.len()
    {
        for (before, after) in old.paints.iter().zip(&amod.paints) {
            let from = crate::texture_paint::file_for(file, &before.name);
            let to = crate::texture_paint::file_for(file, &after.name);
            if before.name != after.name && from.is_file() && !to.exists() {
                fs::rename(from, to)?;
            }
        }
    }
    let path = path_for(file);
    if amod.is_empty() {
        match fs::remove_file(&path) {
            Err(e) if e.kind() != io::ErrorKind::NotFound => Err(e),
            _ => Ok(()),
        }
    } else {
        fs::write(path, amod.to_toml())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mipmaps_round_trip() {
        let text = "[mipmaps]\nalpha_coverage = \"bilinear\"\nalpha_cutoff = 0.4\n";
        let amod = Amod::parse(text).unwrap();
        assert_eq!(
            amod.mipmaps.alpha_coverage,
            Some(crate::texture::AlphaCoverage::Bilinear)
        );
        assert_eq!(amod.mipmaps.alpha_cutoff, Some(0.4));
        assert!(!amod.is_empty());
        assert_eq!(amod.to_toml(), text);
        for (bad, problem) in [
            (
                "[mipmaps]\nalpha_coverage = \"box\"",
                "[mipmaps] alpha_coverage must be \"off\", \"texels\" or \"bilinear\"",
            ),
            (
                "[mipmaps]\nalpha_cutoff = 2",
                "[mipmaps] alpha_cutoff 2 is not between 0 and 1",
            ),
            (
                "[mipmaps]\nlevels = 2",
                "[mipmaps] has an unknown key levels",
            ),
        ] {
            assert_eq!(Amod::parse(bad).unwrap_err(), problem);
        }
        assert!(Amod::parse("[mipmaps]\n").unwrap().is_empty());
    }

    #[test]
    fn assigned_materials_round_trip() {
        let text = "[materials]\nnone = \"a.amat\"\n\n[materials.replace]\n\"My Mat\" = \"b.amat\"\nSteel = \"../c.amat\"\n";
        let amod = Amod::parse(text).unwrap();
        assert_eq!(amod.materials.none.as_deref(), Some("a.amat"));
        assert_eq!(amod.materials.replace["My Mat"], "b.amat");
        assert_eq!(amod.to_toml(), text);
        assert!(Amod::parse("[materials]\nother = 1\n").is_err());
    }

    #[test]
    fn written_form_round_trips() {
        let amod = Amod {
            mesh: MeshPatch {
                meshlet_max_vertices: Some(128),
                meshlet_max_triangles: Some(256),
                lod_ratios: Some(vec![0.5, 0.1]),
                ..Default::default()
            },
            ..Default::default()
        };
        let text = amod.to_toml();
        assert_eq!(
            text,
            "[mesh]\nmeshlet_max_vertices = 128\nmeshlet_max_triangles = 256\nlod_ratios = [0.5, 0.1]\n"
        );
        assert_eq!(Amod::parse(&text).unwrap(), amod);
        assert_eq!(Amod::parse("").unwrap(), Amod::default());
        assert!(Amod::parse("[mesh]\nmax = 1\n").is_err());
        assert!(Amod::parse("[sound]\n").is_err());

        // Modifiers, after the mesh table, in the .anoise form.
        let mut with_modifiers = amod.clone();
        with_modifiers
            .modifiers
            .push(Modifier::new(noise::ModifierKind::Invert));
        let text = with_modifiers.to_toml();
        assert!(text.ends_with("\n\n[[modifiers]]\ntype = \"invert\"\nenabled = true\n"));
        assert_eq!(Amod::parse(&text).unwrap(), with_modifiers);
        let only = Amod {
            modifiers: with_modifiers.modifiers.clone(),
            ..Default::default()
        };
        assert!(only.to_toml().starts_with("[[modifiers]]"));
        assert!(Amod::parse("[[modifiers]]\ntype = \"sharpen\"\n").is_err());
    }

    #[test]
    fn locators_round_trip() {
        let mut hand = Locator::new("hand \"r\"".into());
        hand.joint = Some("RightHand".into());
        hand.translation = [0.02, 0.08, 0.0];
        hand.rotation = [0.0, 0.0, 0.70710677, 0.70710677];
        let amod = Amod {
            mesh: MeshPatch {
                meshlet_max_vertices: Some(128),
                ..Default::default()
            },
            locators: vec![
                Locator {
                    preview: Some("weapons/sword.glb".into()),
                    preview_locator: Some("grip".into()),
                    ..hand
                },
                Locator::new("muzzle".into()),
            ],
            ..Default::default()
        };
        let text = amod.to_toml();
        assert!(text.contains(
            "\n\n[[locators]]\nname = 'hand \"r\"'\njoint = \"RightHand\"\ntranslation = [0.02, 0.08, 0.0]\nrotation = [0.0, 0.0, 0.70710677, 0.70710677]\nscale = [1.0, 1.0, 1.0]\npreview = \"weapons/sword.glb\"\npreview_locator = \"grip\"\n"
        ), "{text}");
        assert!(text.ends_with("\n\n[[locators]]\nname = \"muzzle\"\ntranslation = [0.0, 0.0, 0.0]\nrotation = [0.0, 0.0, 0.0, 1.0]\nscale = [1.0, 1.0, 1.0]\n"));
        assert_eq!(Amod::parse(&text).unwrap(), amod);

        // Defaults, and what is rejected.
        let only = Amod::parse("[[locators]]\nname = \"a\"\n").unwrap();
        assert_eq!(only.locators, [Locator::new("a".into())]);
        assert!(only.to_toml().starts_with("[[locators]]"));
        assert!(Amod::parse("[[locators]]\njoint = \"a\"\n").is_err());
        assert!(Amod::parse("[[locators]]\nname = \"\"\n").is_err());
        assert!(Amod::parse("[[locators]]\nname = \"a\"\n[[locators]]\nname = \"a\"\n").is_err());
        assert!(Amod::parse("[[locators]]\nname = \"a\"\nscale = [1.0]\n").is_err());
        assert!(Amod::parse("[[locators]]\nname = \"a\"\nkind = \"x\"\n").is_err());
        let colored = Amod::parse("[[locators]]\nname = \"a\"\ncolor = \"#22c55e\"\n").unwrap();
        assert_eq!(
            locator_color(colored.locators[0].color.as_deref().unwrap()),
            Some([0x22, 0xc5, 0x5e])
        );
        assert!(colored.to_toml().ends_with("color = \"#22c55e\"\n"));
        assert!(Amod::parse("[[locators]]\nname = \"a\"\ncolor = \"red\"\n").is_err());
        assert!(Amod::parse("[[locators]]\nname = \"a\"\npreview_locator = \"grip\"\n").is_err());
        assert!(
            Amod::parse(
                "[[locators]]\nname = \"a\"\npreview = \"s.glb\"\npreview_locator = \"\"\n"
            )
            .is_err()
        );

        // Tags: written after the name, typed with commas.
        let tagged = Amod {
            locators: vec![Locator {
                tags: vec!["weapon".into(), "left hand".into()],
                ..Locator::new("a".into())
            }],
            ..Default::default()
        };
        let text = tagged.to_toml();
        assert!(
            text.starts_with("[[locators]]\nname = \"a\"\ntags = [\"weapon\", \"left hand\"]\n"),
            "{text}"
        );
        assert_eq!(Amod::parse(&text).unwrap(), tagged);
        assert_eq!(
            parse_tags(" weapon, ,left hand,weapon,"),
            ["weapon", "left hand"]
        );
        assert!(Amod::parse("[[locators]]\nname = \"a\"\ntags = [\"\"]\n").is_err());
        assert!(Amod::parse("[[locators]]\nname = \"a\"\ntags = [\"a,b\"]\n").is_err());
        assert!(Amod::parse("[[locators]]\nname = \"a\"\ntags = [\"x\", \"x\"]\n").is_err());
    }

    #[test]
    fn enrichments_round_trip() {
        use crate::enrich::{PropValue, ShapeType};
        let text = r##"[properties]
"display name" = "Hero"
lives = 3
mass = 80.5
playable = true

[[shapes]]
name = "head"
kind = "hitbox"
type = "capsule"
joint = "Head"
translation = [0.0, 0.1, 0.0]
rotation = [0.0, 0.0, 0.0, 1.0]
radius = 0.1
height = 0.12
color = "#ef4444"

[shapes.properties]
damage = 2.0

[[shapes]]
name = "body"
type = "hull"

[[shapes]]
name = "floor"
type = "plane"
translation = [0.0, 0.0, 0.0]
rotation = [0.0, 0.0, 0.0, 1.0]
size = [2.0, 3.0]

[[shapes]]
name = "spawn"
type = "circle"
translation = [0.0, 0.0, 1.0]
rotation = [0.0, 0.0, 0.0, 1.0]
radius = 1.5

[[shapes]]
name = "pillar"
type = "cylinder"
translation = [1.0, 0.0, 0.0]
rotation = [0.0, 0.0, 0.0, 1.0]
radius = 0.25
height = 2.0

[[shapes]]
name = "sight"
kind = "vision"
type = "cone"
joint = "Head"
translation = [0.0, 0.0, 2.0]
rotation = [0.70710677, 0.0, 0.0, 0.70710677]
radius = 1.0
height = 4.0

[[regions]]
name = "armor"
tags = ["metal"]
color = "#3b82f6"
materials = ["Steel"]
submeshes = [[0, 2], [1, 0]]
triangles = [[0, 0, 120, 40], [0, 1, 0, 12]]

[[paths]]
name = "tail"
kind = "rope"
joint = "Spine"
points = [
    [0.0, 0.0, 0.0],
    [0.0, 0.1, -0.2],
]
closed = false
tension = 0.0
alpha = 0.5

[paths.properties]
stiffness = 0.8

[[paths]]
name = "patrol"
points = []
closed = true
tension = 0.25
alpha = 1.0
color = "#22c55e"

[[colors]]
name = "tint"
gltf = "COLOR_0"

[[colors]]
name = "height"
fill = "linear"
from = [0.0, 0.0, 0.0]
to = [0.0, 1.8, 0.0]
stops = [
    { at = 0.0, color = "#1e3a8a" },
    { at = 0.5, color = "#ffffff80" },
    { at = 1.0, color = "#fde68a" },
]
blend = { with = "tint", mode = "multiply", amount = 0.5 }

[[colors]]
name = "ramp"
fill = "radial"
from = [0.0, 1.0, 0.0]
to = [0.0, 2.0, 0.0]
stops = [
    { at = 0.0, color = "#000000" },
    { at = 1.0, color = "#ffffff" },
]
export = "texture"

[[colors]]
name = "flat"
fill = "solid"
color = "#ff000080"

[[events]]
animation = "Walk"
name = "footstep"
time = 0.25

[events.properties]
sound = "step_grass"
"##;
        let amod = Amod::parse(text).unwrap();
        assert_eq!(amod.properties["lives"], PropValue::Int(3));
        assert_eq!(
            amod.properties["display name"],
            PropValue::Text("Hero".into())
        );
        assert_eq!(
            amod.shapes[0].shape,
            ShapeType::Capsule {
                radius: 0.1,
                height: 0.12
            }
        );
        assert_eq!(amod.shapes[0].properties["damage"], PropValue::Float(2.0));
        assert_eq!(amod.shapes[1].shape, ShapeType::Hull);
        assert_eq!(amod.shapes[2].shape, ShapeType::Plane { size: [2.0, 3.0] });
        assert_eq!(amod.shapes[3].shape, ShapeType::Circle { radius: 1.5 });
        assert_eq!(
            amod.shapes[4].shape,
            ShapeType::Cylinder {
                radius: 0.25,
                height: 2.0
            }
        );
        assert_eq!(
            amod.shapes[5].shape,
            ShapeType::Cone {
                radius: 1.0,
                height: 4.0
            }
        );
        assert_eq!(amod.regions[0].triangles.len(), 52);
        assert!(amod.regions[0].submeshes.contains(&(1, 0)));
        assert_eq!(amod.paths[0].points[1], [0.0, 0.1, -0.2]);
        assert_eq!(amod.paths[0].properties["stiffness"], PropValue::Float(0.8));
        assert!(amod.paths[1].closed);
        assert_eq!(amod.colors[0].gltf, Some(0));
        assert_eq!(amod.colors[1].stops[1].color, [255, 255, 255, 0x80]);
        let blend = amod.colors[1].blend.as_ref().unwrap();
        assert_eq!((blend.with.as_str(), blend.amount), ("tint", 0.5));
        assert_eq!(blend.mode, crate::enrich::BlendMode::Multiply);
        assert_eq!(amod.colors[2].export, crate::enrich::ColorExport::Texture);
        assert_eq!(amod.colors[3].fill, crate::enrich::ColorFill::Solid);
        assert_eq!(amod.colors[3].color, [255, 0, 0, 0x80]);
        assert_eq!(amod.events[0].time, 0.25);
        assert_eq!(
            amod.events[0].properties["sound"],
            PropValue::Text("step_grass".into())
        );
        assert_eq!(amod.to_toml(), text);
        assert_eq!(Amod::parse(&amod.to_toml()).unwrap(), amod);

        for bad in [
            "[properties]\na = [1]\n",
            "[[shapes]]\nname = \"a\"\n",
            "[[shapes]]\nname = \"a\"\ntype = \"torus\"\n",
            "[[shapes]]\nname = \"a\"\ntype = \"plane\"\nsize = [1.0, 1.0, 1.0]\n",
            "[[shapes]]\nname = \"a\"\ntype = \"plane\"\nradius = 1.0\n",
            "[[shapes]]\nname = \"a\"\ntype = \"circle\"\nheight = 1.0\n",
            "[[shapes]]\nname = \"a\"\ntype = \"box\"\nsize = [1.0, 1.0]\n",
            "[[shapes]]\nname = \"a\"\ntype = \"cone\"\nsize = [1.0, 1.0, 1.0]\n",
            "[[shapes]]\nname = \"a\"\ntype = \"sphere\"\nsize = [1.0, 1.0, 1.0]\n",
            "[[shapes]]\nname = \"a\"\ntype = \"hull\"\ntranslation = [0.0, 0.0, 0.0]\n",
            "[[shapes]]\nname = \"a\"\ntype = \"box\"\nsize = [1.0, 0.0, 1.0]\n",
            "[[shapes]]\nname = \"a\"\ntype = \"box\"\nmass = 1\n",
            "[[regions]]\nname = \"a\"\n",
            "[[regions]]\nname = \"a\"\ncolor = \"#000000\"\ntriangles = [[0, 0, 1, 0]]\n",
            "[[regions]]\nname = \"a\"\ncolor = \"#000000\"\nsubmeshes = [[0]]\n",
            "[[paths]]\nname = \"a\"\ntension = 2.0\n",
            "[[paths]]\nname = \"a\"\npoints = [[0.0, 1.0]]\n",
            "[[paths]]\nname = \"a\"\nclosed = 1\n",
            "[[colors]]\nname = \"a\"\ngltf = \"COLOR_x\"\n",
            "[[colors]]\nname = \"a\"\ngltf = \"COLOR_01\"\n",
            "[[colors]]\nname = \"a\"\ngltf = \"COLOR_0\"\nfill = \"solid\"\n",
            "[[colors]]\nname = \"a\"\ngltf = \"COLOR_0\"\n\n[[colors]]\nname = \"b\"\ngltf = \"COLOR_0\"\n",
            "[[colors]]\nname = \"a\"\nblend = { mode = \"mix\" }\n",
            "[[events]]\nanimation = \"a\"\nname = \"\"\ntime = 0.0\n",
            "[[events]]\nanimation = \"a\"\nname = \"b\"\ntime = -1.0\n",
            "[[events]]\nanimation = \"a\"\nname = \"b\"\n",
            "[[colors]]\nname = \"a\"\nblend = { with = \"b\", mode = \"burn\" }\n",
            "[[colors]]\nname = \"a\"\nblend = { with = \"b\", amount = 2.0 }\n",
            "[[colors]]\nname = \"a\"\nfill = \"conic\"\n",
            "[[colors]]\nname = \"a\"\nexport = \"png\"\n",
            "[[colors]]\nname = \"a\"\ncolor = \"red\"\n",
            "[[colors]]\nname = \"a\"\nstops = [{ at = 0.0, color = \"#000000\" }]\n",
            "[[colors]]\nname = \"a\"\n\n[[colors]]\nname = \"a\"\n",
            "[[regions]]\nname = \"a\"\ncolor = \"#000000\"\nsubmeshes = [[0, 1], [0, 1]]\n",
        ] {
            assert!(Amod::parse(bad).is_err(), "{bad}");
        }
        let many: String = (0..33)
            .map(|i| format!("[[regions]]\nname = \"r{i}\"\ncolor = \"#000000\"\n"))
            .collect();
        assert!(Amod::parse(&many).unwrap_err().contains("at most 32"));
    }

    #[test]
    fn free_names_count_from_two() {
        assert_eq!(free_locator_name(&[]), "locator");
        let taken = [
            Locator::new("locator".into()),
            Locator::new("locator_2".into()),
        ];
        assert_eq!(free_locator_name(&taken), "locator_3");
    }

    #[test]
    fn sidecars_sit_next_to_their_file() {
        let dir = tempfile::tempdir().unwrap();
        let model = dir.path().join("Fox.glb");
        assert_eq!(path_for(&model), dir.path().join("Fox.glb.amod"));
        assert_eq!(read(&model).unwrap(), None);
        let mut amod = Amod::default();
        amod.mesh.meshlet_max_vertices = Some(32);
        write(&model, &amod).unwrap();
        assert_eq!(read(&model).unwrap(), Some(amod));
        write(&model, &Amod::default()).unwrap();
        assert!(!path_for(&model).exists());
        fs::write(path_for(&model), "nope").unwrap();
        assert!(read(&model).unwrap_err().starts_with("Fox.glb.amod: "));
    }
}
