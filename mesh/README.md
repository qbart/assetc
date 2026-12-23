# assetc-mesh

The mesh processing of **[assetc](https://github.com/qbart/assetc)**, the asset compiler, as a crate of its own, giving the same results assetc does. For now it holds **distance maps**: how far every spot of a posed model is from a point on it, measured as assetc's texture paints measure it, so a game can compute at run time what assetc bakes (a fire spreading over a tree from where it was hit, frost creeping from a contact point).

## What it holds

Module `distance`:

- **`measure`**: a field of distances from a point on the model, either
  - `Measure::Surface`: the shortest way over the mesh, the way an ant would walk it. Vertices at one position are one, so UV seams and hard edges do not stop it; parts that do not touch (leaf cards, separate meshes) are bridged by their shortest gaps, so nothing is unreachable; or
  - `Measure::Straight`: the direct distance through space.
- **`rasterize`**: that field as a `size` × `size` 8-bit channel over the model's UVs, `0` at the point and `255` at the range or beyond.
- **`Point`**, **`locate`**, **`barycentric`**: a point on the surface as a triangle and the place in it, so it stays on the surface however the model is posed.

Positions, UVs and indices are plain arrays (`[f32; 3]`, `[f32; 2]`, `usize`), so it fits any engine; vector math inside is [`matma`](https://crates.io/crates/matma). There are no file formats; the exact rules are in [`docs/features/texture-paint.md`](https://github.com/qbart/assetc/blob/main/docs/features/texture-paint.md#distance-map) and this crate's page is [`docs/features/mesh-crate.md`](https://github.com/qbart/assetc/blob/main/docs/features/mesh-crate.md).

## Usage

```toml
[dependencies]
assetc-mesh = "0.12"
```

```rust
use assetc_mesh::distance::{Measure, Part, measure, rasterize};

// Two unit squares side by side, as four triangles over the whole texture.
let positions = [
    [0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [2.0, 0.0, 0.0],
    [0.0, 1.0, 0.0], [1.0, 1.0, 0.0], [2.0, 1.0, 0.0],
];
let uvs = [[0.0, 1.0], [0.5, 1.0], [1.0, 1.0], [0.0, 0.0], [0.5, 0.0], [1.0, 0.0]];
let indices = [0, 1, 4, 0, 4, 3, 1, 2, 5, 1, 5, 4];
let parts = [Part { id: None, positions: &positions, indices: &indices, uvs: Some(&uvs) }];

// From the left bottom corner (in triangle 0 of part 0), along the surface.
let field = measure(&parts, [0.0, 0.0, 0.0], (0, 0), Measure::Surface);
assert!((field.farthest - 5f32.sqrt()).abs() < 0.01);

// As a 64 × 64 channel: 0 at the corner, 255 at the farthest spot.
let channel = rasterize(&parts, &field, 0.0, 64);
assert_eq!(channel.len(), 64 * 64);
```

## License

Licensed under either of [Apache License, Version 2.0](LICENSE-APACHE) or [MIT license](LICENSE-MIT) at your option.
