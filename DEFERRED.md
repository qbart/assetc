# Deferred

Ideas checked and parked for later, with what is known so far.

## `.obj` models

Preview (and later compile) Wavefront OBJ files like glTF models (see
`docs/features/models.md`). Nothing in the dependency tree reads OBJ: it
needs a crate such as `tobj` or a small parser of our own (positions,
normals, UVs, faces; `.mtl` materials optional). The file tree already shows
`.obj` files with the `torus` icon.

## `assetc-build` crate

Compiling `input` into `output` (see `docs/features/build.md`) and bundling
the output into a `.pak` file (see `docs/features/pack.md`) as a library, so a
game's `build.rs`, CI or a tool can do both without the `assetc` program.
Packing is part of this crate, not one of its own. `src/build.rs` calls every
format's compiler, so this is the whole compiler without its CLI and GUI. It
must not depend on Bevy or egui.

- Done: models are read without Bevy (see `docs/features/models.md`,
  Reading glTF).
- Packing (`src/pack.rs`, `src/manifest.rs`) has no Bevy in it and moves as it
  is.
- Bevy's math is left in `src/amesh.rs` and `src/aanim.rs` (posing and
  locators of the compiled mesh preview) and `src/texture_paint.rs` (the
  brush): move them to `matma`, or to the GUI's side.
- `Resource` is derived in `src/config.rs`, `src/assets.rs` and `src/tree.rs`,
  and `src/genai.rs` logs through Bevy: wrap the first in the GUI, use `log`
  or `tracing` for the second.
