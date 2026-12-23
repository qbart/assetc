//! The open source projects assetc is built with; see docs/features/gui.md#open-source.

/// A project: name, what assetc uses it for, license, site (without `https://`).
pub struct Project {
    pub name: &'static str,
    pub role: &'static str,
    pub license: &'static str,
    pub site: &'static str,
}

const fn project(
    name: &'static str,
    role: &'static str,
    license: &'static str,
    site: &'static str,
) -> Project {
    Project {
        name,
        role,
        license,
        site,
    }
}

pub const PROJECTS: [Project; 32] = [
    project("Lucide", "icons", "ISC", "lucide.dev"),
    project(
        "Ubuntu",
        "typeface",
        "Ubuntu Font Licence 1.0",
        "design.ubuntu.com/font",
    ),
    project(
        "Hack",
        "monospace typeface",
        "MIT",
        "sourcefoundry.org/hack",
    ),
    project(
        "Noto Emoji",
        "emoji",
        "SIL Open Font License 1.1",
        "fonts.google.com/noto",
    ),
    project(
        "Bevy",
        "application framework",
        "MIT or Apache-2.0",
        "bevy.org",
    ),
    project(
        "wgpu",
        "graphics; naga reads SPIR-V",
        "MIT or Apache-2.0",
        "wgpu.rs",
    ),
    project(
        "winit",
        "windowing",
        "Apache-2.0",
        "github.com/rust-windowing/winit",
    ),
    project(
        "egui",
        "user interface",
        "MIT or Apache-2.0",
        "github.com/emilk/egui",
    ),
    project(
        "bevy_egui",
        "egui integration",
        "MIT",
        "github.com/vladbat00/bevy_egui",
    ),
    project(
        "resvg",
        "drawing icons",
        "Apache-2.0 or MIT",
        "github.com/linebender/resvg",
    ),
    project(
        "gltf",
        "reading models",
        "MIT or Apache-2.0",
        "github.com/gltf-rs/gltf",
    ),
    project(
        "meshoptimizer",
        "meshlets, levels of detail",
        "MIT",
        "meshoptimizer.org",
    ),
    project(
        "meshopt-pure",
        "meshoptimizer in Rust",
        "MIT",
        "github.com/qbart/meshopt-pure",
    ),
    project(
        "Basis Universal",
        "BC encoders and decoders",
        "Apache-2.0",
        "github.com/BinomialLLC/basis_universal",
    ),
    project(
        "astc-encoder",
        "ASTC",
        "Apache-2.0",
        "github.com/ARM-software/astc-encoder",
    ),
    project(
        "imgio",
        "texture encoding and decoding",
        "Apache-2.0 AND MIT",
        "github.com/qbart/imgio",
    ),
    project("matma", "path curves", "MIT", "github.com/qbart/matma"),
    project(
        "image",
        "reading images",
        "MIT or Apache-2.0",
        "github.com/image-rs/image",
    ),
    project(
        "exr",
        "reading HDR images",
        "BSD-3-Clause",
        "github.com/johannesvollmer/exrs",
    ),
    project(
        "half",
        "half floats",
        "MIT or Apache-2.0",
        "github.com/starkat99/half-rs",
    ),
    project(
        "ttf-parser",
        "reading fonts",
        "MIT or Apache-2.0",
        "github.com/harfbuzz/ttf-parser",
    ),
    project(
        "ab_glyph",
        "font atlases",
        "Apache-2.0",
        "github.com/alexheretic/ab-glyph",
    ),
    project(
        "serde and toml",
        "settings and schema files",
        "MIT or Apache-2.0",
        "serde.rs",
    ),
    project(
        "globset",
        "path patterns",
        "Unlicense or MIT",
        "github.com/BurntSushi/ripgrep",
    ),
    project(
        "clap",
        "command line",
        "MIT or Apache-2.0",
        "github.com/clap-rs/clap",
    ),
    project(
        "base64",
        "embedded glTF data",
        "MIT or Apache-2.0",
        "github.com/marshallpierce/rust-base64",
    ),
    project(
        "webbrowser",
        "opening links",
        "MIT or Apache-2.0",
        "github.com/amodm/webbrowser-rs",
    ),
    project(
        "BLAKE3",
        "hashing in Bevy, pure Rust",
        "CC0-1.0 or Apache-2.0",
        "github.com/BLAKE3-team/BLAKE3",
    ),
    project(
        "ureq",
        "HTTP requests to AI services",
        "MIT or Apache-2.0",
        "github.com/algesten/ureq",
    ),
    project(
        "rustls",
        "TLS",
        "Apache-2.0 or ISC or MIT",
        "github.com/rustls/rustls",
    ),
    project(
        "graviola",
        "TLS cryptography, pure Rust",
        "Apache-2.0 or ISC or MIT-0",
        "github.com/ctz/graviola",
    ),
    project(
        "webpki-roots",
        "trusted certificates",
        "CDLA-Permissive-2.0",
        "github.com/rustls/webpki-roots",
    ),
];

#[cfg(test)]
mod tests {
    use super::*;

    /// Every dependency of the program and the compiler is credited, by itself or through the project it is
    /// part of.
    #[test]
    fn every_dependency_is_listed() {
        let dependencies = [
            include_str!("../Cargo.toml"),
            include_str!("../build/Cargo.toml"),
        ]
        .into_iter()
        .flat_map(|text| {
            let manifest: toml::Table = text.parse().unwrap();
            let names = manifest["dependencies"].as_table().unwrap().keys();
            names.cloned().collect::<Vec<_>>()
        });
        fn part_of(name: &str) -> &str {
            match name {
                "egui_extras" => "egui",
                "naga" => "wgpu",
                "rustls-graviola" => "graviola",
                "serde" | "serde_json" | "toml" | "toml_edit" => "serde and toml",
                other => other,
            }
        }
        for name in dependencies {
            // assetc's own crates, not open source it uses.
            if name.starts_with("assetc-") {
                continue;
            }
            let listed = part_of(&name);
            assert!(
                PROJECTS.iter().any(|p| p.name.eq_ignore_ascii_case(listed)),
                "{name} is not in the Open source list"
            );
        }
    }
}
