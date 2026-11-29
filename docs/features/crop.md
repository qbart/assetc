# Crop

Cut an image source down to a rectangle in the 2D canvas and save it over
the file once the crop is approved.

## What can be cropped

An image source in the **Input** tree shown in the 2D canvas: `*.png`,
`*.tga`, `*.jpg`, `*.jpeg` (see [`build.md`](build.md#inputs)). Not
generated textures (`.anoise`, `.agradient`, `.apalette`), compiled files in
the Output tree, fonts or other files.

## Starting

The 2D [toolbar](canvas.md#toolbar) gets a last group with one button,
**Crop** (icon `crop`), shown for an image that can be cropped. It is on
while cropping; clicking it again cancels the crop.

Cropping ends (cancelled, nothing written) when another file is selected,
the view switches to 3D, or the file changes on disk under it.

## Crop rectangle

The rectangle is in the file's pixels and starts as the whole image. While
cropping:

- The canvas shows the image once, even when Tile is on.
- Outside the rectangle the image is covered with `BG_CENTER` at 70%
  opacity.
- The rectangle's border is a 1 px `ACCENT` line, with eight 8 × 8 px
  handles (four corners, four edge middles) filled with `ACCENT` and
  outlined 1 px in `BG_BAR`.
- **Left drag** (see also [`KEYS.md`](../../KEYS.md#canvas-2d)):
  - on a handle (within 6 px of it): moves that corner or edge;
  - on the border (within 4 px of it, off the handles): moves that edge;
  - inside the rectangle: moves the rectangle, kept inside the image (while
    it is the whole image there is nothing to move: draws a new one);
  - elsewhere: draws a new rectangle from where the press was.
- Every edge snaps to whole pixels (the nearest pixel boundary) and stays
  within the image; the rectangle is at least 1 × 1 px, so an edge stops
  one pixel short of the opposite one.
- The pointer shows a resize cursor over a handle or the border (the
  direction of what it moves), a move cursor inside, a crosshair
  elsewhere.
- Panning (right drag), zooming (wheel, the zoom bar) and fitting
  (double-click) work as usual.

## Crop bar

A bar in the canvas' bottom-left corner, 8 px from both edges, styled like
the [zoom bar](canvas.md#zoom-bar) (`BG_BAR`, 1 px `STROKE` border, 28 px
tall, 13 px text, 8 px horizontal padding):

```
[ 256 × 128 at 10, 20 ][ Cancel ][ Apply ]
```

- The first part is text: the rectangle's width × height, and its left and
  top edges, in pixels.
- **Cancel**: ends cropping, nothing written.
- **Apply**: approves the crop; disabled (drawn in `TEXT_WEAK`, no hover)
  while the rectangle is the whole image.
- Above the bar, 4 px over it, notes in `TEXT_WEAK` 12 px, each on a
  `BG_BAR` plate (8 px horizontal, 3 px vertical padding), when they apply:
  - a JPEG: `JPEG can't be written: saved as <name>.png`;
  - an image with [mip level files](mipmaps.md) by name: `Mip level files
    are not cropped`.
- The bar takes the pointer like the zoom bar.

## Keys

While cropping, the pointer over the canvas and no text field focused:

| Key      | Action |
|----------|--------|
| `Enter`  | Apply (when enabled) |
| `Escape` | Cancel |

## Saving

Applying writes the cropped image and ends cropping:

- **PNG** and **TGA**: written over the file in the same format, with the
  pixels as the file stores them: the same channels and bit depth (a 16-bit
  PNG stays 16-bit). Metadata (text chunks, color profiles) and TGA
  compression are not kept.
- **JPEG**: there is no JPEG encoder, so the crop is saved as a PNG of the
  decoded pixels (8-bit, no second lossy pass): the file is renamed
  `<name>.png` as [Rename](file-operations.md#rename) does (its sidecars
  and mip level files follow, and paths in the project that point to it
  are fixed), then the PNG is written over it. A material still finds it
  by name. If `<name>.png` already exists, nothing changes and the crop
  fails.
- The image is then inspected again (with the new name, selected, for a
  JPEG), and the status bar shows `Cropped <name> to <w> × <h>` (for a JPEG
  `Cropped <name> to <w> × <h> as <name>.png`).
- A failure leaves the file as it was (a JPEG's rename is undone), keeps
  cropping and shows `Crop failed: <reason>` in the status bar.
- There is no undo: the cut pixels are gone.
- Hand-made mip level files keep their size; the build then reports them
  as the wrong size (see [`mipmaps.md`](mipmaps.md)).
