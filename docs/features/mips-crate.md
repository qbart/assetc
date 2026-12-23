# Mips crate

assetc's mip generation, the part that turns a texture's level 0 into its
smaller levels, is its own crate, **`assetc-mips`**, so other programs
(editors, tools, a game making or painting textures at run time) make
exactly the mip chains assetc builds: the same filter, the same rounding,
the same [alpha coverage](textures.md#alpha-coverage), the same
[16-bit](textures.md#16-bit-textures) levels.

## Crate

- Package `assetc-mips`, library `assetc_mips`
  (`use assetc_mips::{mip_chain, keep_coverage};`). It lives in `mips/`, a
  member of the Cargo workspace, and is published to
  [crates.io](https://crates.io/crates/assetc-mips).
- Depends only on [`assetc-colors`](colors.md): its `Image` and
  `ColorSpace`, re-exported.
- No file formats and no settings: no `.amipmap` text, no globs, no
  encoding. It works on plain images: level 0 in, the levels out. Reading
  and writing `.amipmap` files, levels from files, `[textures]` matching and
  encoding to GPU formats stay in the compiler.
- The version is the workspace's, set in `mips/Cargo.toml` with the
  others (see [Version](release.md#version)).
- Author Bartłomiej Wójtowicz; licensed `MIT OR Apache-2.0`
  (`mips/LICENSE-MIT`, `mips/LICENSE-APACHE`). Needs Rust 1.88 or newer
  (`rust-version`).
- `mips/README.md` is both its crates.io page and the front page of its
  API docs; its example is compiled as a doctest.
- The compiler ([`assetc-build`](build-crate.md)) depends on it by path and makes every mip
  chain of an image, a noise or an `.amipmap`'s generated levels with it,
  in the build, the Mipmaps tab and the Inspector: what the crate holds is
  not also kept in the compiler.
- The [SDK](sdk.md) does not depend on it; it reads the built
  `.atex.bin` files.

```toml
[dependencies]
assetc-mips = "0.11"
```

## Contents

| Item | Holds |
|------|-------|
| `Image`, `ColorSpace` | From `assetc-colors`, re-exported. |
| `level_count(width, height)` | Levels in a full chain down to 1 × 1: `floor(log2(max(width, height))) + 1`. |
| `downsample(image, color)` | The next smaller level, box filtered as [textures.md](textures.md#mipmaps) says: sRGB color averaged in linear light, linear color and alpha as stored, rounded to 8 bits. |
| `mip_chain(base, color)` | `base` and every smaller level down to 1 × 1, each from the one above. |
| `CoverageMethod` | `Texels` or `Bilinear`: how [alpha coverage](textures.md#alpha-coverage) is measured. |
| `Coverage` | `cutoff` (`0` to `1`) and `method`. |
| `keep_coverage(levels, fixed, coverage)` | Scales the alpha of every level after the first (but those marked in `fixed`, e.g. hand-made ones) so the share passing the cutoff stays level 0's; `false` when the texture is left as it is (cutoff 0, or no alpha below 255). |
| `Gray16` | One 16-bit channel (`width`, `height`, `values` row by row); `widened` from an 8-bit image's red (`v × 257`), `narrowed` to 8-bit gray for showing. |
| `downsample16`, `mip_chain16` | The same box filter on 16-bit values, rounded to the nearest 16-bit value (halves up). |

## Publishing

`make publish` publishes `assetc-mips` after `assetc-colors` (which it
depends on) and before the SDK; see [Publishing](colors.md#publishing).
