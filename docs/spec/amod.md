# `.amod` sidecars

Per-file settings for one input file, kept next to it as
`<file name>.amod` (the full file name plus `.amod`, e.g. `Fox.glb.amod`
for `Fox.glb`). assetc reads them when it builds and inspects that file, and
writes them from the Inspector. An `.amod` file is not a source of its own
(the build counts it as skipped).

## Encoding

[TOML 1.1](https://toml.io/en/v1.1.0), UTF-8. Every table and key is
optional; an empty file means "no settings". Unknown tables or keys are
errors (the file it belongs to then fails to build, with
`<file>.amod: <problem>`).

## `[mipmaps]`

For images (`.png`, `.jpg`, `.jpeg`, `.tga`) built as textures; see
[`docs/features/mipmaps.md`](../features/mipmaps.md#alpha-coverage). How
the generated mip levels keep the image's alpha coverage:

| Key              | Type   | Default | Meaning |
|------------------|--------|---------|---------|
| `alpha_coverage` | string | a mask material's `alpha_coverage`, else `"off"` | `"off"`, `"texels"` or `"bilinear"`, see [`textures.md`](../features/textures.md#alpha-coverage); any other value is an error |
| `alpha_cutoff`   | float (an integer is taken as one) | a mask material's `alpha_cutoff`, else `0.5` | `0` to `1`; outside that is an error. Ignored with coverage off. |

It does not make the mip chain [custom](../features/mipmaps.md): the levels
are still generated. Written after `[mesh]` and `[materials]`, keys in this
order, `alpha_cutoff` as a float with a decimal point; an empty table is not
written.

## `[mesh]`

For glTF models (`*.gltf`, `*.glb`); see
[`docs/features/models.md`](../features/models.md#build).

Any key of [`assetc.toml`'s `[meshes]`](assetc.toml.md#meshes) except
`overrides`, with the same types and ranges (`meshlet_max_vertices`,
`meshlet_max_triangles`, `meshlet_cone_weight`, `lod_ratios`, `lod_error`,
`lod_error_step`, `lod_attempts`, `lod_sloppy_fallback`, `lod_uv_weight`,
`lod_normal_weight`, `lod_permissive`, `lod_lock_border`, `lod_regularize`,
`lod_prune`).

A key set here wins over [`assetc.toml`](assetc.toml.md#meshes) (its
defaults and `[[meshes.overrides]]`); a key left out keeps the project's
value.

## `[materials]`

For glTF models; see [`docs/features/models.md`](../features/models.md#assigned-materials).
Materials from the input that replace the model's own:

| Key       | Type   | Meaning |
|-----------|--------|---------|
| `none`    | string | an `.amat` for the triangle primitives that have no material |
| `replace` | table  | one key per model material, by its [build name](../features/models.md#names) (`Steel`, `material_2`): the `.amat` used instead |

Paths are relative to the model's folder, `/`-separated, and must name an
existing `.amat` file inside `input`. Both keys are optional; an empty
`[materials]` is not written.

## `[[locators]]`

For glTF models; see [`docs/features/locators.md`](../features/locators.md).
A list of locators, one table each:

| Key           | Type              | Default        | Meaning                                           |
|---------------|-------------------|----------------|---------------------------------------------------|
| `name`        | string            | (required)     | non-empty, unique among the file's locators       |
| `tags`        | array of strings  | `[]`           | each non-empty, without commas, at most once      |
| `joint`       | string            | (none)         | name of a joint of the model's first skin; left out: model space |
| `translation` | array of 3 floats | `[0, 0, 0]`    | in the parent's (joint's or model's) space        |
| `rotation`    | array of 4 floats | `[0, 0, 0, 1]` | quaternion `x y z w`, normalized when built; not all zero |
| `scale`       | array of 3 floats | `[1, 1, 1]`    | per axis                                          |
| `preview`     | string            | (none)         | input-relative path of a glTF model shown at the locator by the 3D view; not compiled |
| `preview_locator` | string        | (none)         | name of one of the `preview` model's locators put on this locator; left out: the model's origin; not compiled |
| `color`       | string            | (none)         | `#rrggbb`, the marker's color in the 3D view; not compiled |

An empty or repeated `name`, a missing one, a wrong array length, an empty,
repeated or comma-holding tag, a `color` that is not `#` and six hex digits,
an empty `preview_locator` or one without `preview`, or an unknown key is
an error. Whether the `preview` model has `preview_locator` is not checked
(the 3D view falls back to its origin). A locator named like one the model inherits (from
its file or a preset) replaces it, see
[Inherited locators](../features/locators.md#inherited-locators). Whether `joint` exists is checked when the model
builds.

## `[properties]`

For glTF models; see [`docs/features/properties.md`](../features/properties.md).
A table of the model's properties: each key is a property's key (any TOML
key; quote it when it is not a bare key), each value a boolean, an integer,
a float or a string (Bool, Int, Float, Text). Any other value (an array, a
table, a date) is an error.

## `[[shapes]]`

For glTF models; see [`docs/features/shapes.md`](../features/shapes.md).
One table per shape:

| Key           | Type              | Default        | Meaning |
|---------------|-------------------|----------------|---------|
| `name`        | string            | (required)     | non-empty, unique among the file's shapes |
| `kind`        | string            | `""`           | free text |
| `type`        | string            | (required)     | `box`, `sphere`, `capsule`, `cylinder`, `cone`, `plane`, `circle` or `hull` |
| `joint`       | string            | (none)         | as a locator's |
| `translation` | array of 3 floats | `[0, 0, 0]`    | not for `hull` |
| `rotation`    | array of 4 floats | `[0, 0, 0, 1]` | quaternion `x y z w`, not all zero; not for `hull` |
| `size`        | array of 3 floats | `[1, 1, 1]`    | `box`: X, Y, Z; each > 0 |
|               | array of 2 floats | `[1, 1]`       | `plane`: X, Z; each > 0 |
| `radius`      | float             | `0.5`          | `sphere`, `capsule`, `cylinder`, `cone` and `circle` only; > 0 |
| `height`      | float             | `1`            | `capsule`, `cylinder` and `cone` only; > 0 |
| `color`       | string            | (none)         | `#rrggbb`, not compiled |
| `properties`  | table             | (none)         | as [`[properties]`](#properties), written as a `[shapes.properties]` table after the shape's keys |

A key that does not apply to the shape's type is an error, like an unknown
key.

## `[[regions]]`

For glTF models; see [`docs/features/regions.md`](../features/regions.md).
One table per region, at most 32:

| Key         | Type                      | Default    | Meaning |
|-------------|---------------------------|------------|---------|
| `name`      | string                    | (required) | non-empty, unique among the file's regions |
| `tags`      | array of strings          | `[]`       | as a locator's |
| `color`     | string                    | (required) | `#rrggbb`, not compiled |
| `materials` | array of strings          | `[]`       | glTF material names, each at most once |
| `submeshes` | array of arrays of 2 integers | `[]`   | whole glTF primitives as `[mesh, primitive]`, each at most once |
| `triangles` | array of arrays of 4 integers | `[]`   | painted triangles as runs `[mesh, primitive, first, count]`: triangles `first` to `first + count − 1` of primitive `primitive` of glTF mesh `mesh`; `count` ≥ 1 |

assetc writes `submeshes` sorted by mesh and primitive, and `triangles`
sorted by mesh, primitive and triangle, with adjacent and overlapping runs
merged, four runs per line.

## `[[paths]]`

For glTF models; see [`docs/features/paths.md`](../features/paths.md).
One table per path:

| Key          | Type                         | Default    | Meaning |
|--------------|------------------------------|------------|---------|
| `name`       | string                       | (required) | non-empty, unique among the file's paths |
| `kind`       | string                       | `""`       | free text |
| `joint`      | string                       | (none)     | as a locator's |
| `points`     | array of arrays of 3 floats  | `[]`       | the control points, in the joint's (or model) space |
| `closed`     | boolean                      | `false`    | the curve loops back to the first point |
| `tension`    | float                        | `0`        | 0 to 1 |
| `alpha`      | float                        | `0.5`      | 0 to 1 |
| `color`      | string                       | (none)     | `#rrggbb`, not compiled |
| `properties` | table                        | (none)     | as [`[properties]`](#properties), written as a `[paths.properties]` table after the path's keys |

Fewer than 2 points (3 when closed) are allowed in the sidecar while
editing; the build fails for such a path.

## `[[colors]]`

For glTF models; see
[`docs/features/vertex-colors.md`](../features/vertex-colors.md). One table
per color set, in the order the sets are written (after the model's glTF
sets that are not listed, see [Order](../features/vertex-colors.md#order)).
A table with `gltf` is one of the model's glTF sets (to rename it or give it
a place); any other is an authored set.

| Key     | Type                     | Default    | Meaning |
|---------|--------------------------|------------|---------|
| `name`  | string                   | (required) | non-empty, unique among the file's color sets |
| `gltf`  | string                   | (none)     | `COLOR_<n>` (`n` without leading zeros): this entry is that glTF set; then only `name` may be given besides, and no two entries have the same `gltf` |
| `fill`  | string                   | `"linear"` | `"solid"`, `"linear"` or `"radial"` |
| `color` | string                   | `"#ffffff"` | solid: `#rrggbb` or `#rrggbbaa`, sRGB |
| `from`  | array of 3 floats        | `[0, 0, 0]` | linear and radial: start (linear) or center (radial), model space |
| `to`    | array of 3 floats        | `[0, 1, 0]` | linear and radial: end (linear) or a point on the edge (radial), model space |
| `stops` | array of tables          | black at 0 to white at 1 | linear and radial: at least two `{ at = <0–1>, color = "#rrggbb[aa]" }`, as in [`.agradient` files](agradient.md) |
| `export` | string                  | `"colors"` | linear and radial: `"colors"` (Color buffer), `"texture"` (Texture + UV buffer) or `"both"`, see [Export](../features/vertex-colors.md#export) |
| `blend` | inline table             | (none)     | authored sets: `{ with = "<set name>", mode = "<mode>", amount = <0–1> }`, see [Blending](../features/vertex-colors.md#blending); `mode` is `"mix"` (the default), `"multiply"`, `"screen"`, `"overlay"` or `"add"`; `amount` defaults to `1.0` |

Keys a fill does not use are ignored when read.

## `[[paints]]`

For glTF models; see
[`docs/features/texture-paint.md`](../features/texture-paint.md). One table
per paint; its texels are in the [`.apaint`](apaint.md) file
`<model file name>.<name>.apaint`.

| Key        | Type    | Default    | Meaning |
|------------|---------|------------|---------|
| `name`     | string  | (required) | non-empty, ASCII letters, digits, `_` and `-` only, unique among the file's paints |
| `mode`     | string  | `"color"`  | `"color"`, `"channels"`, `"weights"` or `"distance"` |
| `size`     | integer | `1024`     | width and height in texels: `256`, `512`, `1024`, `2048` or `4096` |
| `channels` | string  | `"rgba"`   | every mode but color: `"r"`, `"rg"`, `"rgb"` or `"rgba"`; ignored in color mode |
| `measure`  | string  | `"surface"` | distance mode: `"surface"` (along the surface) or `"straight"` (straight line) |
| `range`    | number  | `0`        | distance mode: the distance stored as 1, in the model's units, 0 or more; `0` is the farthest spot's |
| `points`   | array of tables | `[]` | distance mode: the point each channel is measured from, see below |

`measure`, `range` and `points` are read in every mode and used in distance
mode; assetc writes each only when it differs from its default.

Each table of `points`:

| Key        | Type                | Meaning |
|------------|---------------------|---------|
| `channel`  | string              | `"r"`, `"g"`, `"b"` or `"a"`; each at most once |
| `triangle` | array of 3 integers | `[mesh, primitive, triangle]`: the triangle of primitive `primitive` of glTF mesh `mesh` the point lies in, as in a region's `triangles` |
| `at`       | array of 2 numbers  | the weights of the triangle's second and third corner at the point (barycentric coordinates; the first corner's is the rest): each 0 or more, together at most 1 |
| `farthest` | number              | optional, 0 or more: the distance of the farthest spot from the point when the channel was last measured, in the model's units; written by assetc, read by the build for the mesh's [`PAINTS`](amesh.bin.md#texture-paints) range |

## `[[events]]`

For glTF models; see
[`docs/features/animation-events.md`](../features/animation-events.md).
One table per event:

| Key         | Type   | Default    | Meaning |
|-------------|--------|------------|---------|
| `animation` | string | (required) | the animation's name (`Animation <n>` for an unnamed one) |
| `name`      | string | (required) | non-empty; may repeat |
| `time`      | float  | (required) | seconds from the animation's start, at least 0 |
| `properties` | table | (none)     | as [`[properties]`](#properties), written as an `[events.properties]` table after the event's keys |

## `[[modifiers]]`

For images (`*.png`, `*.jpg`, `*.jpeg`, `*.tga`); see
[`docs/features/textures.md`](../features/textures.md#modifiers). A list of
modifiers, exactly as in an `.anoise` file: each table has `type`, `enabled`
and the modifier's parameters, see
[`docs/spec/anoise.md`](anoise.md#modifiers). They run in order on the image
whenever assetc loads it.

## Structs

[Attached structs](../features/structs.md) of the model:

- **`[[structs]]`**: one table per attachment, in order: `schema` (the
  schema's path relative to this file's folder, forward slashes) and `type`
  (the struct's name), both strings; any other key is an error.
- **`[values.<Type>]`**: the model's values of the attached struct `<Type>`,
  one key per field it sets, sparse and normalised as an
  [instance's](adata.md#written-form), each value in
  [TOML form](../features/structs.md#values-in-toml) (struct values and
  lists inline, `null` as `{ "$null" = true }`). A struct with nothing set
  has no table.

assetc writes the `[[structs]]` tables, then the `[values.<Type>]` tables in
attachment order (struct values inline), each after a blank line:

```toml
[[structs]]
schema = "game.aschema"
type = "Pickup"

[values.Pickup]
mass = 2.5
tags = ["loot", "rare"]
stats = { hp = 40, armor = 2 }
```

## Written form

assetc writes the `[mesh]` keys that are set, in the order listed, then
`[materials]` (`none` when set, then `[materials.replace]` sorted by name)
when either is set, then `[mipmaps]` (`alpha_coverage`, `alpha_cutoff`,
each when set) when either is, then
`[properties]` (sorted by key) when there are any, then each
locator as a `[[locators]]` table (`name`, `tags` when there are any,
`joint` when set, `translation`,
`rotation`, `scale`, always all three, floats in Rust's shortest form,
`preview`, `preview_locator` and `color` when set), then each shape as a `[[shapes]]` table
(`name`, `kind` when not empty, `type`, `joint` when set, `translation`,
`rotation` and the sizes of its type, `color` when set, then its
`[shapes.properties]` when it has any), then each region as a `[[regions]]`
table (`name`, `tags` when there are any, `color`, `materials`,
`submeshes` and `triangles` when there are any), then each path as a
`[[paths]]` table (`name`, `kind` when not empty, `joint` when set,
`points`, one point per line, `closed`, `tension`, `alpha`, `color` when
set, then its `[paths.properties]` when it has any), then each color set
as a `[[colors]]` table (`name`, then `gltf` for a glTF set; for an
authored one `fill`, then `color` for a solid set or `from`, `to` and
`stops`, one stop per line, ordered by `at`, for a gradient, then `export`
when not `"colors"`, then `blend` when set, with all three keys), then each event as an `[[events]]` table
(`animation`, `name`, `time`, then its `[events.properties]` when it has
any), then each modifier as a `[[modifiers]]` table (`type`, `enabled`, then every
parameter, as `.anoise` files write them), then the [structs](#structs),
each table preceded by a blank line except the first:

```toml
[mesh]
meshlet_max_vertices = 128
meshlet_max_triangles = 256

[materials]
none = "../materials/plastic.amat"

[materials.replace]
Steel = "../materials/steel.amat"

[properties]
mass = 80.0
playable = true

[[locators]]
name = "hand_r.weapon"
joint = "RightHand"
translation = [0.02, 0.08, 0.0]
rotation = [0.0, 0.0, 0.70710677, 0.70710677]
scale = [1.0, 1.0, 1.0]

[[shapes]]
name = "head"
kind = "hitbox"
type = "capsule"
joint = "Head"
translation = [0.0, 0.1, 0.0]
rotation = [0.0, 0.0, 0.0, 1.0]
radius = 0.1
height = 0.12

[shapes.properties]
damage = 2.0

[[regions]]
name = "armor"
tags = ["metal"]
color = "#3b82f6"
materials = ["Steel"]
submeshes = [[1, 0]]
triangles = [[0, 0, 120, 40], [0, 1, 0, 12]]

[[paths]]
name = "tail"
kind = "rope"
joint = "Spine"
points = [
    [0.0, 0.0, 0.0],
    [0.0, 0.1, -0.2],
    [0.0, 0.05, -0.4],
]
closed = false
tension = 0.0
alpha = 0.5

[paths.properties]
stiffness = 0.8

[[colors]]
name = "tint"
gltf = "COLOR_0"

[[colors]]
name = "height"
fill = "linear"
from = [0.0, 0.0, 0.0]
to = [0.0, 1.8, 0.0]
stops = [
    { at = 0.0, color = "#1e3a8a" },
    { at = 1.0, color = "#fde68a" },
]
blend = { with = "tint", mode = "multiply", amount = 1.0 }

[[paints]]
name = "wear"
mode = "channels"
size = 1024
channels = "rg"

[[events]]
animation = "Walk"
name = "footstep"
time = 0.25

[events.properties]
sound = "step_grass"

[[modifiers]]
type = "levels"
enabled = true
black = 0.1
white = 0.9
gamma = 1.0
```

When nothing is left to write, assetc deletes the file instead.
