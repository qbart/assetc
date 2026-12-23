# Deferred

Ideas checked and parked for later, with what is known so far.

## `.obj` models

Preview (and later compile) Wavefront OBJ files like glTF models (see
`docs/features/models.md`). Nothing in the dependency tree reads OBJ: it
needs a crate such as `tobj` or a small parser of our own (positions,
normals, UVs, faces; `.mtl` materials optional). The file tree already shows
`.obj` files with the `torus` icon.

## `assetc-pack` crate

Writing `.pak` files (see `docs/features/pack.md`) as a crate of its own, for
tools that bundle a build's output without the `assetc` program: `src/pack.rs`
and `src/manifest.rs`, about 850 lines. From the rest of the compiler they need
only the list of built files, the pack settings of `assetc.toml`, a glob
matcher and `inspect::format_size`. Do this one first.

## `assetc-build` crate

Compiling `input` into `output` (see `docs/features/build.md`) as a library,
so a game's `build.rs`, CI or a tool can build without the `assetc` program.
`src/build.rs` calls every format's compiler, so this is the whole compiler
without its CLI and GUI. It must not depend on Bevy or egui.

- Done: models are read without Bevy (see `docs/features/models.md`,
  Reading glTF).
- Bevy's math is left in `src/amesh.rs` and `src/aanim.rs` (posing and
  locators of the compiled mesh preview) and `src/texture_paint.rs` (the
  brush): move them to `matma`, or to the GUI's side.
- `Resource` is derived in `src/config.rs`, `src/assets.rs` and `src/tree.rs`,
  and `src/genai.rs` logs through Bevy: wrap the first in the GUI, use `log`
  or `tracing` for the second.
