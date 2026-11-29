# Canvas

The center pane previews the selected file (see
[`inspector.md`](inspector.md#selection) for selection), so a source can be
looked at before the build transforms it and compared with what the build
produced.

## View bar

A 32 px bar across the top of the canvas (`BG_PANEL`, 1 px `STROKE` line at
its bottom), always shown. It is as tall as the left sidebar's tab strip, so
their bottom lines align:

```
View  [ 2D | 3D ]
```

- `View` in `TEXT_WEAK`, 13 px, 12 px from the left edge, then a segmented
  group of text buttons (13 px text, 10 px horizontal padding, 24 px tall,
  `BG_BAR` fill, 4 px rounded corners).
- The active mode is filled with `ACCENT` with `BG_BAR` text; others use
  `TEXT_WEAK` text, `TEXT` and a `BG_HEADER` fill on hover.
- **2D** is the default. The mode is global (not per image) and lasts for the
  session.
- With a color LUT selected, the bar offers the LUT views instead (Compare,
  Cube, Curves), see [`lut.md`](lut.md#views).
- Otherwise the bar is always shown, but the mode only applies to **images**:
  - an [environment map](#environment-maps) only exists in 3D, so the bar is
    empty (no `View` label, no buttons);
  - a font's [specimen](fonts.md#specimen) only exists in 2D, so the bar is
    empty too;
  - a [model](models.md#preview) only exists in 3D, so the bar is empty
    too;
  - a compiled mesh offers **3D** and **Chunks** instead, see
    [`models.md`](models.md#compiled-mesh-preview);
  - a compiled font offers **Atlas** and **Chunks**, see
    [`fonts.md`](fonts.md#compiled-fonts);
  - with anything else (or nothing) selected, both buttons are disabled
    (`TEXT_WEAK` at 50%, no hover or clicks) and neither is active.

The rest of the canvas, below the bar, shows the selection in the chosen
mode. Everything below ("canvas") means that area.

| Mode | Shows |
|------|-------|
| 2D   | the image flat, with zoom, pan and tiling; see [2D](#2d) |
| 3D   | the image as the texture of a slowly rotating shape, with an orbit camera; see [3D](#3d) |

Both modes show the same messages when there is no image to show.

# 2D

## What is shown

| Selection                         | Canvas                                    |
|-----------------------------------|-------------------------------------------|
| nothing                           | "Select a file to preview"                |
| source texture (Input `*.png`, `*.jpg`, `*.jpeg`, `*.tga`) | the decoded image |
| compiled texture (Output `*.atex.bin`)| level 0 (a 3D texture's slices side by side, left to right), decoded to 8-bit RGBA, if it is a 2D or 3D texture (not a cubemap or array) in an 8-bit format of the [texture formats](textures.md#format): `R8G8B8A8`, `R8G8B8`, `R8`, `R8G8` (R as gray, RG as red and green), `BC7`, `BC4` (as gray), `BC5` (red and green), ASTC 4 × 4 LDR, shown as stored (an RG texture in ASTC as R R R G); otherwise "No preview for this format" |
| a file that fails to decode       | "No preview" (the Inspector shows the error) |
| an environment map folder (`*.env`) | the cubemap, in 3D, see [Environment maps](#environment-maps) |
| a font (Input `*.ttf`, `*.otf`)   | its specimen sheet, without the toolbar, see [`fonts.md`](fonts.md#specimen) |
| a model (Input `*.gltf`, `*.glb`) | the model, in 3D, see [`models.md`](models.md#preview) |
| a compiled mesh (Output `*.amesh.bin`) | the mesh and its meshlets, in 3D, see [`models.md`](models.md#compiled-mesh-preview) |
| any other file or folder          | "No preview"                              |
| a selected file that disappeared  | "<name> no longer exists"                 |

Messages are weak text centered in the canvas.

- Pixels are shown as stored, for both color spaces (linear data textures look
  as they would in an image viewer).
- The image is uploaded at full resolution. Only images larger than the GPU's
  maximum texture size are downscaled to fit it (the Inspector still shows the
  real dimensions).
- Magnified pixels stay sharp (nearest filtering); minified ones are smoothed
  (linear filtering).
- The canvas background is `BG_CENTER`. The image area is drawn over an 8 px
  (screen pixels) checkerboard of `CHECKER_LIGHT` / `CHECKER_DARK`, so
  transparency is visible.
- The file is loaded with the Inspector: on selection and on rescan, on the
  UI thread.

## View

In 2D, the view is a **zoom** (screen pixels per image pixel) and a **pan** (the
image center's offset from the canvas center). With [tiling](#tiling) on,
"the image" below means the whole 3 × 3 block.

- Zoom range: 1/32 (3.125%) to 64 (6400%).
- **Fit**: the largest zoom at which the whole image fits the canvas with a
  24 px margin on every side (within the zoom range), centered.
- Selecting a different file resets the view to fit. A rescan of the same file
  keeps the view.
- While the view is still the automatic fit (no zoom or pan since), resizing
  the canvas (window, sidebars) refits.
- Panning is clamped so that, on each axis, at least 32 px of the image (or
  all of it, if it is smaller) stays inside the canvas. A zoomed-in image can
  be panned to any of its edges, but never lost off-screen.

## Controls

2D controls, only while the pointer is over the canvas; see also
[`KEYS.md`](../../KEYS.md). For 3D see [3D controls](#3d-controls).

| Input                                   | Action                                         |
|-----------------------------------------|------------------------------------------------|
| Scroll wheel (vertical scroll)          | zoom around the pointer: the image point under the pointer stays under it. Each wheel notch zooms by exactly ×1.2; smooth (touchpad) scrolling zooms continuously, ×1.2 per 50 points |
| `Ctrl` + scroll, pinch                  | zoom around the pointer, as above              |
| Drag with the right button              | pan                                            |
| Double-click (left)                     | fit                                            |

Horizontal scrolling does nothing.

## Zoom bar

A small bar in the canvas' bottom-right corner, 8 px from both edges, shown
in 2D while an image is previewed:

```
[ − ][ 100% ][ + ][ Fit ]
```

- `BG_BAR` fill, 1 px `STROKE` border, square corners, 28 px tall, 13 px text,
  buttons edge to edge with 8 px horizontal padding; hover fills a button with
  `BG_HEADER`.
- `−` / `+`: divide / multiply the zoom by √2, around the canvas center.
- The percentage is the current zoom, rounded to a whole percent; clicking it
  sets 100% (1 image pixel = 1 screen pixel, at the window's scale factor),
  around the canvas center.
- `Fit`: fit.
- The bar takes the pointer: scrolling or dragging on it does not pan.

## Toolbar

A vertical column of button groups in the canvas' top-right corner, 8 px
from the top and right edges, groups stacked top to bottom with an 8 px gap,
shown while an image is previewed (and on graph and tree canvases, with
their own groups, see [`graph-layout.md`](graph-layout.md#toolbar)):

```
[ ▦ ]
     8 px
[RGB]
[ R ]
[ G ]
[ B ]
[ A ]
```

- Each group: `BG_BAR` fill, 6 px rounded corners, buttons 36 × 32 px stacked
  edge to edge with an 18 px icon, separated by 1 px horizontal `STROKE`
  lines.
- A button that is on is filled with `ACCENT` (the group's top corners
  rounded on its first button, bottom corners on its last) and its icon
  outline is drawn in `BG_BAR`. A button that is off
  draws its outline in `TEXT_WEAK`; hover fills it with `BG_HEADER` and draws
  the outline in `TEXT`.
- Each button shows its name as a tooltip.
- The toolbar takes the pointer like the zoom bar.

The first group depends on the mode: **Tile** in 2D, **Shape** in 3D (see
[3D](#3d)). The Channels group is the same in both. In 2D, an image source
that can be cropped gets a last group, **Crop**, see [`crop.md`](crop.md).

| Group    | Button | Icon                            | Kind   | Action                        |
|----------|--------|---------------------------------|--------|-------------------------------|
| View (2D) | Tile  | `grid-3x3`                      | toggle | [tiling](#tiling) on / off    |
| Shape (3D) | Box  | `box`                           | radio  | render on a cube              |
| Shape (3D) | Sphere | `globe`                       | radio  | render on a UV sphere         |
| Shape (3D) | Cylinder | `cylinder`                  | radio  | render on a capped cylinder   |
| Shape (3D) | Torus | `torus`                        | radio  | render on a torus             |
| Channels | RGB    | three circles, all filled       | radio  | all channels ([channels](#channels)) |
| Channels | R      | three circles, red filled       | radio  | red channel only              |
| Channels | G      | three circles, green filled     | radio  | green channel only            |
| Channels | B      | three circles, blue filled      | radio  | blue channel only             |
| Channels | A      | three circles, none filled      | radio  | alpha channel only            |

Exactly one Channels button is on; clicking it again keeps it on.

The buttons depend on the shown file's channels:

| Source                               | Channels group                    |
|--------------------------------------|-----------------------------------|
| RGBA, and every compiled `.atex.bin`     | RGB, R, G, B, A                   |
| RGB (e.g. JPEG, RGB PNG)             | RGB, R, G, B, A (A disabled)      |
| grayscale                            | Gray                              |
| grayscale + alpha                    | Gray, A                           |

**Gray** is a single button for grayscale (single-channel, typically linear
data) images: its icon is the same trefoil with the circles filled black
(top), `TEXT_WEAK` gray (bottom-left) and white (bottom-right). It shows the
image as stored (like RGB) and is always on when there is no other channel
choice. A disabled button is
dimmed: outline in `TEXT_WEAK` at 50% opacity and its fill color at 35%; it
does not react to hover or clicks, and its tooltip adds "(not in this
image)". If an image's remembered channel is not available (the file changed),
RGB (or Gray) is shown.

## Color vision

Every canvas view that shows colors ends its toolbar with a **Color vision**
group, the last group of the column, to check how the content looks to
people with color vision deficiencies:

| Button       | Ban color           |
|--------------|---------------------|
| Protanopia   | red (`CHANNEL_R`)   |
| Deuteranopia | green (`CHANNEL_G`) |
| Tritanopia   | blue (`CHANNEL_B`)  |
| Monochromacy | gray (`#8c8c8c`)    |

Each tooltip is the name, then on the next line what it is and how common
it is (prevalence figures from population surveys; they vary by population
and study, so they are given as approximations):

- **Protanopia**: Red-Green Color Blindness (protan): no working red (L) cones, so reds look darker and are confused with greens. Protanopia affects roughly 1% of males; all red-green forms together (including the milder protanomaly and deuteranomaly) affect about 8% of males and 0.5% of females of Northern European descent.
- **Deuteranopia**: Red-Green Color Blindness (deutan): no working green (M) cones, so reds, oranges and greens are confused. Deuteranopia affects roughly 1% of males; its milder form, deuteranomaly, is the most common color vision deficiency (about 5% of males). All red-green forms together affect about 8% of males and 0.5% of females of Northern European descent.
- **Tritanopia**: Blue-Yellow Color Blindness (tritan): no working blue (S) cones, so blue and green, and yellow and pink, are confused. Very rare when inherited (estimates range from about 1 in 10,000 to 1 in 20,000 people, roughly 0.005% to 0.01%) and affects men and women equally, as it is not X-linked. Acquired tritan defects (ageing, eye disease) are more common.
- **Monochromacy**: Complete Color Blindness (achromatopsia, rod monochromacy): no working cones, so everything is seen in shades of gray, usually with light sensitivity and low sharpness. About 1 in 30,000 people; blue cone monochromacy is rarer, about 1 in 100,000.

- **Icon**: the outline of Lucide's `eye` without its pupil (tinted like any
  toolbar icon), with a small "ban" sign in place of the pupil: a circle of
  3.5 px radius and its diagonal from top-left to bottom-right, 1.5 px
  strokes, in the button's ban color (dimmed like channel colors when
  disabled; it keeps its color on an `ACCENT` fill).
- **At most one** is on: clicking a button turns it on (and any other off),
  clicking the button that is on turns it off, showing normal vision. None
  is on to start with; the choice is one for the whole canvas (every file,
  2D and 3D) and lasts for the session.
- **Shown in**: the 2D image views (images, `.anoise`, `.agradient`,
  `.apalette`, compiled textures and their mip levels, font specimens and
  compiled font atlases, the LUT Compare view, both its sides) and every 3D
  view (images on shapes, environment maps, models, compiled meshes, the LUT
  Cube). Not in views of data: LUT Curves, Chunks and data tables. Views
  that had no toolbar (font specimens and atlases) get one with only this
  group; the zoom bar stays.
- **Simulation**: what is shown is transformed per pixel, after the other
  toolbar choices (channels, tiling): the displayed color (taken as sRGB
  encoded) is linearized, multiplied by the deficiency's 3 × 3 matrix,
  clamped to 0–1 and encoded back; alpha is kept. Protanopia, deuteranopia
  and tritanopia use the full-severity matrices of Machado, Oliveira and
  Fernandes (2009):

  ```
  Protanopia     0.152286  1.052583 -0.204868
                 0.114503  0.786281  0.099216
                -0.003882 -0.048116  1.051998
  Deuteranopia   0.367322  0.860646 -0.227968
                 0.280085  0.672501  0.047413
                -0.011820  0.042940  0.968881
  Tritanopia     1.255528 -0.076749 -0.178779
                -0.078411  0.930809  0.147602
                 0.004733  0.691367  0.303900
  ```

  Monochromacy replaces each channel with the Rec. 709 luminance
  `0.2126 R + 0.7152 G + 0.0722 B`. Rows sum to 1, so grays (and the
  single-channel views) stay unchanged.
- 2D views transform the image on the CPU (cached per file, channel and
  deficiency); 3D views apply the same matrix as a full-screen pass over the
  rendered scene (before the UI is drawn on top). Only the canvas content
  is transformed, never the UI around it (toolbars, Inspector swatches).

### Channel icons

Three Lucide `circle-small` icons, each 16 px, arranged as a trefoil inside
the 18 px icon area: red at the top, green bottom-left, blue bottom-right,
slightly overlapping (centers 3.2 px above, and 3.7 px left / right and 2.8 px
below, the icon center). A circle that is "filled" is painted with its color
(`CHANNEL_R`, `CHANNEL_G`, `CHANNEL_B`) inside its outline; the others show
only the outline.

## Channels

- **RGB** (default): the image as stored, including alpha over the
  checkerboard.
- **R**, **G**, **B**, **A**: that channel alone, shown as **grayscale** (the
  value in all three color channels) and **opaque**, so data maps such as the
  packed ORM channels, or an alpha mask, can be read directly. Images without
  alpha (e.g. JPEGs) show white for A.
- Like tiling, the choice is remembered per image for the session and
  starts at RGB; it combines with tiling.
- The single-channel image is built on the CPU from the loaded pixels when
  the channel is chosen, and kept until the selection or channel changes.

## Tiling

Shows the image 3 × 3 times, edge to edge, to check that it tiles without
visible seams.

- The tiles touch exactly, with no gap or overlap, and are drawn identically
  (the center tile is the image itself).
- The checkerboard covers the whole 3 × 3 block.
- Fit, zoom and the pan clamp use the 3 × 3 block. Toggling tiling while the
  view is still the automatic fit refits; otherwise the zoom stays and the
  pan is clamped again.
- Tiling is remembered **per image** (by its path) for the rest of the
  session: switching to another image shows that image's own setting, and
  coming back restores it. It starts off for every image.

# 3D

The image is used as the base color texture of a lit 3D shape, rendered by
Bevy into the canvas area (below the view bar) behind the egui overlay.

## Scene

- **Shapes** (pick with the Shape group, Box by default; global for the
  session; [environment maps](#environment-maps) keep their own choice):

  | Shape    | Geometry                                           | UVs                                   |
  |----------|----------------------------------------------------|---------------------------------------|
  | Box      | cube, 1.2 units                                    | the whole image on each face, upright (image top up) on the four sides; on the top face the image top points away from the front (−Z), on the bottom toward it |
  | Sphere   | UV sphere, radius 0.75, 48 × 24 segments, poles on the vertical axis | U around, V from the top pole (image top) to the bottom pole |
  | Cylinder | radius 0.6, height 1.4, 48 segments, capped        | U around the side, V along the height |
  | Torus    | ring radius 0.6, tube radius 0.25                  | U around the ring, V around the tube  |

- The shape **rotates** about the vertical axis at 20°/s, except while the
  camera is being orbited or panned (dragged). The rotation continues from where it was. This is
  for previews only (textures, environment maps); [models](models.md#preview)
  do not rotate.
- **Lighting**: one white directional light from the upper left behind the
  camera, plus ambient light, so the shape reads as 3D; base color texture
  only (no normal, ORM or height maps), roughness 0.8, not metallic.
- The texture is sampled with linear filtering and repeat addressing and
  uploaded as sRGB, and the 3D camera applies no tonemapping, so the colors
  match the 2D view (and an environment map's background looks like its
  faces).
- **Channels**: the Channels group works as in 2D: RGB shows the image, R / G
  / B / A the chosen channel as opaque grayscale. In RGB, an image with alpha
  is rendered alpha-blended over the background; otherwise the shape is opaque.
- Background: `BG_CENTER`. No checkerboard.
- The zoom bar is not shown; tiling does not apply.

## Orientation gizmo

Every 3D view (images, [environment maps](#environment-maps),
[models](models.md#preview), the [LUT cube](lut.md#cube)) shows the world
axes as seen from the camera, in the canvas' top-left corner, 8 px from
both edges. It follows the camera (orbiting, axis views), not the shape's
auto-rotation.

- A 64 × 64 px area with a `BG_BAR` circle filling it, at 70% opacity; while
  the pointer is over the circle (or dragging it), at full opacity.
- From its center, the **+X**, **+Y** and **+Z** axes as 2 px lines, 22 px
  long when the axis lies in the screen plane (shorter as it points toward or
  away from the camera), in `CHANNEL_R`, `CHANNEL_G` and `CHANNEL_B`. Each
  ends in a 7 px radius dot of its color with its letter (`X`, `Y`, `Z`,
  10 px, `BG_BAR`) inside.
- The **negative** axes the same way in the opposite direction, but as 1 px
  lines at 50% opacity ending in a 6 px radius `BG_BAR` dot with a 1.5 px
  ring of the axis color and the letter (9 px) in the axis color.
- Axes and dots are drawn back to front (farthest from the camera first), so
  nearer ones cover farther ones.
- The circle takes the pointer: pressing, clicking or dragging on it does not
  choose, paint or place in the canvas, and the wheel over it still zooms.
- **Dragging** on the circle (starting anywhere on it, dots included) with
  the left button **orbits** the camera, as a middle drag in the canvas does
  (see [3D controls](#3d-controls)). Hovering the circle shows a grab
  cursor, dragging a grabbing one.
- **Clicking a dot** (within 8 px of its center, positive or negative axis;
  the nearest wins; a press and release without dragging) switches to the
  **axis view** from that side: `+X` from the right, `−X` from the left,
  `+Z` from the front, `−Z` from behind, `+Y` from above and `−Y` from below
  (see [Camera](#camera)). Clicking the dot of the axis view already shown
  switches to its opposite side. Hovering a dot draws a 1 px `TEXT` ring
  around it, shows a pointing-hand cursor and the tooltip `View from +X`
  (`−X`, …).

## Camera

An orbit camera looks at its **target**.

- Starts at yaw 30°, pitch 20° (looking slightly down), distance 3.5 units,
  45° vertical field of view, target at the origin (the shape's center, a
  model's fitted center), perspective.
- Pitch is limited to −85°…85° while orbiting (a view from straight above
  or below, an axis view, is ±90° and orbits back within the limit),
  distance to 1.5…10.
- **Axis views** look along a world axis toward the target, from one side
  (yaw, pitch): `+X` (90°, 0°), `−X` (−90°, 0°), `+Z` (0°, 0°), `−Z` (180°,
  0°), `+Y` (0°, 90°) and `−Y` (0°, −90°), so +X points right from above and
  below. They come from the [orientation gizmo](#orientation-gizmo) and the
  numpad. The distance and target are kept.
- An axis view is **orthographic**: parallel projection, showing the same
  height at the target as the perspective view would at that distance
  (2 · distance · tan 22.5°); zooming changes it the same way. Environment
  maps stay perspective (the sky needs it), the view turns all the same.
- **Orbiting** (a middle drag, a drag on the orientation gizmo, `Numpad 4` /
  `6` / `8` / `2`) leaves the axis view and returns to perspective, as
  Blender's auto perspective does. Zooming and panning keep it.
- **Panning** moves the target in the view plane, so the scene at the
  target's depth follows the pointer.
- The camera persists across selections and mode switches for the session;
  double-click resets it to the start (perspective, target at the origin).

## 3D controls

While the pointer is over the canvas (see also [`KEYS.md`](../../KEYS.md#canvas-3d)),
Blender style:

| Input                         | Action                                                     |
|-------------------------------|------------------------------------------------------------|
| Left click / drag             | select: on a model, choose a locator, path point or gradient end, place, paint or move a gizmo handle (see [Locators](locators.md#3d-view)); on other views nothing |
| Middle drag                   | orbit: horizontal → yaw, vertical → pitch, 0.3° per point, around the target |
| `Shift` + middle drag         | pan                                                        |
| Scroll wheel, pinch           | zoom: distance ÷ 1.2 per notch toward the target (× 1.2 away) |
| Double-click (left)           | reset the camera                                           |
| Left drag on the orientation gizmo | orbit                                                 |
| Click an orientation gizmo dot | axis view from that side, see [Orientation gizmo](#orientation-gizmo) |
| `Numpad 1`                    | axis view from `+X` (orthographic)                         |
| `Numpad 3`                    | axis view from `+Y`, above (orthographic)                  |
| `Numpad 7`                    | axis view from `+Z`, the front (orthographic)              |
| `Numpad 9`                    | the opposite side: in an axis view, the other side of its axis (`+X` ↔ `−X`, …); otherwise yaw + 180° and the pitch mirrored, staying perspective |
| `Numpad 4` / `Numpad 6`       | orbit left / right by 15° (the camera moves left / right around the target) |
| `Numpad 8` / `Numpad 2`       | orbit up / down by 15° (within the pitch limit)            |

The numpad keys are the keypad's, whatever Num Lock says, and act only while
no text field is focused; the digit row does nothing. The right button does
not move the camera.

## Environment maps

A folder named `*.env` (any case) is a cubemap given as six face images:

| File  | Face | Cube layer |
|-------|------|------------|
| `px.*` | +X  | 0          |
| `nx.*` | −X  | 1          |
| `py.*` | +Y  | 2          |
| `ny.*` | −Y  | 3          |
| `pz.*` | +Z  | 4          |
| `nz.*` | −Z  | 5          |

- Faces are direct children with those names (case-sensitive) and a texture
  source extension (`png`, `jpg`, `jpeg`, `tga`) in the Input tree, or `.atex.bin`
  (assetc's subset, level 0) in the Output tree.
- All six must exist, decode, be square, have the same size, and that size
  must be a power of two; otherwise the canvas shows the problem as its
  message (the Inspector shows it as an Error row).
- Selecting it shows the 3D view with the faces uploaded as an sRGB cubemap
  (stored as given, no flipping):
  - as the **background** (skybox, 1000 cd/m²), and
  - as the only **light** (image-based lighting filtered at runtime,
    intensity 1000): the directional and ambient lights are off.
- The shape is a mirror-like material (white, metallic, roughness 0.2) so the
  lighting and reflections are visible; auto-rotation and the orbit camera
  work as for images. The Shape group picks the shape as for images, but
  environment maps keep their own choice, **Sphere** by default (global for
  the session), so picking a shape here does not change the one images use
  and vice versa. The Channels group is not shown.
- This is a preview only: the build still compiles each face as a plain
  texture.
