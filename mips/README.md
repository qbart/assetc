# assetc-mips

The mip generation of **[assetc](https://github.com/qbart/assetc)**, the asset compiler, as a crate of its own: give it a texture's level 0 and get the same mip chain assetc builds, to the texel.

## What it holds

- **`mip_chain`** / **`downsample`**: box-filtered levels down to 1 × 1, each made from the one above. sRGB color is averaged in linear light (a black and white checker becomes `188`, not `128`); linear color and alpha are averaged as stored. Odd sizes fold the extra row or column into the last texel.
- **`keep_coverage`**: alpha coverage for alpha-tested cutouts (leaves, grass, fences). Every generated level's alpha is scaled so the same share of the texture passes the cutoff as on level 0, so cutouts neither thin out nor fill in at a distance. Two methods:
  - `Texels` counts the share on each level's texels.
  - `Bilinear` counts it on the level bilinearly upsampled to level 0's size, as the GPU draws it magnified (the method Guerrilla Games used for the vegetation of *Horizon Zero Dawn*). It is steadier for small levels.
- **`Gray16`**, **`mip_chain16`**: one 16-bit channel (height maps, heightfields), filtered in 16 bits.
- **`level_count`**: how many levels a full chain has.

Images are [`assetc-colors`](https://crates.io/crates/assetc-colors)' `Image` (RGBA8), re-exported with `ColorSpace`. There are no file formats; the exact rules are in [`docs/features/textures.md`](https://github.com/qbart/assetc/blob/main/docs/features/textures.md#mipmaps) and this crate's page is [`docs/features/mips-crate.md`](https://github.com/qbart/assetc/blob/main/docs/features/mips-crate.md).

## Usage

```toml
[dependencies]
assetc-mips = "0.10"
```

```rust
use assetc_mips::{ColorSpace, Coverage, CoverageMethod, Image, keep_coverage, mip_chain};

// A 64 px cutout: a quarter of it opaque, the rest transparent.
let base = Image::from_fn(64, 64, |x, y| {
    let a = if x % 4 == 0 && y % 4 == 0 { 255 } else { 0 };
    [40, 160, 30, a]
});
let mut levels = mip_chain(base, ColorSpace::Srgb);
assert_eq!(levels.len(), 7);

// Keep the share drawn at an alpha test of 0.5 on every level.
let coverage = Coverage { cutoff: 0.5, method: CoverageMethod::Bilinear };
assert!(keep_coverage(&mut levels, &[], coverage));
```

## License

Licensed under either of [Apache License, Version 2.0](LICENSE-APACHE) or [MIT license](LICENSE-MIT) at your option.
