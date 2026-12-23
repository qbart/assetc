# Mesh crate

assetc's mesh processing that other programs can use as it is, is its own
crate, **`assetc-mesh`**, so editors, tools and games get the same results
assetc does. For now it holds the [distance maps](texture-paint.md#distance-map)
of texture paints: how far every spot of a model is from a point on it,
along the surface or in a straight line, measured and rasterized into a
texture channel exactly as the Texture paint tab does. A game can measure
at run time what assetc bakes: a fire spreading over a tree from where it
was hit, frost creeping from a contact point.

## Crate

- Package `assetc-mesh`, library `assetc_mesh`
  (`use assetc_mesh::distance::{measure, Measure, Part};`). It lives in
  `mesh/`, a member of the Cargo workspace, and is published to
  [crates.io](https://crates.io/crates/assetc-mesh).
- Depends only on [`matma`](https://crates.io/crates/matma) for vector math
  inside; the API takes and gives plain arrays (`[f32; 3]` positions,
  `[f32; 2]` UVs, `usize` triangle-list indices), so it fits any engine.
- No file formats: no glTF, no `.apaint`. Reading models and posing them,
  the Texture paint tab and saving paints stay in the compiler.
- The version is the workspace's, set in `mesh/Cargo.toml` with the others
  (see [Version](release.md#version)).
- Author Bartłomiej Wójtowicz; licensed `MIT OR Apache-2.0`
  (`mesh/LICENSE-MIT`, `mesh/LICENSE-APACHE`). Needs Rust 1.88 or newer
  (`rust-version`).
- `mesh/README.md` is both its crates.io page and the front page of its API
  docs; its example is compiled as a doctest.
- The compiler ([`assetc-build`](build-crate.md)) depends on it by path and fills every
  distance map with it: what the crate holds is not also kept in the
  compiler.
- The [SDK](sdk.md) does not depend on it.

```toml
[dependencies]
assetc-mesh = "0.12"
```

## Contents

Module `distance`, the rules of [Measure](texture-paint.md#measure):

| Item | Holds |
|------|-------|
| `Measure` | `Surface` (the shortest way over the mesh, the default) or `Straight` (through space); `ALL`, `key` (`surface`, `straight`, as `.apaint` files write it), `name` (`Along the surface`, `Straight line`). |
| `Part` | One primitive of a model as posed: `id` (an optional `(mesh, primitive)` pair that `Point`s name), `positions` (`&[[f32; 3]]`), `indices` (a triangle list into them) and `uvs` (`Option<&[[f32; 2]]>`, needed only to rasterize). |
| `Point` | A point on the surface that stays on it however the model is posed: `mesh`, `primitive`, `triangle` (its index in the primitive) and `at` (the weights of the triangle's second and third corner). |
| `locate(parts, point)` | The part, the triangle and the position of a `Point`; `None` when no part or triangle matches. |
| `measure(parts, origin, home, measure)` | A `Field`: the distances of every part from `origin`, a point in triangle `home.1` of part `home.0`. Along the surface, vertices at one position are one, points along the edges refine the way, and parts that do not touch are bridged by their shortest gaps (Borůvka, through a grid). `Field::farthest` is the largest distance of a vertex. |
| `rasterize(parts, field, range, size)` | A `size` × `size` channel of the field over the parts' UVs: `round(min(distance / range, 1) × 255)` per texel, `range` 0 or less meaning `farthest`; texels no triangle covers are 0, texels within one texel outside a triangle count as its own, and of overlapping triangles the nearest wins. |
| `barycentric(p, triangle)` | The barycentric coordinates of a point in a triangle's plane, to make a `Point` from a ray hit. |

## Publishing

`make publish` publishes `assetc-mesh` with the crates that depend on
nothing of assetc's, before the SDK; see [Publishing](colors.md#publishing).
