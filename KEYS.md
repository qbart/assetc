# Keys

Keyboard and mouse bindings in the assetc GUI. Keys only act when no text
field has focus, except the global ones. The file browser's keys act only
after the last mouse press landed in the left sidebar; a graph's keys only
after it landed in the canvas.

## Global

See [`docs/features/gui.md`](docs/features/gui.md#menus).

| Input                         | Action |
|-------------------------------|--------|
| `Ctrl+Q` (`Cmd+Q` on macOS)   | Quit   |
| `Ctrl+B` (`Cmd+B` on macOS)   | Build (see [`docs/features/build.md`](docs/features/build.md#gui)) |
| `Ctrl+Shift+B` (`Cmd+Shift+B` on macOS) | Build and pack (see [`docs/features/pack.md`](docs/features/pack.md#gui)) |
| `Ctrl+,` (`Cmd+,` on macOS)   | Open the Config dialog (see [`docs/features/config.md`](docs/features/config.md)) |
| `Ctrl+R` (`Cmd+R` on macOS)   | Rescan the Input and Output trees |

## Config dialog

See [`docs/features/config.md`](docs/features/config.md).

| Input              | Action |
|--------------------|--------|
| `Ctrl+S` (`Cmd+S`) | Save (when the file has no problem) |
| `Escape`           | Close without saving; while naming a new target: cancel the name |
| `Enter`            | While naming a new target: add it |

## File browser

See [`docs/features/gui.md`](docs/features/gui.md#file-browser) and
[`docs/features/file-operations.md`](docs/features/file-operations.md). All
keys act after a mouse press in the left sidebar; the arrow keys, `Home`,
`End`, `Page Up`, `Page Down` and `Enter` in both the Input and Output
trees, the others in the Input tree only.

| Input           | Action                                     |
|-----------------|--------------------------------------------|
| `Up` / `Down`   | Select the row above / below (nothing selected: the first / last row) |
| `Left`          | Close the open folder, else select the row it is listed under |
| `Right`         | Open the closed folder, else select an open folder's first row |
| `Home` / `End`  | Select the first / last row                |
| `Page Up` / `Page Down` | Move the selection by a page of rows |
| `Enter`         | On a folder: open / close it; while renaming: commit |
| Right click     | File operations menu                       |
| `Ctrl` + click (`Cmd` on macOS) | Input tree: add the row to the selection or take it out (see [`docs/features/groups.md`](docs/features/groups.md#selecting-several-rows)) |
| `Shift` + click | Input tree: select the rows from the selected row to the clicked one |
| `F2`            | Rename the selected entry (after a press in the sidebar) |
| `Delete`        | Delete the selected entry, asks first (after a press in the sidebar) |
| `Escape`        | While renaming: cancel; while dragging a row: cancel the move; with several rows selected: keep only the selected row |
| Drag a row onto a folder | Move it there with its companions, fixing paths; a selected row moves every selected row |
| Drop files from outside | Copy them into the folder under the pointer (or the selected one) |

## Canvas (2D)

Active while the pointer is over the canvas (see
[`docs/features/canvas.md`](docs/features/canvas.md#controls)).

| Input                                  | Action                           |
|----------------------------------------|----------------------------------|
| Scroll wheel                           | Zoom around the pointer          |
| `Ctrl` + scroll, pinch                 | Zoom around the pointer          |
| Right drag                             | Pan                              |
| Double-click                           | Fit image to the canvas          |

While cropping an image (see [`docs/features/crop.md`](docs/features/crop.md)):

| Input                                  | Action                           |
|----------------------------------------|----------------------------------|
| Left drag on a handle or the border    | Move that corner or edge         |
| Left drag inside the rectangle         | Move the rectangle (the whole image: draw a new one) |
| Left drag elsewhere                    | Draw a new rectangle             |
| `Enter`                                | Apply the crop (saves the file)  |
| `Escape`                               | Cancel the crop                  |

## Canvas (3D)

Active while the pointer is over the canvas (see
[`docs/features/canvas.md`](docs/features/canvas.md#3d-controls)).

| Input                                  | Action                           |
|----------------------------------------|----------------------------------|
| Middle drag                            | Orbit the camera                 |
| `Shift` + middle drag                  | Pan the camera                   |
| Scroll wheel, pinch                    | Move the camera closer / farther |
| Double-click                           | Reset the camera                 |
| Left drag on the orientation gizmo     | Orbit the camera                 |
| Left click on an orientation gizmo dot | Orthographic view along that axis (`+X`, `−X`, …; the shown one again: its opposite) |
| `Numpad 1`                             | Orthographic view from `+X`      |
| `Numpad 3`                             | Orthographic view from `+Y` (above) |
| `Numpad 7`                             | Orthographic view from `+Z` (front) |
| `Numpad 9`                             | View from the opposite side      |
| `Numpad 4` / `Numpad 6`                | Orbit left / right by 15°        |
| `Numpad 8` / `Numpad 2`                | Orbit up / down by 15°           |

On a model (see [`docs/features/locators.md`](docs/features/locators.md#3d-view)):

| Input                                  | Action                                       |
|----------------------------------------|----------------------------------------------|
| Left click on a locator                | Choose it (unfolds its card)                 |
| Left click elsewhere (no drag)         | Choose none; while placing, add a locator where the model is hit |
| Left drag on a gizmo handle            | Move / rotate the chosen locator (not while an animation plays) |
| `W`                                    | Gizmo: Move (again: off); with the Paths tab, on the chosen path point; with the Vertex colors tab, on the chosen gradient end |
| `E`                                    | Gizmo: Rotate (again: off); nothing with the Paths or Vertex colors tab |
| `S`                                    | Arm Place on surface                         |
| `Escape`                               | Gizmo off, disarm Place on surface, stop painting or erasing (regions and texture paints), stop drawing path points |
| Left click on a path point             | Choose that path and point (unfolds its card) |
| Left click on a gradient end           | Choose that end (From or To) of the chosen color set |

While a region paints (see [`docs/features/regions.md`](docs/features/regions.md#painting)):

| Input                                  | Action                                       |
|----------------------------------------|----------------------------------------------|
| Left drag / click on the model         | Paint (Paint on) or erase (Erase on) triangles |
| `Shift` + left drag / click            | The other one: erase while painting, paint while erasing |
| Middle drag                            | Orbit the camera                             |

On the animation timeline (see [`docs/features/animation-events.md`](docs/features/animation-events.md#timeline)):

| Input                                  | Action                                       |
|----------------------------------------|----------------------------------------------|
| `Space` (pointer over the timeline)    | Play / pause                                 |
| `,` / `.`                              | Pause and step back / forward to the previous / next 0.01 s |
| `Shift` + `,` / `.`                    | The same by 0.001 s                          |
| `E`                                    | Toggle an event at the playhead (delete the one there, or add one) |
| Left press / drag on the ruler         | Move the playhead there (pauses)             |
| Left press on an event marker          | Choose that event                            |
| Left drag on an event marker           | Move the event in time                       |
| Double-click on the track              | Add an event there                           |
| Double-click on an event marker        | Delete the event                             |

In a schema's editor (see [`docs/features/schemas.md`](docs/features/schemas.md#defaults)):

| Input                                  | Action                                       |
|----------------------------------------|----------------------------------------------|
| Double-click on a colour default's swatch | Open the color picker                     |
| Double-click on a curve default's preview | Open the curve editor                     |
| Double-click on a gradient default's preview | Open the gradient editor               |
| Left drag on a group's handle          | Move the group (fields fold meanwhile)       |
| Left drag on a field's handle          | Move the field within its group              |
| Left drag on a list item's handle      | Move the item within a list default          |

In a data file's editor (see [`docs/features/instances.md`](docs/features/instances.md)):

| Input                                  | Action                                       |
|----------------------------------------|----------------------------------------------|
| Left drag on an instance's handle (Instances tab) | Move the instance                 |
| Left drag on a list item's handle      | Move the item within the list                |
| Double-click on a colour swatch, curve or gradient preview | Open its editor          |

In a curve editor (see [`docs/features/curves.md`](docs/features/curves.md#editing)); keys
act while the pointer is over the editor:

| Input                                  | Action                                       |
|----------------------------------------|----------------------------------------------|
| Left press / drag on a point           | Choose it / move it                          |
| Left press on empty plot               | Choose none                                  |
| Left drag on a tangent handle          | Rotate that slope (joined: both)             |
| `Shift` + drag on a tangent handle     | Split the slopes, then rotate this one       |
| Double-click on empty plot             | Add a point on the curve there               |
| Double-click on a point                | Delete it (not the first, last, or one of two) |
| `[` / `]`                              | Previous / next point (wrapping)             |
| `Home` / `End`                         | First / last point                           |
| `S`                                    | Split / join the chosen point's slopes       |
| `A`                                    | Add a point after the chosen one             |
| `Delete` / `X`                         | Delete the chosen point                      |
| `Space`                                | Pause / resume the playhead                  |
| `Escape`, click outside                | Close the editor                             |

On a directed graph (see [`docs/features/graphs.md`](docs/features/graphs.md#canvas)):

| Input                                  | Action                                       |
|----------------------------------------|----------------------------------------------|
| Scroll wheel                           | Zoom around the pointer                      |
| Right or middle drag                   | Pan                                          |
| Right double-click                     | Fit the graph                                |
| Left press / drag on a node's body     | Choose it / move it (with the other selected nodes) |
| `Ctrl` + left press on a node (`Cmd` on macOS) | Add it to the selection or take it out (see [`docs/features/graph-layout.md`](docs/features/graph-layout.md#selection)) |
| Left drag on empty grid                | Select the nodes in a box (`Ctrl`: add them) |
| `Ctrl+A` (`Cmd+A`)                     | Select every node                            |
| `Escape`                               | Select only the chosen node                  |
| `Shift` while moving or adding a node  | Snap its center to 0.25                      |
| Left drag from a node's rim onto a node | Add an edge (onto the same node: a loop)    |
| `Delete` / `X`                         | Remove the selected nodes (with their edges) or the chosen edge |
| `Ctrl+Z` (`Cmd+Z`)                     | Undo (see [`docs/features/graph-layout.md`](docs/features/graph-layout.md#undo)) |
| `Ctrl+Shift+Z`, `Ctrl+Y` (`Cmd+Shift+Z`) | Redo                                       |
| `Escape` with the Layout panel open    | Close it                                     |
| Double-click on a node                 | Edit its label in place                      |
| Double-click on an edge                | Edit its label in place                      |
| `Enter` / `Escape` while editing a label | Keep / drop the new label                  |
| Left click on an edge                  | Choose it                                    |
| Left drag on an edge's start or tip    | Detach that end: drop on a node to attach it there, on empty grid to remove the edge |
| Left click on empty grid               | Choose nothing                               |
| Double-click on empty grid             | Add a node there                             |

On a tree (see [`docs/features/trees.md`](docs/features/trees.md#canvas)), as on a directed graph, except:

| Input                                  | Action                                       |
|----------------------------------------|----------------------------------------------|
| Left drag from a node's rim onto empty grid | Add a child there                       |
| Left drag from a node's rim onto a node | Move that node (and what is under it) under this one |
| Double-click on empty grid             | Add a child of the chosen node (or the root) |
| `Delete` / `X`                         | Remove the selected nodes and what is under them |

On a compiled animation's timeline (see [`docs/features/models.md`](docs/features/models.md#compiled-animation-preview)):

| Input                                  | Action                                       |
|----------------------------------------|----------------------------------------------|
| `Space` (pointer over the timeline)    | Play / pause                                 |
| `,` / `.`                              | Pause and step back / forward to the previous / next 0.01 s |
| `Shift` + `,` / `.`                    | The same by 0.001 s                          |
| Left press / drag on the ruler         | Move the playhead there (pauses)             |

While a texture paint paints (see [`docs/features/texture-paint.md`](docs/features/texture-paint.md#painting)):

| Input                                  | Action                                       |
|----------------------------------------|----------------------------------------------|
| Left drag / click on the model         | Paint (Paint on) or erase (Erase on) texels under the brush |
| `Shift` + left drag / click            | The other one: erase while painting, paint while erasing |
| Left button held on the model (Weights mode) | Build weight up under the brush (Paint on) or take it away (Erase on) for as long as it is held |
| Middle drag                            | Orbit the camera                             |

While a distance point is picked (see [`docs/features/texture-paint.md`](docs/features/texture-paint.md#picking-the-point)):

| Input                                  | Action                                       |
|----------------------------------------|----------------------------------------------|
| Left click / drag on the model         | Put the point there and measure from it      |
| Middle drag                            | Orbit the camera                             |

While a path draws (see [`docs/features/paths.md`](docs/features/paths.md#drawing)):

| Input                                  | Action                                       |
|----------------------------------------|----------------------------------------------|
| Left click on the model                | Add a point there, after the chosen one      |
| Left drag on the model                 | Add a point every 24 px along the stroke     |
| Middle drag                            | Orbit the camera                             |

## File pickers

A dropdown that chooses a texture or another file (see
[`docs/features/gui.md`](docs/features/gui.md#file-pickers)), while open:

| Input              | Action                                             |
|--------------------|----------------------------------------------------|
| Typing             | Narrow the list to fuzzy matches, best first       |
| `Down` / `Up`      | Mark the next / previous row                       |
| `Enter`            | Choose the marked row                              |
| `Escape`           | Close without choosing                             |

## Canvas (color LUT)

See [`docs/features/lut.md`](docs/features/lut.md#views).

| View    | Input              | Action                              |
|---------|--------------------|-------------------------------------|
| Compare | Left click / drag  | Move the before / after divider     |
| Cube    | as Canvas (3D)     | Orbit, move closer / farther, reset |
| Cube    | Hold `Space`       | Show Before (untransformed cube)    |

## Demo

The [demo](docs/features/demo.md) app (`cargo run -p assetc-demo`), not the
assetc GUI.

| Input                       | Action                                   |
|-----------------------------|------------------------------------------|
| `1`–`7`, click on a tab     | Show that scene                          |
| `Tab` / `Shift+Tab`         | Next / previous scene                    |
| Left drag (3D scenes)       | Orbit the camera                         |
| Scroll wheel                | 3D scenes: move closer / farther; 2D scenes: scroll up / down |
| `Shift` + scroll wheel, horizontal wheel (2D scenes) | Scroll left / right |
| `PageUp` / `PageDown` (2D scenes) | Scroll one page up / down             |
| `Home` / `End` (2D scenes)  | Scroll to the top / bottom               |
| Drag a scrollbar thumb, click its track (2D scenes) | Scroll; one page toward the click |
| `Space` (Models)            | Next animation clip                      |
| `Escape`                    | Quit                                     |

