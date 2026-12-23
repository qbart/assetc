# Shapes

A **shape** is a simple volume on a glTF model, on one of its skeleton's
joints or in model space: a hitbox on the head that doubles the damage, a
physics collider, a ragdoll part, a trigger around a door. assetc does not
know what a shape means; its **kind** and **properties** tell the game.

For a physics body that follows the whole model, made of several convex
hulls, see [Colliders](colliders.md).

Shapes are an *enrichment* like [locators](locators.md): kept in the model's
[`.amod`](../spec/amod.md#shapes) sidecar, edited in the Inspector's
[Shapes tab](#shapes-tab) and in the [3D view](#3d-view), and compiled into
its [`.amesh.bin`](../spec/amesh.bin.md#shapes).

## Shape

| Field       | Meaning |
|-------------|---------|
| Name        | Non-empty, unique among the model's shapes. The game finds it by the FNV-1a-64 hash of the name. |
| Kind        | Free text the game groups shapes by (`hitbox`, `collider`, `ragdoll`, `trigger`, …); empty to start with. |
| Type        | **Box**, **Sphere**, **Capsule**, **Cylinder**, **Cone**, **Plane**, **Circle** or **Convex hull**. |
| Joint       | As a [locator's](locators.md#locator): the first skin's joint, by name; none is model space. |
| Position, Rotation | The shape's center and orientation in its parent's space (not for hulls). |
| Size        | Box: **Size** X, Y, Z (full extents along its axes). Sphere: **Radius**. Capsule: **Radius** and **Height**, the distance between the centers of its two half-spheres, along its Y axis. Cylinder: **Radius** and **Height**, its full length along its Y axis. Cone: **Radius** of its base and **Height**, its full length along its Y axis, the base at −Height / 2 and the apex at +Height / 2. Plane: **Size** X, Z, a flat rectangle in its XZ plane. Circle: **Radius**, a flat disc in its XZ plane. |
| Properties  | Key / value pairs, as the [model's](properties.md#property). |
| Color       | The color it is drawn in, for assetc only (not compiled). |

- **Convex hull**: the smallest convex volume around the model's vertices
  that belong to the shape's joint (the vertices whose largest skin weight is
  that joint's), in the joint's space at the bind pose; in model space,
  around all the model's vertices. It has no position, rotation or size: it
  follows the mesh, and is computed again when the model or the joint
  changes. Fewer than four vertices that are not all in one plane make no
  hull: the build fails for the model (`<file>.amod: shape "<name>": no
  hull`).
- **Plane** and **Circle** are flat: they have no thickness, and their
  normal is their +Y axis (what the game does with the side it points to,
  such as a one-sided trigger or a ground plane taken as unbounded, is up to
  it).
- Model space is the [locators'](locators.md#locator).

## Shapes tab

The Inspector's **Shapes** tab (`shapes`) is shown for a model in the Input
tree. It works like the [Locators tab](locators.md#locators-tab):

- **Add shape** (`plus` and text) adds a Box named `shape`, or `shape_<n>`,
  in model space at the origin, unrotated, its size a tenth of the model's
  largest extent on every axis, with no kind, properties or color, and
  unfolds it.
- One card per shape, an accordion like the locators' (one unfolded at a
  time; the unfolded one is the *chosen* shape). Header: the chevron,
  **Visible** (`eye` / `eye-off`, for the session), a dot in the shape's
  color (`TEXT_WEAK` without one), the name, and, unfolded only, **Delete**.
- Body:
  - **Gizmo** (Move / Rotate group, as the locators'; not for hulls).
  - **Name** (text; an empty or taken name gets the old one back), **Kind**
    (text), **Type** (dropdown `Box`, `Sphere`, `Capsule`, `Cylinder`,
    `Cone`, `Plane`, `Circle`, `Convex hull`; switching keeps the size values
    that apply and gives the others defaults: a tenth of the model's extent,
    half that for a radius. A radius is kept between the types that have one,
    a height between Capsule, Cylinder and Cone, and Size X and Z between Box
    and Plane).
  - **Color**: the locators' swatches.
  - **Joint**: as the locators' (choosing one puts the shape on it).
  - **Position**, **Rotation** (as the locators'), then by type: **Size**
    X, Y, Z (Box), **Size X** and **Size Z** (Plane), **Radius** (Sphere, Circle), or
    **Radius** and **Height** (Capsule, Cylinder, Cone) (drag fields, three
    decimals, at least 0.001). A hull shows instead a weak line `<n> points
    around <joint>` (or `around the model`).
  - **Properties**: the [property editor](properties.md#properties-tab).
- While an animation plays, Gizmo, Joint, Position, Rotation and the sizes
  are disabled, as for locators.
- Edits are saved like the locators'.

## 3D view

The model's preview draws its visible shapes as wireframes over the model
(on top of it, like locator markers), following their joints:

- **Box**: its 12 edges. **Sphere**: three circles, across its X, Y and Z
  axes (48 segments). **Capsule**: the circles where its half-spheres meet
  the cylinder (across Y), four lines along Y between them, and two
  half-circles over each end (in the XY and ZY planes). **Cylinder**: the
  circles of its two ends (across Y) and four lines along Y between them.
  **Cone**: the circle of its base (across Y) and four lines from it to the
  apex. **Plane**: its 4 edges. **Circle**: its circle. A plane and a circle
  also get their normal: a line from the center along +Y, a quarter of their
  width (the smaller of X and Z for a plane, the diameter for a circle).
  **Hull**: the edges of its faces.
- 1 px in the shape's color (`TEXT_WEAK` without one); the chosen shape
  2 px and brighter (its color mixed halfway to white).
- With the **Shapes** tab showing, the [gizmo](locators.md#3d-view) (and
  `W` / `E`) acts on the chosen shape instead of the chosen locator.
- Shapes are not picked by clicking them; choose them in the list.
- The toolbar's [Show](models.md#show) **Shapes** button hides them all.

## Build

A model's shapes are written to its `.amesh.bin` as the
[`SHAPES`, `SHAPEPTS` and `SHAPEPRP`](../spec/amesh.bin.md#shapes) chunks (none
without shapes), their names, kinds and text values in `STRINGS`. A joint is
its index in `SKELETON`; a hull's points are the hull's corners, in the
shape's parent space. A shape whose joint is not a named joint of the first
skin fails the build, like a locator's (`<file>.amod: shape "<name>": no
joint "<joint>"`).

## Inspector Info

- A model in the Input tree: a **Shapes** row after Properties: their
  count, or `none`.
- A compiled mesh: a **Shapes** row after Properties.
- The [Chunks view](models.md#chunks-view) shows `SHAPES`, `SHAPEPTS` and
  `SHAPEPRP`.

## Not yet

- Shapes from the glTF (Unreal's `UCX_` nodes) and from presets.
- Drawing shapes in the compiled mesh preview.
- Size handles in the 3D view.
