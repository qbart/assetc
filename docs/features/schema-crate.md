# Schema crate

assetc's [schemas](schemas.md), [data files](instances.md) and
[attached structs](structs.md), the part that reads, checks, writes and
compiles `.aschema` and `.adata` files, is its own crate,
**`assetc-schema`**, so other programs (editors, tools, a game's own
pipeline) handle them exactly as assetc does: the same `a/1` dialect, the
same problems with the same messages, the same JSON written back, the same
`.aschema.bin` and `.adata.bin` bytes.

## Crate

- Package `assetc-schema`, library `assetc_schema`
  (`use assetc_schema::{Schema, DataFile};`). It lives in `schema/`, a
  member of the Cargo workspace, and is published to
  [crates.io](https://crates.io/crates/assetc-schema).
- Depends on [`assetc-id`](id-crate.md) (hashes and asset IDs),
  [`assetc-colors`](colors.md) (hex colors), `matma` (no default features:
  the Hermite segments of curves), `serde_json` (with
  `preserve_order`, so files keep their key order) and `toml` (attached
  structs in TOML files).
- Holds the text formats ([`.aschema`](../spec/aschema.md),
  [`.adata`](../spec/adata.md), attachments and values of
  [attached structs](../spec/astruct.md)) and their compiled forms
  ([`.aschema.bin`](../spec/aschema.bin.md),
  [`.adata.bin`](../spec/adata.bin.md), the struct chunks). It reads the
  files of a project folder where checking and compiling need them: the
  schema a data file names, the other data files of a schema (for refs), the
  input's asset files (for `asset<K>` values).
- Writes the [chunked container](../spec/chunks.md) with a writer of its
  own; reading built files is the [SDK](sdk.md)'s.
- The version is the workspace's, set in `schema/Cargo.toml` with the
  others (see [Version](release.md#version)).
- Author Bartłomiej Wójtowicz; licensed `MIT OR Apache-2.0`
  (`schema/LICENSE-MIT`, `schema/LICENSE-APACHE`). Needs Rust 1.88 or newer
  (`rust-version`).
- `schema/README.md` is both its crates.io page and the front page of its
  API docs; its example is compiled as a doctest.
- The compiler ([`assetc-build`](build-crate.md)) depends on it by path and reads, checks,
  writes and compiles every schema, data file and attached struct with it:
  what the crate holds is not also kept in the compiler. The compiler keeps
  the build (which files to compile, the cache), the Inspector and the
  Schema and Data editors, and the Chunks view's tables of the built files.
- The [SDK](sdk.md) does not depend on it; it reads `.aschema.bin`,
  `.adata.bin` and the struct chunks on its own.

```toml
[dependencies]
assetc-schema = "0.12"
```

## Contents

| Module | Holds |
|--------|-------|
| `aschema` | Schemas: `Schema` (`parse`, `to_json`, `check`, `encodes`, `type_index`, `rename_type`), `TypeDef`, `Body`, `Group`, `Field`, `Problem`; type expressions (`Ty`, `parse_type`, `PRIMITIVES`, `GENERICS`, `ASSET_KINDS`); values (`canonical`, `implicit_value`, `condition_holds`, curves and gradients); `DIALECT` (`a/1`) and `is_schema`. `asset_kind` and `asset_id` are `assetc-id`'s, re-exported. |
| `adata` | Data files: `DataFile` (`parse`, `to_json`, `check_with`, `free_id`), `Instance`, `DataProblem`; resolving an instance's values against its schema (`resolve`, `inherited`, `normalise`, `check_values`); the project around a file: `load_schema`, `schemas_in`, `project` and `others` (the instances refs can name, as `Target`s), `asset_files`, `is_data`. |
| `structs` | Attached structs: `Attachment`, `Values`, `Scope`, `Owner`, the scope numbers `ASSET`, `ITEM`, `EDGE`; their JSON and TOML forms (`parse_attachments`, `take_*`, `put_*`, `write_toml_*`, `from_toml`, `to_toml`); `load` (their schemas), `check` (their `Problem`s), `compile` and `finish` (their chunks). `schema_id` is `assetc-id`'s, re-exported. |
| `bin` | The compiled forms: `encode_schema(schema)` (an `.aschema.bin`), `encode_data(data, schema, file, others)` (an `.adata.bin`, every field resolved, refs into it or `others`), `encode_structs(scopes, schemas)` (the `STRUCTS`, `SVALUES`, `SREFS` and `SSTRINGS` chunks); the format names `ASCHEMA`, `ADATA` and versions `SCHEMA_VERSION` (1), `DATA_VERSION` (2). |

The crate root re-exports `Schema`, `DataFile` and `DIALECT`.

## Publishing

`make publish` publishes `assetc-schema` after `assetc-id` and
`assetc-colors` (which it depends on); see
[Publishing](colors.md#publishing).
