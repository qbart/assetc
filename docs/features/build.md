# Build

Compiles the project's `input` directory into its `output` directory (both
from [`assetc.toml`](../spec/assetc.toml.md)): textures and
[materials](materials.md), with asset IDs, output layout, and the manifest
shared by every asset type. The build is the
[`assetc-build`](build-crate.md) crate, usable without the `assetc` program.

## Asset IDs

Every compiled asset has a stable 64-bit ID:

```
id = FNV-1a-64(utf8(asset path))
```

- **Asset path** = the source path relative to `input`, `/`-separated, with
  the final extension removed. Case is preserved.
  `assets/textures/Grass.png` → `textures/Grass`.
- FNV-1a 64: offset basis `0xcbf29ce484222325`, prime `0x100000001b3`, applied
  byte by byte.
- The ID does not depend on the source format, so replacing `grass.png` with a
  different image format later keeps the same ID.
- Two sources with the same asset path are a build error, e.g. `a/b.png` and
  `a/b.PNG`, or `a/b.png` and `a/b.jpg`.
- ID `0` is reserved (it means "no texture" in materials); an asset path that
  hashes to it is a build error.

## Inputs

The input directory is walked recursively with the same rules as the file
browser: entries starting with `.` are skipped, symlinks are not followed.

| Source             | Asset kind | Output                                        |
|--------------------|------------|-----------------------------------------------|
| `*.png`, `*.jpg`, `*.jpeg`, `*.tga` (any case) | texture | `<asset path>.atex.bin`, see [`atex.bin.md`](../spec/atex.bin.md) |
| `*.anoise` (any case) | texture, generated | `<asset path>.atex.bin`, see [`noise.md`](noise.md#build) |
| `*.agradient` (any case) | texture, generated, and gradient | `<asset path>.atex.bin` and `<asset path>.agradient.bin`, see [`gradients.md`](gradients.md#build) |
| `*.apalette` (any case) | texture, generated, and palette | `<asset path>.atex.bin` and `<asset path>.apalette.bin`, see [`palettes.md`](palettes.md#build) |
| folder `*.atlas` (any case) | texture and atlas | `<asset path>.atex.bin` and `<asset path>.aatlas.bin`, see [`atlases.md`](atlases.md#build) |
| `*.exr` (any case) | texture, cubemap | `<asset path>.atex.bin`, see [`hdr.md`](hdr.md#build) |
| `*.cube` (any case) | texture, LUT strip | `<asset path>.atex.bin`, see [`lut.md`](lut.md#build) |
| `*.amat`, plus suffixed texture groups | material | `<dir>/<name>.amat.bin`, see [`materials.md`](materials.md) |
| `*.ashader` | shader | `<asset path>.ashader.bin`, see [`custom-materials.md`](custom-materials.md#build) |
| `*.acmat`, plus its textures by name | custom material | `<dir>/<name>.acmat.bin`, see [`custom-materials.md`](custom-materials.md#build) |
| `*.gltf`, `*.glb` (any case) | mesh, plus its materials, textures and animations, and its collider with an `.acollider` sidecar | `<asset path>.amesh.bin` and more, see [`models.md`](models.md#build) and [`colliders.md`](colliders.md#build) |
| `*.ttf`, `*.otf` (any case) | font, plus its SDF atlas texture | `<asset path>.afont.bin` and `<asset path>.atex.bin`, see [`fonts.md`](fonts.md#build) |
| `*.aschema` (any case) | schema | `<asset path>.aschema.bin`, see [`schemas.md`](schemas.md#build) |
| `*.adata` (any case) | data | `<asset path>.adata.bin`, resolved, see [`instances.md`](instances.md#build) |
| `*.agraph` (any case) | graph | `<asset path>.agraph.bin`, see [`graphs.md`](graphs.md#build) |
| `*.atree` (any case) | tree | `<asset path>.atree.bin`, see [`trees.md`](trees.md#build) |
| anything else      | —          | ignored, counted as skipped                   |

A texture with an [`.amipmap`](mipmaps.md) file next to it has a custom mip
chain; the images that file takes as levels are part of that texture and not
built on their own.

Texture sources that belong to a material are compiled as that material
describes (slot color space, ORM packing), see [`materials.md`](materials.md).

Textures are decoded with [imgio](https://crates.io/crates/imgio) to 8-bit
RGBA: gray becomes R = G = B, a missing alpha 255, 16-bit values
`round(v / 257)`. The file's format comes from its first bytes (a TGA, which
has no signature, from its extension). JPEGs may be baseline, progressive or
lossless, any subsampling, CMYK or YCCK; PNGs any color type and bit depth,
palette and interlaced included; TGAs uncompressed or RLE-compressed,
true-color, grayscale or color-mapped, with either origin. A 16-bit RGB PNG
counts as having alpha only when some alpha is below the maximum. Color space and mipmaps follow the `[textures]` settings, see
[`textures.md`](textures.md); so does the GPU format they are written in
(`bc` by default, or `astc`, `rgba`, `rgb`, see
[`textures.md`](textures.md#format)).

## Outputs

```
<output>/
  assetc.aman.bin            see docs/spec/aman.bin.md
  <asset path>.atex.bin          one per texture (incl. <name>.orm.atex.bin), same directory structure as input
  <dir>/<name>.amat.bin      one per material
  <dir>/<name>.acmat.bin     one per custom material, <path>.ashader.bin one per shader
  <model>.amesh.bin          one per glTF model, with <model>/… for its materials and textures
  <model>.aanim.bin          one per skinned, animated glTF model
  <model>.acollider.bin      one per glTF model with an .acollider sidecar
  <font>.afont.bin           one per font, beside its atlas <font>.atex.bin
  <path>.aschema.bin         one per schema, data file, graph, tree, atlas, gradient file
  (.adata.bin, .agraph.bin,  and palette, beside their textures where they have one
  .atree.bin, .aatlas.bin,
  .agradient.bin, .apalette.bin)
```

- **Naming**: every file in assetc's own binary formats ends in `.bin`, after
  the extension of the format: `<name>.<format>.bin`. Where a source and its
  output share a format name, the output is the source's name plus `.bin`
  (`forest.atree` → `forest.atree.bin`). A bare `.a<name>` file is always a
  source, a `.bin` one always compiled. Textures, which have no source format
  of their own, are `.atex.bin` (assetc texture).
- Output directories are created as needed; existing files are overwritten.
- `output` must not be the input directory or contain it (e.g. `output = "."`
  with `input = "assets"`); the build refuses to start, since cleaning could
  otherwise delete files outside assetc's own output.

### Removing stale outputs

After a **successful** build (manifest written), outputs that no source
produces any more, e.g. after a source was renamed or deleted, are removed:

- Only files matching an **output pattern** are candidates. Each asset kind
  declares the extension of the files it writes, and the patterns are exactly
  those extensions, matched case-insensitively:

  | Asset kind | Output pattern |
  |------------|----------------|
  | texture    | `*.atex.bin`   |
  | material   | `*.amat.bin`   |
  | mesh       | `*.amesh.bin`  |
  | animation  | `*.aanim.bin`  |
  | font       | `*.afont.bin`  |
  | schema     | `*.aschema.bin` |
  | data       | `*.adata.bin`  |
  | graph      | `*.agraph.bin` |
  | tree       | `*.atree.bin`  |
  | atlas      | `*.aatlas.bin` |
  | gradient   | `*.agradient.bin` |
  | palette    | `*.apalette.bin` |
  | shader     | `*.ashader.bin` |
  | custom material | `*.acmat.bin` |
  | collider   | `*.acollider.bin` |

  Anything else in `output` (your own files, `.gitkeep`, notes, …) is never
  touched. `assetc.aman.bin` is rewritten, never removed; a leftover
  `assets.manifest`, `assets.aman` or `assets.aman.bin` (its names before) at the output root is
  removed, as are files with the extensions outputs had before `.bin`
  (`*.amesh`, `*.amat`, `*.aanim`, `*.afont`, `*.atype`, `*.arec`, `*.agph`,
  `*.atre`, `*.aatlas`) and textures before `.atex.bin` (`*.ktx2`). Entries
  starting with `.` and the contents of symlinked directories are not looked
  at, as in the file browser.
- A candidate is kept if its `output`-relative path matches an output of this
  build, compared **case-insensitively**, so that on case-insensitive file
  systems an output whose case changed is not deleted right after being
  written.
- Every other candidate is deleted. Directories left empty by a deletion are
  removed too, up to (not including) `output`; directories that were already
  empty, or still contain anything, stay.
- A failed build removes nothing, so the previous manifest keeps matching the
  files on disk.
- If a deletion fails, the build reports it as an error (the new manifest has
  already been written and is valid).

## Incremental builds

Every build (`assetc build`, `assetc pack`, `assetc watch`, the GUI's Build
button) compiles only what changed since the last build into the same
output. The build is planned as usual (stale outputs removed, the manifest
written), but an asset is compiled again only when

- the [build cache](#build-cache) has no entry for it: it is new, it failed
  last time, or the cache was missing, unreadable or made by another
  assetc;
- one of its outputs is missing;
- its job changed: the settings the plan gives it from `assetc.toml` and
  its sidecars (color space, mipmaps, the texture format, mesh options,
  environment map sizes, its `.amod` sidecar with inherited locators, a
  material's slots), so a config edit or another target building into the
  same output compiles only the assets whose settings differ;
- or a file it reads changed (path, size or modification time):

  | Asset | Files it reads |
  |-------|----------------|
  | texture | its source and its `.amod`; with an [`.amipmap`](mipmaps.md), that file, its level files and their `.amod`s |
  | LUT, HDR map, font | its source |
  | ORM texture | its channel sources |
  | `.glb` model | the file |
  | `.gltf` model | every file in its folder and below (buffers and images it may refer to) |
  | atlas | every file in the `.atlas` folder |
  | schema, graph, tree | its source |
  | data file | its source, every `*.aschema` and every `*.adata` in the input (its [refs](instances.md#references) name other files' instances) |
  | material | its `.amat` (when it has one) |

Every other asset is **up to date**: not written, counted in the
[summary](#summary) as `<U> up to date` after the skipped count (`Built 1
texture (0 skipped, 16 up to date)`). Outputs written along with a model,
font or atlas follow it. The [warnings](#cli) an up-to-date asset had when
it was built are reported again, so a build always shows every warning of
the project.

Only an output's presence is checked, not its contents: after editing or
replacing outputs by hand, build with `--force` (see
[`cli.md`](cli.md#assetc-build)) or delete the cache file.

### Build cache

What the last build compiled is kept in `<output>/.assetc-cache.json` (see
[`assetc-cache.json.md`](../spec/assetc-cache.json.md)):

- One entry per asset compiled successfully: its output path, a **stamp**
  (a hash of its job, the texture format, and the path, size and
  modification time of every file it reads), and its warnings. A failed
  asset has no entry.
- A **key** for the whole cache: a hash of the assetc version and the size
  and modification time of the running `assetc` executable. A cache whose
  key differs is ignored, so a new or rebuilt assetc compiles everything.
- Written after every build, failed ones included, once its assets were
  compiled (before the manifest). Entries of assets the plan no longer has
  are dropped.
- An entry is **not saved** when a file its asset reads was modified less
  than 2 seconds before the build started, so a file saved again within its
  file system's timestamp precision, keeping its size, is not missed; that
  asset is compiled again on the next build.
- The name starts with `.`, so the build, the file browser, stale-output
  removal and [packs](pack.md) never see it. An unreadable or unwritable
  cache is not an error: the build compiles everything, or the next one does.

## Failure

- Every source is attempted; failures are collected and reported together.
- If any source fails, or an ID collision is found, the build fails and
  `assetc.aman.bin` is **not** written, so a manifest never refers to a broken
  set of outputs. Individual `.atex.bin` files that did succeed are still written.
- Building without a project (`assetc.toml` not found) is an error.
- An invalid glob pattern in `[textures]` or `[fonts]` is an error; nothing is compiled.
- `output` equal to or containing `input` is an error; nothing is compiled.

## CLI

`assetc build` runs the build for the discovered project:

```
$ assetc build
textures/Grass.png -> textures/Grass.atex.bin (bc7, srgb, 10 levels)
textures/dirt.png -> textures/dirt.atex.bin (bc7, srgb, 9 levels)
removed textures/old.atex.bin
Built 2 textures (1 skipped, 1 removed) into /path/to/project/build
```

Each built asset prints `<source> -> <output> (<details>)`; see
[`materials.md`](materials.md#cli) for material and ORM lines. The summary
counts what was built by kind, see [Summary](#summary).

Errors are printed as `error: <source>: <message>`; exit code is non-zero if
the build failed.

**Warnings** do not fail the build; each is printed as `warning: <source>:
<message>` after its asset's line. They are the problems a check reports as
warnings: a [data file's](instances.md#problems) and its
[attached structs'](structs.md#problems) (out-of-range numbers, unset
required refs, refs to no instance, missing asset paths, unknown keys,
values of structs that are not attached), and a block-compressed texture
whose size is not a multiple of 4 (see
[`textures.md`](textures.md#block-size)). Warnings of [up-to-date](#incremental-builds) assets,
which print no line, are printed after the built lines, in plan order.

## Summary

After a successful build the CLI's last line and the GUI's status bar read
`Built <counts> (<M> skipped)`, with `, <U> up to date` inside the
parentheses when an [incremental build](#incremental-builds) left assets up
to date, then `, <K> removed` when stale outputs were removed, then `, <W>
warnings` (`1 warning`) when there were warnings:

- `<counts>`: each kind of asset built at least once, in this order, as
  `<n> <noun>` joined by `, `: textures (`.atex.bin`), materials (`.amat.bin`),
  meshes (`.amesh.bin`), animations (`.aanim.bin`), fonts (`.afont.bin`), schemas
  (`.aschema.bin`), data files (`.adata.bin`), graphs (`.agraph.bin`), trees (`.atree.bin`),
  atlases (`.aatlas.bin`), gradients (`.agradient.bin`), palettes
  (`.apalette.bin`), shaders (`.ashader.bin`), custom materials
  (`.acmat.bin`), colliders (`.acollider.bin`); singular nouns for 1 (`1 mesh`, `2 meshes`, `1 data file`).
  `nothing` when nothing was built.
- Outputs written along with a model or font count too (a model's `.aanim.bin`,
  `.amat.bin`s and textures, a font's atlas), though the CLI prints one line for
  the model or font only.
- Example: `Built 12 textures, 1 material, 1 mesh, 1 animation, 1 font (1 skipped)`.

## GUI

- A **Build** button (`hammer` icon) sits in the left sidebar tab strip, left
  of the rescan button. It is disabled while a build is running or when no
  project is open. Its tooltip shows its shortcut: `Build (Ctrl+B)`.
- `Ctrl+B` (`Cmd+B` on macOS) builds, like the button, from anywhere (even
  while a text field has focus); it does nothing
  when the button would be disabled.
- The build runs on a background thread; the UI stays responsive.
- Status bar shows `Building…` while running, then either the
  [summary](#summary) or `Build failed: <first error>` (with the error count
  when more than one).
- When the build finishes, both file trees are rescanned.
- The Input tree [marks](gui.md#build-marks) the sources that failed and
  those with warnings, until the next build.
