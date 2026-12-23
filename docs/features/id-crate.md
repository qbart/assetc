# ID crate

assetc's IDs, the FNV-1a-64 hash behind every [asset ID](build.md#asset-ids)
and name hash and the rules that turn an input path into the ID of what the
build makes of it, are their own crate, **`assetc-id`**, so the compiler,
the [schema crate](schema-crate.md), the [SDK](sdk.md) and other programs
(editors, tools, a game naming assets in code) compute IDs from one place
and always agree.

FNV-1a is not a cryptographic hash: it is fast and stable, not secure. IDs
are names, not secrets or checksums.

## Crate

- Package `assetc-id`, library `assetc_id`
  (`use assetc_id::{fnv1a64, asset_id};`). It lives in `id/`, a member of
  the Cargo workspace, and is published to
  [crates.io](https://crates.io/crates/assetc-id).
- Lightweight: it depends on **nothing but `std`**.
- The version is the workspace's, set in `id/Cargo.toml` with the others
  (see [Version](release.md#version)).
- Author Bartłomiej Wójtowicz; licensed `MIT OR Apache-2.0`
  (`id/LICENSE-MIT`, `id/LICENSE-APACHE`). Needs Rust 1.88 or newer
  (`rust-version`).
- `id/README.md` is both its crates.io page and the front page of its API
  docs; its example is compiled as a doctest.
- The compiler ([`assetc-build`](build-crate.md)), [`assetc-schema`](schema-crate.md) and the
  SDK depend on it by path; none of them keeps a hash of its own. The SDK
  re-exports `fnv1a64` as `assetc::hash::fnv1a64`.

```toml
[dependencies]
assetc-id = "0.11"
```

## Contents

| Item | Holds |
|------|-------|
| `fnv1a64(bytes)` | FNV-1a 64: offset basis `0xcbf29ce484222325`, prime `0x100000001b3`, byte by byte. `fnv1a64(b"")` is the offset basis. |
| `asset_path(source)` | An input-relative path with its final extension removed (`textures/Grass.png` → `textures/Grass`); a path with none is returned as it is. |
| `asset_kind(source)` | The asset kind of an input path, by its extension, case ignored: `texture` (`png`, `jpg`, `jpeg`, `tga`), `noise` (`anoise`), `gradient` (`agradient`), `palette` (`apalette`), `model` (`gltf`, `glb`), `font` (`ttf`, `otf`), `lut` (`cube`), `hdr` (`exr`), `atlas` (`atlas`), `material` (`amat`, `acmat`), `graph` (`agraph`), `tree` (`atree`), `data` (`adata`); `None` for others. |
| `asset_id(source)` | The ID the build gives an input file's main output, as [`asset<K>`](../aschema.md#asset-references) values compile: FNV-1a-64 of the asset path for most kinds; of `<source>.bin` for a material; of `<asset path>.amesh.bin`, `.afont.bin`, `.aatlas.bin`, `.agraph.bin`, `.atree.bin` or `.adata.bin` for a model, font, atlas, graph, tree or data file. `0` for the empty path. |
| `schema_id(source)` | The ID of a schema's `.aschema.bin`: FNV-1a-64 of `<asset path>.aschema.bin`. |

IDs hash the path's UTF-8 bytes as given: `/`-separated and relative to
`input`, case kept, as [Asset IDs](build.md#asset-ids) describes.

## Publishing

`make publish` publishes `assetc-id` first, before every crate that depends
on it; see [Publishing](colors.md#publishing).
