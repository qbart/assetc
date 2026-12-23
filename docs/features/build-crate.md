# Build crate

Everything assetc does to turn a project's `input` into its `output`, and
the `output` into a pack, is its own crate, **`assetc-build`**, so a game's
`build.rs`, CI or a tool [builds](build.md) and [packs](pack.md) without the
`assetc` program: the same files, byte for byte, with the same
[incremental builds](build.md#incremental-builds), errors and warnings.

## Crate

- Package `assetc-build`, library `assetc_build`
  (`use assetc_build::Project;`). It lives in `build/`, a member of the Cargo
  workspace, and is published to
  [crates.io](https://crates.io/crates/assetc-build).
- Packing is part of it, not a crate of its own: a pack is made from a build.
- Holds the compiler of every format, the build's plan and cache,
  [`assetc.toml`](../spec/assetc.toml.md), the [manifest](../spec/aman.bin.md)
  and the [pack](../spec/pak.md). It has no Bevy, egui, window, GPU or network
  in it, and nothing built from C.
- Depends on assetc's other crates except the [SDK](sdk.md)
  ([`assetc-id`](id-crate.md), [`assetc-colors`](colors.md),
  [`assetc-schema`](schema-crate.md), [`assetc-atlas`](atlas-crate.md),
  [`assetc-noise`](noise-crate.md), [`assetc-mips`](mips-crate.md),
  [`assetc-mesh`](mesh-crate.md), [`assetc-collider`](collider-crate.md),
  [`assetc-ibl`](ibl-crate.md)), and on `gltf`, `imgio`, `matma`,
  `meshopt-pure`, `naga`, `ab_glyph`, `ttf-parser`, `globset`, `base64`,
  `serde`, `serde_json`, `toml` and `toml_edit`.
- The program (`assetc-core`) builds, packs, plans and reads its config with
  it: what the crate holds is not also kept in the program. The program keeps
  the CLI, the GUI (editors, previews, Inspector), file operations and GenAI.
- The version is the workspace's, set in `build/Cargo.toml` with the others
  (see [Version](release.md#version)). A [build cache](build.md#build-cache)
  belongs to one program: a build script and `assetc` building into the same
  `output` in turn each compile everything again, so give them different
  outputs (a [target](cli.md#assetc-build)).
- Author Bartłomiej Wójtowicz; licensed `MIT OR Apache-2.0`
  (`build/LICENSE-MIT`, `build/LICENSE-APACHE`). Needs Rust 1.88 or newer
  (`rust-version`).
- `build/README.md` is both its crates.io page and the front page of its API
  docs; its example is compiled as a doctest.

```toml
[build-dependencies]
assetc-build = "0.12"
```

## Contents

`Project` is the way in:

| Method | Does |
|--------|------|
| `Project::open(dir)` | Loads the `assetc.toml` in `dir` or the nearest folder above it; none is an error (`Error::NoProject`) |
| `with_target(name)` | The project with [target](cli.md#assetc-build) `name` applied |
| `input_dir()`, `output_dir()` | Its folders |
| `build()` | Builds what changed, as `assetc build`: an `Outcome` (what was built, removed and up to date, and warnings). A source that fails is an error (`Error::Failed`, holding the `Outcome` with every failure) |
| `pack()` | Builds, then packs, as `assetc pack`: a `Packed` (the pack's path, its `Contents`, the build's `Outcome`). Checks `[pack]` before building; packs nothing when the build fails |

| Module | Holds |
|--------|-------|
| `build` | `run(input, output, config)` and `run_cached` (with a `Cache` kept in memory, or an empty one to compile everything), `Outcome` with its `summary()`, `Built`, `Failure`, `Cache`. Failed sources are in `Outcome::failures`, not an error |
| `config` | `assetc.toml`: `Config` and its tables, `load`, `parse`, `find`, `init` |
| `manifest` | `assetc.aman.bin`: `Entry`, `Kind`, `encode`, `decode` |
| `pack` | `.pak` files: `Settings`, `files` (what would be packed), `write`, `read`, `Contents`, `Entry`, `summary`, `stats` |

The crate root re-exports `Project`, `Packed`, `Error`, `Config`, `Outcome`
and `Cache`.

The other modules, one per format, are public only for the `assetc` program.
They are hidden from the API docs and may change in any release.

## Publishing

`make publish` publishes `assetc-build` after the crates it depends on; see
[Publishing](colors.md#publishing).
