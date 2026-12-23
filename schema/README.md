# assetc-schema

The typed data of **[assetc](https://github.com/qbart/assetc)**, the asset compiler, as a crate of its own: `.aschema` schemas (struct and enum types), `.adata` data files (instances of those structs) and structs attached to other assets, read, checked, written back and compiled, exactly as assetc does. Use it to make or check game data in your own editor or tool, and get the same problems, the same JSON and the same `.aschema.bin` / `.adata.bin` bytes assetc builds.

## What it holds

- **`aschema`**: `Schema`, parsed from and written back to the `a/1` JSON dialect, with its types, fields, defaults, ranges and conditions; `check` lists its problems, `encodes` checks a value against a type.
- **`adata`**: `DataFile` and its instances; `check_with` lists their problems against the schema, the project's other instances (for refs) and the input's assets; `resolve` gives an instance every field, defaults and inherited values filled in. Helpers find a data file's schema and the rest of its project in a folder.
- **`structs`**: structs attached to assets (to an atlas, a model, a graph's nodes), in JSON and TOML files: their attachments, values, problems and chunks.
- **`bin`**: `encode_schema`, `encode_data` and `encode_structs`, the compiled forms the `assetc` SDK reads at run time.

Asset IDs and name hashes come from `assetc-id`, so they match the rest of a build. The formats are specified in [`docs/aschema.md`](https://github.com/qbart/assetc/blob/main/docs/aschema.md) and [`docs/spec/`](https://github.com/qbart/assetc/tree/main/docs/spec), and this crate's page is [`docs/features/schema-crate.md`](https://github.com/qbart/assetc/blob/main/docs/features/schema-crate.md).

## Usage

```toml
[dependencies]
assetc-schema = "0.12"
```

```rust
use assetc_schema::{DataFile, Schema, bin};

let schema = Schema::parse(r#"{ "$dialect": "a/1", "types": {
  "Weapon": { "kind": "struct", "fields": [
    { "name": "name", "type": "string" },
    { "name": "damage", "type": "i32", "default": 10, "min": 0 } ] } } }"#)?;
assert!(schema.check().is_empty());

let data = DataFile::parse(r#"{ "$dialect": "a/1", "$schema": "items.aschema", "instances": [
  { "$type": "Weapon", "$id": "sword", "name": "Sword" },
  { "$type": "Weapon", "$id": "club", "damage": -1 } ] }"#)?;
let problems = data.check_with(&schema, None, &[]);
assert_eq!(problems.len(), 1); // the club's damage is below its minimum
assert_eq!(problems[0].field.as_deref(), Some("damage"));

// What assetc writes to items.aschema.bin and weapons.adata.bin.
let types = bin::encode_schema(&schema);
let instances = bin::encode_data(&data, &schema, "weapons.adata", &[]);
assert_eq!(&types[..7], b"ASCHEMA");
assert_eq!(&instances[..5], b"ADATA");
# Ok::<(), String>(())
```

## License

Licensed under either of [Apache License, Version 2.0](LICENSE-APACHE) or [MIT license](LICENSE-MIT) at your option.
