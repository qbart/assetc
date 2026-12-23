//! The asset IDs of [assetc](https://github.com/qbart/assetc): FNV-1a 64 and the rules that
//! turn an input path into the ID of its built output; see docs/features/build.md#asset-ids
//! and docs/features/id-crate.md.
#![doc = include_str!("../README.md")]

const OFFSET: u64 = 0xcbf2_9ce4_8422_2325;
const PRIME: u64 = 0x0000_0100_0000_01b3;

/// FNV-1a 64 of `bytes`: the hash behind every asset ID and name hash.
pub fn fnv1a64(bytes: &[u8]) -> u64 {
    bytes
        .iter()
        .fold(OFFSET, |hash, &b| (hash ^ u64::from(b)).wrapping_mul(PRIME))
}

/// An input-relative path without its final extension (`textures/Grass.png` →
/// `textures/Grass`). Only the file name's extension is removed, and a name starting with
/// its only dot (`.hidden`) has none.
pub fn asset_path(source: &str) -> &str {
    let name_start = source.rfind('/').map_or(0, |i| i + 1);
    match source[name_start..].rfind('.') {
        Some(dot) if dot > 0 => &source[..name_start + dot],
        _ => source,
    }
}

/// The asset kind of an input path, by its extension (case ignored); `None` for files the
/// build does not make an asset of.
pub fn asset_kind(source: &str) -> Option<&'static str> {
    let ext = source.rsplit_once('.')?.1.to_ascii_lowercase();
    Some(match ext.as_str() {
        "png" | "jpg" | "jpeg" | "tga" => "texture",
        "anoise" => "noise",
        "agradient" => "gradient",
        "apalette" => "palette",
        "gltf" | "glb" => "model",
        "ttf" | "otf" => "font",
        "cube" => "lut",
        "exr" => "hdr",
        "atlas" => "atlas",
        "amat" | "acmat" => "material",
        "agraph" => "graph",
        "atree" => "tree",
        "adata" => "data",
        _ => return None,
    })
}

/// The ID the build gives an input file's main output; `0` for the empty path.
pub fn asset_id(source: &str) -> u64 {
    if source.is_empty() {
        return 0;
    }
    let path = asset_path(source);
    let output = match asset_kind(source) {
        Some("material") => format!("{source}.bin"),
        Some("model") => format!("{path}.amesh.bin"),
        Some("font") => format!("{path}.afont.bin"),
        Some("atlas") => format!("{path}.aatlas.bin"),
        Some("graph") => format!("{path}.agraph.bin"),
        Some("tree") => format!("{path}.atree.bin"),
        Some("data") => format!("{path}.adata.bin"),
        _ => path.to_owned(),
    };
    fnv1a64(output.as_bytes())
}

/// The ID of a schema's `.aschema.bin`, from the schema's input-relative path.
pub fn schema_id(source: &str) -> u64 {
    fnv1a64(format!("{}.aschema.bin", asset_path(source)).as_bytes())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reference_vectors() {
        assert_eq!(fnv1a64(b""), 0xcbf2_9ce4_8422_2325);
        assert_eq!(fnv1a64(b"a"), 0xaf63_dc4c_8601_ec8c);
        assert_eq!(fnv1a64(b"foobar"), 0x8594_4171_f739_67e8);
    }

    #[test]
    fn paths_lose_only_the_file_extension() {
        assert_eq!(asset_path("textures/Grass.png"), "textures/Grass");
        assert_eq!(asset_path("a.b/c.d.png"), "a.b/c.d");
        assert_eq!(asset_path("a.b/c"), "a.b/c");
        assert_eq!(asset_path(".hidden"), ".hidden");
        assert_eq!(asset_path("logo"), "logo");
    }

    #[test]
    fn ids_name_the_main_output() {
        assert_eq!(asset_id("textures/grass.PNG"), fnv1a64(b"textures/grass"));
        assert_eq!(asset_id("Fox.glb"), fnv1a64(b"Fox.amesh.bin"));
        assert_eq!(
            asset_id("brick/brick.amat"),
            fnv1a64(b"brick/brick.amat.bin")
        );
        assert_eq!(asset_id("ui/icons.atlas"), fnv1a64(b"ui/icons.aatlas.bin"));
        assert_eq!(
            asset_id("enemies/goblins.adata"),
            fnv1a64(b"enemies/goblins.adata.bin")
        );
        assert_eq!(asset_id("notes.txt"), fnv1a64(b"notes"));
        assert_eq!(asset_id(""), 0);
        assert_eq!(asset_kind("Fox.GLB"), Some("model"));
        assert_eq!(asset_kind("README"), None);
        assert_eq!(
            schema_id("game/items.aschema"),
            fnv1a64(b"game/items.aschema.bin")
        );
    }
}
