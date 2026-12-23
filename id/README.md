# assetc-id

The asset IDs of **[assetc](https://github.com/qbart/assetc)**, the asset compiler, as a crate of its own: the hash every asset ID and name hash is made with, and the rules that turn an input path into the ID of what assetc builds from it. The compiler, `assetc-schema` and the `assetc` SDK all use it, so an ID computed in your editor, tool or game is the one in the built files.

## What it holds

- **`fnv1a64`**: FNV-1a 64 (offset basis `0xcbf29ce484222325`, prime `0x100000001b3`), byte by byte. Not a cryptographic hash: fast and stable, for names, not secrets.
- **`asset_path`**: an input-relative path without its final extension, what a plain asset's ID hashes (`textures/Grass.png` → `textures/Grass`).
- **`asset_kind`**: the kind of an input file by its extension (`texture`, `model`, `material`, `data`, …).
- **`asset_id`**: the ID of an input file's main output, as assetc's `asset<K>` values store it (`Fox.glb` → the ID of `Fox.amesh.bin`).
- **`schema_id`**: the ID of a schema's `.aschema.bin`.

It depends on nothing but `std`. The rules are in [`docs/features/build.md#asset-ids`](https://github.com/qbart/assetc/blob/main/docs/features/build.md#asset-ids) and this crate's page is [`docs/features/id-crate.md`](https://github.com/qbart/assetc/blob/main/docs/features/id-crate.md).

## Usage

```toml
[dependencies]
assetc-id = "0.11"
```

```rust
use assetc_id::{asset_id, asset_kind, asset_path, fnv1a64};

// A texture's ID is its path without the extension, hashed.
assert_eq!(asset_path("textures/Grass.png"), "textures/Grass");
assert_eq!(asset_id("textures/Grass.png"), fnv1a64(b"textures/Grass"));

// A model's main output is its mesh.
assert_eq!(asset_kind("Fox.glb"), Some("model"));
assert_eq!(asset_id("Fox.glb"), fnv1a64(b"Fox.amesh.bin"));

// No path, no asset.
assert_eq!(asset_id(""), 0);
```

## License

Licensed under either of [Apache License, Version 2.0](LICENSE-APACHE) or [MIT license](LICENSE-MIT) at your option.
