# assetc-build

The compiler of **[assetc](https://github.com/qbart/assetc)**, the asset compiler for games, as a library: it builds a project's `input` folder into its `output` folder and packs it, exactly as `assetc build` and `assetc pack` do, without the program. Use it from a game's `build.rs`, CI or your own tool, and get the same files, byte for byte.

It compiles textures (PNG, JPEG, TGA, OpenEXR, `.cube` LUTs) into BC or ASTC with their mipmaps, PBR and custom materials, glTF models with their animations and colliders, fonts, atlases, shaders, graphs, trees and typed game data, all described by the project's `assetc.toml`. Only what changed since the last build is compiled. There is no window, GPU, network or C code in it.

A game reads the result with the [`assetc`](https://crates.io/crates/assetc) crate, the SDK, which depends on none of this.

## Usage

```toml
[build-dependencies]
assetc-build = "0.12"
```

```rust,no_run
// build.rs, next to a project's assetc.toml
use assetc_build::Project;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let project = Project::open(env!("CARGO_MANIFEST_DIR"))?;
    // Run again when the input folder or the settings change.
    println!("cargo::rerun-if-changed={}", project.input_dir().unwrap().display());
    println!("cargo::rerun-if-changed=assetc.toml");

    let packed = project.pack()?; // or project.build()? for loose files
    for warning in &packed.outcome.warnings {
        println!("cargo::warning={warning}");
    }
    println!("cargo::rustc-env=ASSETS={}", packed.file.display());
    Ok(())
}
```

A source that does not compile makes `build` and `pack` fail with an error naming every such source. `project.with_target("mobile")?` builds a target of `assetc.toml` instead of the default.

Encoding textures is slow without optimizations. Let Cargo optimize build scripts and what they use:

```toml
[profile.dev.build-override]
opt-level = 3
```

The `assetc` program and a build script keep their own build caches, so give them different output folders (a target each).

## Contents

- **`Project`**: opens a project, builds it, packs it.
- **`build`**: the build itself, on any input and output folder and `Config`, with its `Outcome` and `Cache`.
- **`config`**: `assetc.toml`.
- **`manifest`**: `assetc.aman.bin`, the list of what was built.
- **`pack`**: `.pak` files: writing, reading, summarizing.

The other modules are the `assetc` program's: they are hidden from these docs and may change in any release. The formats are specified in [`docs/spec/`](https://github.com/qbart/assetc/tree/main/docs/spec), and this crate's page is [`docs/features/build-crate.md`](https://github.com/qbart/assetc/blob/main/docs/features/build-crate.md).

## License

Licensed under either of [Apache License, Version 2.0](LICENSE-APACHE) or [MIT license](LICENSE-MIT) at your option.
