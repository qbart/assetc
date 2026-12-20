# GUI Shell

The application window is an egui shell drawn over Bevy. It provides the
frame that later features plug into; it has no asset functionality of its own.

The window is titled `assetc` and opens **maximized**; restoring it gives
the platform's default size.

## Layout

```
+--------------------------------------------------------------+
| ◆  File  Build  Help                              (menu bar) |
+-------------+------------------------------+-----------------+
| Input|Output|                              | Inspector       |
|             |                              |-----------------|
|             |     canvas (preview of the   | ℹ |             |
|             |     selected file)           | ▤ |             |
|             |                              | ⚙ |             |
+-------------+------------------------------+-----------------+
| Ready                                     assetc 0.10.0      |
+--------------------------------------------------------------+
```

- **Menu bar** (top, fixed height): logo (see [Logo](#logo)) followed by the
  `File`, `Build`, `Help` menus. See [Menus](#menus).
- **Left sidebar** (resizable, default width 260 px, min 200 px): file
  browser with two tabs in its header row, **Input** and **Output**, plus
  build (`hammer` icon, see [`build.md`](build.md#gui)) and rescan
  (`refresh-cw` icon) buttons on the right. See [File browser](#file-browser).
- **Right sidebar** (resizable, default width 320 px, min 220 px): the
  **Inspector** only, under an `Inspector` header row: a narrow vertical tab
  strip on the left with icon tabs (`Info`, `Parameters`, `Modifiers`,
  `Gradients`, `Colors`, `Animations`, `Mipmaps`, `Levels of detail`, `Assets`, see [`inspector.md`](inspector.md#tabs)) and the active tab's content on the right. Shows the selected
  file, see [`inspector.md`](inspector.md).
- **Status bar** (bottom, fixed height): status message on the left (a
  failed [file operation](file-operations.md#errors) shows there until the
  next operation or build), preceded by the **loader**: the `loader` icon
  (14 px, `ACCENT`) spinning one turn per second while background work
  runs (a [build](build.md#gui) or an [inspection](inspector.md#loading)).
  It appears only once the work has run for 150 ms, so quick work does not
  flicker it. While the loader shows for work other than a build (an
  inspection, such as the one after an edit is saved), the message is
  `Processing…` instead of `Ready` or the last build's result; a failed
  file operation's message still comes first, and a build shows
  `Building…` (a pack `Building…`, then `Packing…`)
  (see [`cli.md`](cli.md) and [`build.md`](build.md#gui)), `assetc <version>` on the right in weak text.
- **Center**: the canvas, previewing the selected file in 2D (zoom, pan,
  tiling) or 3D (on a rotating shape), with a view bar on top; see
  [`canvas.md`](canvas.md).

## Menus

- **Bar items** (`File`, `Build`, …): 14 px text, 12 px horizontal padding,
  each item exactly as tall as the bar's content (the bar has no vertical
  margin), items edge to edge with no gaps. The hover / open highlight fills
  the item's whole rectangle with square corners, so it covers the full item,
  not just its text.
- **Dropdown items**: full-width rows, 28 px tall, 14 px text, at least
  180 px wide. Hovering highlights the whole row (`BG_HEADER`, square
  corners) and the whole row is clickable. A 24 px gutter on the left shows a
  `check` icon for toggles that are on (empty when off).
- `File → Quit` exits the application. Its shortcut, `Ctrl+Q` (`Cmd+Q` on
  macOS), works anywhere, even while a text field has focus, and is shown
  right-aligned in the item in `TEXT_WEAK`.
- Global shortcuts (see [`KEYS.md`](../../KEYS.md#global)): `Ctrl+Q` quit,
  `Ctrl+B` [build](build.md#gui), `Ctrl+Shift+B` [pack](pack.md#gui),
  `Ctrl+,` [config](config.md), `Ctrl+R` rescan (`Cmd` on macOS); each
  works anywhere, even while a text field has focus (not while a dialog is
  open).
- `Edit` (between `File` and `Build`) holds **Copy**, **Paste** and
  **Delete** for the Input tree ([copy and paste](file-operations.md#copy-and-paste),
  [delete](file-operations.md#delete)), each with its shortcut
  right-aligned (`Ctrl+C`, `Ctrl+V`, `Delete`), then a separator and
  **Global Settings…**, which opens the [Global Settings
  dialog](user-settings.md#global-settings-dialog). Copy and Delete are
  disabled without a selected Input row, Paste while the clipboard is empty;
  all three without a project. Global Settings works without a project.
- `Build` holds **Config…** (opens the [Config dialog](config.md)),
  **Build** ([build](build.md#gui)) and **Pack** ([pack](pack.md#gui)),
  each with its shortcut right-aligned in `TEXT_WEAK` like `Quit`. All are
  disabled without a project; Build and Pack also while a build or pack
  runs.
- `Help` shows the application name and version as a non-interactive weak
  row, then **Licenses**, which opens the [Open source](#open-source) dialog.

### Open source

A modal dialog listing the open source projects assetc is built with, in
the dialog look of [file operations](file-operations.md) (`BG_PANEL`, 1 px
`STROKE` border, 8 px corners, 24 px margin):

- Title `Open source` (20 px, `TEXT`), then `assetc is built with these open
  source projects:` (14 px, `TEXT_WEAK`).
- A four-column grid, one row per project, 14 px: the name (`TEXT`), what
  assetc uses it for, the license (both `TEXT_WEAK`) and the project's site
  as a link in `ACCENT` (opened in the default browser).
- A **Close** button at the bottom right (the dialog's Cancel look); Escape
  or a click outside the dialog closes it too.

| Project              | Used for               | License                     | Site |
|----------------------|------------------------|-----------------------------|------|
| Lucide               | icons                  | ISC                         | lucide.dev |
| Ubuntu               | typeface               | Ubuntu Font Licence 1.0     | design.ubuntu.com/font |
| Hack                 | monospace typeface     | MIT                         | sourcefoundry.org/hack |
| Noto Emoji           | emoji                  | SIL Open Font License 1.1   | fonts.google.com/noto |
| Bevy                 | application framework  | MIT or Apache-2.0           | bevy.org |
| wgpu                 | graphics; naga reads SPIR-V | MIT or Apache-2.0      | wgpu.rs |
| winit                | windowing              | Apache-2.0                  | github.com/rust-windowing/winit |
| egui                 | user interface         | MIT or Apache-2.0           | github.com/emilk/egui |
| bevy_egui            | egui integration       | MIT                         | github.com/vladbat00/bevy_egui |
| resvg                | drawing icons          | Apache-2.0 or MIT           | github.com/linebender/resvg |
| gltf                 | reading models         | MIT or Apache-2.0           | github.com/gltf-rs/gltf |
| meshoptimizer        | meshlets, levels of detail | MIT                     | meshoptimizer.org |
| meshopt-pure         | meshoptimizer in Rust  | MIT                         | github.com/qbart/meshopt-pure |
| Basis Universal      | BC encoders and decoders | Apache-2.0                | github.com/BinomialLLC/basis_universal |
| astc-encoder         | ASTC                   | Apache-2.0                  | github.com/ARM-software/astc-encoder |
| imgio                | reading images, texture encoding and decoding | Apache-2.0 | github.com/qbart/imgio |
| matma                | path curves            | MIT                         | github.com/qbart/matma |
| ttf-parser           | reading fonts          | MIT or Apache-2.0           | github.com/harfbuzz/ttf-parser |
| ab_glyph             | font atlases           | Apache-2.0                  | github.com/alexheretic/ab-glyph |
| serde and toml       | settings and schema files | MIT or Apache-2.0        | serde.rs |
| globset              | path patterns          | Unlicense or MIT            | github.com/BurntSushi/ripgrep |
| clap                 | command line           | MIT or Apache-2.0           | github.com/clap-rs/clap |
| base64               | embedded glTF data     | MIT or Apache-2.0           | github.com/marshallpierce/rust-base64 |
| webbrowser           | opening links          | MIT or Apache-2.0           | github.com/amodm/webbrowser-rs |
| BLAKE3               | hashing in Bevy, pure Rust | CC0-1.0 or Apache-2.0   | github.com/BLAKE3-team/BLAKE3 |
| ureq                 | HTTP requests to AI services | MIT or Apache-2.0     | github.com/algesten/ureq |
| rustls               | TLS                    | Apache-2.0 or ISC or MIT    | github.com/rustls/rustls |
| graviola             | TLS cryptography, pure Rust | Apache-2.0 or ISC or MIT-0 | github.com/ctz/graviola |
| webpki-roots         | trusted certificates   | CDLA-Permissive-2.0         | github.com/rustls/webpki-roots |

Links open `https://` + the site shown. The list names direct dependencies
and the fonts and icons shipped in the binary; keep it in step with
`Cargo.toml`. `blake3` is a direct dependency only to turn on its `pure`
feature, so Bevy's copy is built without C or assembly.

## File browser

Each tab shows a tree of the directory configured in `assetc.toml`
(`input` / `output`, see [`docs/spec/assetc.toml.md`](../spec/assetc.toml.md)).

- Each row: chevron (`chevron-right` / `chevron-down`, folders only), icon
  by type (see [Tree icons](#tree-icons)), name. Rows are 22 px tall, indented
  14 px per level, and highlight with `BG_HEADER` on hover. Clicking a folder
  row opens / closes it **and** selects it; clicking a file row selects it
  (see [`inspector.md`](inspector.md#selection)). In the Input tree,
  `Ctrl` / `Shift` + click select [several rows](groups.md#selecting-several-rows),
  which the context menu can [make into one asset](groups.md).
  Right-clicking an Input row opens the [file operations](file-operations.md)
  menu; dragging an Input row onto a folder [moves](file-operations.md#move)
  it, and files dropped from outside are
  [copied in](file-operations.md#dropping-files).
- **Sidecars**: a file's [`.amod`](../spec/amod.md) (`Fox.glb.amod` for
  `Fox.glb`) is listed right below that file, one level deeper, instead of in
  name order. It does not fold: the sidecar row is always shown, and the file
  has no chevron. Sidecar rows are
  dimmed: icon and name in `TEXT_WEAK`. A sidecar whose file is missing stays
  in name order, still dimmed. Sidecar rows select, rename and delete like any
  file.
- An atlas folder's settings file (`atlas.toml` directly inside a `*.atlas`
  folder, any case) is dimmed the same way, in its name order among the
  frames, with the `settings-2` icon.
- **Build marks**: see [Build marks](#build-marks).
- Folders are collapsible (collapsed by default) and listed before files;
  each group is sorted by name, case-insensitively.
- Entries whose name starts with `.` are hidden.
- Symlinks are listed as plain entries and never followed.
- Directories are scanned when the app opens, when the rescan button is
  clicked (tooltip `Rescan (Ctrl+R)`) and on `Ctrl+R` (`Cmd+R` on macOS),
  which works anywhere, like `Ctrl+Q`; there is no live file watching.
- **Keyboard**: once the left sidebar has the keys (the last mouse press
  landed in it) and no text field has focus, the arrow keys move through the
  shown tree's rows, in both tabs. The rows are the ones on screen, in order:
  folded folders' contents are skipped, sidecars count as rows.

  | Key | Action |
  |-----|--------|
  | `Up` / `Down` | Select the row above / below; with nothing selected in this tree, the first / last row. Stops at the ends. |
  | `Left` | On an open folder: close it. Otherwise select the row it is listed under (a file's folder, a sidecar's file); nothing at the top level. |
  | `Right` | On a closed folder: open it. On an open folder: select its first row. Nothing on files. |
  | `Home` / `End` | Select the first / last row. |
  | `Page Up` / `Page Down` | Move the selection by the rows that fit in the tree's view, minus one; stops at the ends. |
  | `Enter` | On a folder: open / close it. Nothing on files. |

  A row selected by key is inspected as if clicked, and the tree scrolls just
  enough to show it. Held keys repeat. Selecting a folder by key does not
  open it.
- Placeholders (weak text) instead of a tree:
  - no project: "No project open"
  - directory missing: "<path> does not exist"
  - directory empty: "Empty"
  - read error: the error message

### Build marks

After each build in the GUI, the Input tree shows what the build could not
compile, so a source broken by a change elsewhere (a schema whose struct
an asset attaches, a texture a material names) is found without reading
the status bar:

- A source that **failed** has its name (not its icon) in `CHANNEL_R`; one
  with only **warnings** in `ACCENT`. Hovering its row lists the messages,
  one per line (`error: …`, `warning: …`).
- A folder holding a marked source, at any depth, has its name marked too
  (red over orange), so marks show while it is folded; hovering lists how
  many: `2 errors, 1 warning below`.
- A failure's source is the build's (`error: <source>`): an input file, an
  atlas folder, or a model; a material made of a texture group
  (`brick/brick.*`, no `.amat`) marks its folder only. A model's sidecar
  is marked with its model.
- Selection, hover and rename look as usual; while renaming, the name is
  not colored.
- [GenAI](genai.md#results) marks a map it could not generate the same
  way, as an error.
- Marks are replaced when the next build finishes and cleared when
  `assetc.toml` is saved from the Config dialog. A rescan keeps them (an entry renamed or deleted
  since loses its mark).
- The Output tree is not marked.

### Tree icons

The icon follows the entry's type, by extension (any case):

| Entry                                         | Icon                      |
|-----------------------------------------------|---------------------------|
| environment map folder (`*.env`), HDR environment map (`exr`) | `sun-medium` |
| other folder                                  | `folder` / `folder-open`  |
| image: `png`, `jpg`, `jpeg`, `gif`, `bmp`, `tga`, `webp`, `tif`, `tiff`, `hdr`, `dds`, `atex.bin` | `image` |
| font: `ttf`, `otf`, `woff`, `woff2`, `afont.bin` | `type`                 |
| color LUT: `cube`                             | `aperture`                |
| noise / pattern: `anoise`                     | `image-play`              |
| gradient: `agradient`, `agradient.bin`        | `swatch-book`             |
| schema: `aschema`, `aschema.bin`              | `braces`                  |
| directed graph: `agraph`, `agraph.bin`        | `graph-star`              |
| data: `adata`, `adata.bin`                    | `package`                 |
| pack: `pak`                                   | `package`                 |
| tree: `atree`, `atree.bin`                    | `list-tree`               |
| atlas folder (`*.atlas`), atlas: `aatlas.bin` | `map`                     |
| palette: `apalette`, `apalette.bin`           | `palette`                 |
| material: `amat`, `amat.bin`, `acmat`, `acmat.bin` | `gem`               |
| shader: `ashader`, `ashader.bin`              | `sparkles`                |
| SPIR-V: `spv`                                 | `binary`                  |
| mesh: `gltf`, `glb`, `obj`, `amesh.bin`       | `torus`                   |
| animation: `aanim.bin`                        | `film`                    |
| per-file settings: `amod`                     | `settings-2` (dimmed)     |
| a texture's mip chain: `amipmap`              | `images` (dimmed)         |
| collider: `acollider` (dimmed), `acollider.bin` | `shield`                |
| an atlas's settings: `atlas.toml` inside a `*.atlas` folder | `settings-2` (dimmed) |
| anything else                                 | `file`                    |

## Tabs

Tabs are attached to the pane they switch, not drawn as separate buttons:

- The tab strip has `BG_BAR` background and a 1 px `STROKE` line along the
  edge facing the pane.
- The active tab is filled with the pane's color (`BG_PANEL`), covers that
  line so it flows into the pane, and has a 2 px `ACCENT` indicator on its
  outer edge.
- Inactive tabs are unfilled with `TEXT_WEAK` text/icons; hover brightens
  them to `TEXT`.
- Left sidebar tabs (horizontal): 32 px tall, 14 px text, 12 px horizontal
  padding, indicator on the top edge.
- Inspector tabs (vertical): 36 × 36 px, 18 px icon, indicator on the left
  edge.
- Disabled tabs (not applicable right now): `TEXT_WEAK` at 50% opacity, no
  hover, not clickable. The Inspector hides tabs that do not apply instead,
  see [`inspector.md`](inspector.md#tabs).

## Icons

All icons are [Lucide](https://lucide.dev) SVGs, copied unmodified from
`lucide-static` into `assets/icons/` together with Lucide's ISC `LICENSE`, and
embedded in the binary. Their `currentColor` stroke is rendered white and
tinted per use. In use: `info` (inspector tabs), `refresh-cw`
(rescan), `hammer` (build), `files` (Inspector Assets tab), `film` (Inspector Animations tab), `images` (Inspector Mipmaps tab),
`bring-to-front` (Inspector Levels of detail tab), `map-pin` (Inspector
Locators tab, compiled mesh locator toggle), `move-3d`, `rotate-3d` (locator
gizmo modes), `crosshair` (placing locators on the surface),
`flip-horizontal-2` (mirroring locators), `plus`, `trash-2`, `refresh-cw`
(adding, deleting and reverting locators), `shapes` (Inspector Shapes tab),
`paint-bucket` (Inspector Regions tab), `paintbrush`, `eraser` (painting and erasing regions),
`spline` (Inspector Paths tab, Show Paths), `shield` (Inspector Collider tab, Show Colliders, collider files), `pen-line` (drawing path
points), `x` (removing a path point), `link-2` (blended color sets), `braces` (`.aschema` files, Inspector Types tab), `graph-star` (`.agraph` files, Inspector Graph tab), `package` (`.adata` files, Inspector Instances tab), `list-tree` (`.atree` files, Inspector Tree tab), `undo-2`, `redo-2`, `align-start-vertical`, `align-center-vertical`, `align-end-vertical`, `align-start-horizontal`, `align-center-horizontal`, `align-end-horizontal`, `align-horizontal-distribute-center`, `align-vertical-distribute-center`, `magnet`, `network` (graph and tree canvas toolbar, see [`graph-layout.md`](graph-layout.md#toolbar)), `map` (atlases, Inspector Atlas tab), `gem` (`.amat` and `.amat.bin` files, Inspector Material tab), `rotate-ccw` (resetting an instance's field or a material's key), `bug` (schema problems), `settings` (schema field details), `play`, `pause` (animation timeline, curve editor playhead), `plus`, `trash-2`, `link-2`, `unlink-2` (curve editor points, joining and splitting slopes),
`database` (Inspector Properties tab), `check` (menu
toggles), `grid-3x3` (canvas tiling), `circle-small` (canvas channel icons), `box`, `globe`, `cylinder`, `torus`
(canvas 3D shapes), `palette` (LUT reference chart, Inspector Gradients and Colors tabs, `.apalette` files), `eye`, `eye-off` (LUT cube before / after, locator visibility),
`sliders-vertical` (Inspector Parameters tab), `wrench`,
`grip-horizontal`, `trash-2`, `plus` (Inspector Modifiers tab),
`grip-vertical` (LUT compare divider), `box-checker`, `box-shaded`, `box`, `squares-unite`, `image`, `boxes` (compiled mesh display modes), `loader`
(status bar), `folder`, `folder-open`, `file`, `sun-medium`, `type`,
`aperture`, `image-play`, `swatch-book` (also the Inspector Vertex colors tab), `image`, `torus`, `settings-2`, `chevron-right`, `chevron-down` (file tree,
see [Tree icons](#tree-icons)), `image` (texture assets). Two icons are assetc's own, drawn
on Lucide's `box` (same outline, stroke and license): `box-checker` (each
visible face split 2 × 2 with two opposite cells filled solid in the
outline's color, a checkerboard) and `box-shaded` (the top face filled at 90%, the left at 55%,
the right at 30%, so it reads as lit). `eye-outline` is Lucide's `eye`
without its pupil, for the canvas [Color vision](canvas.md#color-vision)
buttons, which draw their colored ban sign in its place. The logo is not a Lucide icon, see
below.

## Logo

Source: `assets/icons/pipe_logo.png` (an orange pipe splitting into three,
64 × 64 px, transparent background), embedded in the binary. The previous
logo, `assets/icons/logo.png` (anvil), stays in the repository but is not
used. At startup it is cropped to the bounding box of its visible pixels
(alpha > 8 of 255, so near-invisible noise in the margins is ignored), then resized (Lanczos3) to 16 pt tall at the window's scale factor,
keeping its aspect ratio, and shown untinted at the left of the menu bar.

## Property editor

Inspector tabs that edit values (Parameters, Modifiers) are laid out like a
property sheet, inside 8 px margins:

- **Sections**: cards with 6 px rounded corners and `BG_HEADER` fill, 8 px
  apart. The header row (28 px) has a `chevron-down` / `chevron-right` icon
  and the title (14 px, `TEXT`); clicking the chevron or title collapses /
  expands the card (open by default unless a feature says otherwise,
  remembered for the session). Cards may
  be non-collapsible: no chevron, always open. Optional header buttons sit
  after the chevron (before the title) and on the right. The body is inset
  10 px.
- **Rows**: 26 px tall, 6 px apart. The label (13 px, `TEXT_WEAK`) is
  right-aligned in a column 40% of the card width (at least 80 px); the
  control fills the rest.
- **Controls**: text and number fields, dropdowns and buttons fill the
  control column, with 4 px rounded corners and `BG_BAR` fill.
  **Sliders** take the control column minus 64 px, followed by a 56 px value
  box (a number field) 8 px to their right.

### File pickers

Wherever a texture or another file of the input is chosen from a list (a
[material](materials.md#material-tab)'s texture slots and its preview's
Lighting, a [custom material](custom-materials.md)'s textures, a
[mip level](mipmaps.md#mipmaps-tab)'s file, an
[`asset<K>`](schemas.md) field), the control is a **file picker**: a
dropdown whose list can be searched by typing.

- Closed, it looks and reads like any dropdown: the current choice,
  truncated to its width.
- Opened, it shows a **search field** (hint `Search`, focused at once, empty
  each time) above the **list**: the control's first entry (`By name: …`,
  `None`, `—`, `Studio`), then its files in their usual order. The list
  scrolls (at most 260 px tall); the field stays in place.
- **Typing** narrows the list to the entries that match and orders them best
  match first. The match is **fuzzy**:
  - an entry matches when the typed characters appear in it in that order,
    not necessarily next to each other, whatever their case (`brkn` and
    `BRICK n` match `brick/brick.n.jpg`);
  - words separated by spaces are matched one by one, in any order, and all
    have to match (`jpg rough`);
  - better matches come first: characters next to each other, at the start
    of a word (after `/`, `.`, `_`, `-`, a space, or a capital after a
    small letter) and in the file's name rather than its folders count for
    more; characters skipped between two matches count against. Of equal
    matches the shorter path comes first.
  - The characters that matched are drawn in `ACCENT`.
  - The first entry stays in the list only when it matches too. With
    nothing matching, a weak `No match`.
- One row is **marked** (an `ACCENT` outline): the first to start with and
  after every keystroke. `Down` / `Up` move the mark (the list scrolls to
  it); `Enter` chooses the marked row, as a click on any row does; `Escape`
  or a click outside closes the picker with nothing chosen.
- The current choice is drawn selected, as in any dropdown.

## Dialogs

Modal dialogs (e.g. the delete confirmation) dim the window behind them and
share one look:

- **Frame**: `BG_PANEL` fill, 1 px `STROKE` border, 8 px rounded corners,
  window shadow, 24 px inner margin; content 360 px wide.
- **Title**: 16 px, `TEXT`. **Message**: 14 px, `TEXT_WEAK`, 8 px below the
  title, wrapping.
- **Buttons**: right-aligned in one row 24 px below the message, 8 px apart,
  each at least 96 × 34 px with 6 px rounded corners and 14 px text. The
  confirming button is last (rightmost) with `ACCENT` fill and `BG_BAR`
  text; **Cancel** has `BG_HEADER` fill, a 1 px `STROKE` border and `TEXT`.
  Hovering brightens either fill.
- Escape or clicking outside the dialog cancels.

## Look

Colors live as constants in `src/theme.rs`.

Dark theme, flat panels separated by 1 px lines, single accent color for
selection and active elements. Text on an `ACCENT` fill (a selected item in
a dropdown or list, selected text in a text field) is `BG_BAR`, dark, for
contrast; a focused text field is marked by its caret
(no outline).

| Token          | Color     | Used for                              |
|----------------|-----------|---------------------------------------|
| `BG_CENTER`    | `#2B2B2D` | window clear color                    |
| `BG_PANEL`     | `#1F1F22` | sidebars                              |
| `BG_BAR`       | `#18181A` | menu bar, status bar, tab strip       |
| `BG_HEADER`    | `#252528` | section headers                       |
| `BG_HOVER`     | `#38383D` | hovered canvas items (graph nodes)    |
| `STROKE`       | `#2E2E32` | panel separators                      |
| `TEXT`         | `#D4D4D8` | regular text                          |
| `TEXT_WEAK`    | `#7A7A82` | placeholders, secondary text          |
| `ACCENT`       | `#F0883E` | selection, active tab                 |
| `CHECKER_LIGHT`| `#3A3A3E` | transparency checkerboard (light)     |
| `CHECKER_DARK` | `#2E2E32` | transparency checkerboard (dark)      |
| `CHANNEL_R`    | `#E5484D` | red channel icon                      |
| `CHANNEL_G`    | `#46A758` | green channel icon                    |
| `CHANNEL_B`    | `#3E8EED` | blue channel icon                     |

## Keybindings

`Ctrl+Q` / `Cmd+Q` quits; the arrow keys and friends move through the file
browser (see [File browser](#file-browser)); see [`KEYS.md`](../../KEYS.md).
