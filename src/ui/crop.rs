//! The 2D canvas' crop tool: the rectangle, its handles and the crop bar; see
//! docs/features/crop.md.

use std::path::{Path, PathBuf};
use std::time::SystemTime;

use bevy_egui::egui::{
    self, Align2, CursorIcon, FontId, Pos2, Rect, Response, Sense, Stroke, StrokeKind, Ui, pos2,
    vec2,
};

use crate::crop::Rect as PixelRect;
use crate::theme::{ACCENT, BG_BAR, BG_CENTER, BG_HEADER, STROKE, TEXT, TEXT_WEAK};

/// An image being cropped.
pub struct CropEdit {
    pub path: PathBuf,
    /// The file's width and height.
    size: [u32; 2],
    /// Left, top, width, height in the file's pixels.
    pub rect: PixelRect,
    drag: Option<Drag>,
    /// Saved as a PNG.
    jpeg: bool,
    /// Has mip level files by name.
    mips: bool,
    /// The file's modification time when cropping started.
    modified: Option<SystemTime>,
}

/// What a left drag moves.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Grab {
    /// Left, top, right, bottom.
    Edges([bool; 4]),
    Move,
    New,
}

struct Drag {
    grab: Grab,
    /// The rectangle when the drag started.
    rect: PixelRect,
    /// Where it started, in pixels.
    from: [f32; 2],
}

/// How cropping ended this frame.
pub enum CropEnd {
    Apply(PixelRect),
    Cancel,
}

fn modified(path: &Path) -> Option<SystemTime> {
    std::fs::metadata(path).and_then(|m| m.modified()).ok()
}

impl CropEdit {
    /// Starts cropping the image at `path`, the whole image chosen.
    pub fn start(path: &Path) -> Result<Self, String> {
        let size = crate::crop::size(path)?;
        Ok(Self {
            path: path.to_path_buf(),
            size,
            rect: [0, 0, size[0], size[1]],
            drag: None,
            jpeg: crate::crop::is_jpeg(path),
            mips: !crate::mipmap::named_files(path).is_empty(),
            modified: modified(path),
        })
    }

    /// The file changed on disk since cropping started.
    pub fn stale(&self) -> bool {
        modified(&self.path) != self.modified
    }

    fn whole(&self) -> bool {
        self.rect == [0, 0, self.size[0], self.size[1]]
    }

    /// What pressing at `p` grabs, the rectangle shown at `r`: inside the whole image there
    /// is nothing to move, so it draws a new rectangle.
    fn grab_at(&self, r: Rect, p: Pos2) -> Grab {
        match grab_at(r, p) {
            Grab::Move if self.whole() => Grab::New,
            grab => grab,
        }
    }
}

/// `rect` after a drag of `grab` from `from` to `to` (pixels) in a `size` image: edges on
/// whole pixels, inside the image, at least 1 × 1.
fn dragged(grab: Grab, rect: PixelRect, from: [f32; 2], to: [f32; 2], size: [u32; 2]) -> PixelRect {
    let [x, y, w, h] = rect.map(i64::from);
    let size = size.map(i64::from);
    let delta = [0, 1].map(|a| (to[a] - from[a]).round() as i64);
    match grab {
        Grab::Move => [
            (x + delta[0]).clamp(0, size[0] - w) as u32,
            (y + delta[1]).clamp(0, size[1] - h) as u32,
            rect[2],
            rect[3],
        ],
        Grab::Edges([left, top, right, bottom]) => {
            let (mut x0, mut y0, mut x1, mut y1) = (x, y, x + w, y + h);
            if left {
                x0 = (x0 + delta[0]).clamp(0, x1 - 1);
            }
            if right {
                x1 = (x1 + delta[0]).clamp(x0 + 1, size[0]);
            }
            if top {
                y0 = (y0 + delta[1]).clamp(0, y1 - 1);
            }
            if bottom {
                y1 = (y1 + delta[1]).clamp(y0 + 1, size[1]);
            }
            [x0, y0, x1 - x0, y1 - y0].map(|v| v as u32)
        }
        Grab::New => {
            let span = |a: usize| {
                let at = |p: f32| (p.round() as i64).clamp(0, size[a]);
                let (p, q) = (at(from[a]), at(to[a]));
                let (mut lo, mut hi) = (p.min(q), p.max(q));
                if hi == lo {
                    if hi < size[a] {
                        hi += 1;
                    } else {
                        lo -= 1;
                    }
                }
                (lo as u32, (hi - lo) as u32)
            };
            let ((x, w), (y, h)) = (span(0), span(1));
            [x, y, w, h]
        }
    }
}

const HANDLE: f32 = 8.0;
const HANDLE_REACH: f32 = 6.0;
const BORDER_REACH: f32 = 4.0;

/// The handles of `r`: (center, the edges it moves: left, top, right, bottom).
fn handles(r: Rect) -> [(Pos2, [bool; 4]); 8] {
    let (c, [l, t, rt, b]) = (r.center(), [r.left(), r.top(), r.right(), r.bottom()]);
    [
        (pos2(l, t), [true, true, false, false]),
        (pos2(rt, t), [false, true, true, false]),
        (pos2(rt, b), [false, false, true, true]),
        (pos2(l, b), [true, false, false, true]),
        (pos2(c.x, t), [false, true, false, false]),
        (pos2(rt, c.y), [false, false, true, false]),
        (pos2(c.x, b), [false, false, false, true]),
        (pos2(l, c.y), [true, false, false, false]),
    ]
}

/// What pressing at `p` grabs, the rectangle shown at `r` (canvas points).
fn grab_at(r: Rect, p: Pos2) -> Grab {
    if let Some((_, edges)) = handles(r)
        .into_iter()
        .find(|(h, _)| (h.x - p.x).abs() <= HANDLE_REACH && (h.y - p.y).abs() <= HANDLE_REACH)
    {
        return Grab::Edges(edges);
    }
    let along_x = (r.left() - BORDER_REACH..=r.right() + BORDER_REACH).contains(&p.x);
    let along_y = (r.top() - BORDER_REACH..=r.bottom() + BORDER_REACH).contains(&p.y);
    let edges = [
        along_y && (p.x - r.left()).abs() <= BORDER_REACH,
        along_x && (p.y - r.top()).abs() <= BORDER_REACH,
        along_y && (p.x - r.right()).abs() <= BORDER_REACH,
        along_x && (p.y - r.bottom()).abs() <= BORDER_REACH,
    ];
    if edges.contains(&true) {
        Grab::Edges(edges)
    } else if r.contains(p) {
        Grab::Move
    } else {
        Grab::New
    }
}

fn cursor(grab: Grab) -> CursorIcon {
    match grab {
        Grab::Edges([true, true, ..] | [false, false, true, true]) => CursorIcon::ResizeNwSe,
        Grab::Edges([false, true, true, false] | [true, false, false, true]) => {
            CursorIcon::ResizeNeSw
        }
        Grab::Edges([true, ..] | [_, _, true, _]) => CursorIcon::ResizeHorizontal,
        Grab::Edges(_) => CursorIcon::ResizeVertical,
        Grab::Move => CursorIcon::Move,
        Grab::New => CursorIcon::Crosshair,
    }
}

/// Draws the crop over the image shown at `shown` in the canvas `canvas` and handles its
/// input (`response` is the canvas'). Returns how it ended, if it did.
pub fn crop_view(
    ui: &mut Ui,
    canvas: Rect,
    shown: Rect,
    edit: &mut CropEdit,
    response: &Response,
) -> Option<CropEnd> {
    let scale = vec2(
        shown.width() / edit.size[0] as f32,
        shown.height() / edit.size[1] as f32,
    );
    let to_pixels = |p: Pos2| {
        let v = (p - shown.min) / scale;
        [v.x, v.y]
    };
    let screen = |r: PixelRect| {
        Rect::from_min_size(
            shown.min + vec2(r[0] as f32, r[1] as f32) * scale,
            vec2(r[2] as f32, r[3] as f32) * scale,
        )
    };

    // Dragging.
    let pointer = ui.input(|i| i.pointer.latest_pos());
    if response.drag_started_by(egui::PointerButton::Primary)
        && let Some(origin) = ui.input(|i| i.pointer.press_origin())
    {
        edit.drag = Some(Drag {
            grab: edit.grab_at(screen(edit.rect), origin),
            rect: edit.rect,
            from: to_pixels(origin),
        });
    }
    if let Some(drag) = &edit.drag {
        if response.dragged_by(egui::PointerButton::Primary)
            && let Some(p) = pointer
        {
            edit.rect = dragged(drag.grab, drag.rect, drag.from, to_pixels(p), edit.size);
        }
        if !ui.input(|i| i.pointer.primary_down()) {
            edit.drag = None;
        }
    }
    let hover = match (&edit.drag, pointer) {
        (Some(drag), _) => Some(drag.grab),
        (None, Some(p)) if response.hovered() => Some(edit.grab_at(screen(edit.rect), p)),
        _ => None,
    };
    if let Some(grab) = hover {
        ui.ctx().set_cursor_icon(cursor(grab));
    }

    // The rectangle: the rest covered, the border and handles.
    let painter = ui.painter_at(canvas);
    let r = screen(edit.rect);
    let shade = BG_CENTER.gamma_multiply(0.7);
    for cover in [
        Rect::from_min_max(shown.min, pos2(shown.right(), r.top())),
        Rect::from_min_max(pos2(shown.left(), r.bottom()), shown.max),
        Rect::from_min_max(pos2(shown.left(), r.top()), pos2(r.left(), r.bottom())),
        Rect::from_min_max(pos2(r.right(), r.top()), pos2(shown.right(), r.bottom())),
    ] {
        if cover.is_positive() {
            painter.rect_filled(cover, 0.0, shade);
        }
    }
    painter.rect_stroke(r, 0.0, Stroke::new(1.0, ACCENT), StrokeKind::Middle);
    for (center, _) in handles(r) {
        let handle = Rect::from_center_size(center, vec2(HANDLE, HANDLE));
        painter.rect(
            handle,
            0.0,
            ACCENT,
            Stroke::new(1.0, BG_BAR),
            StrokeKind::Outside,
        );
    }

    let mut end = crop_bar(ui, canvas, edit);
    if ui.rect_contains_pointer(canvas) && ui.memory(|m| m.focused().is_none()) {
        ui.input(|i| {
            if i.key_pressed(egui::Key::Escape) {
                end = Some(CropEnd::Cancel);
            } else if i.key_pressed(egui::Key::Enter) && !edit.whole() {
                end = Some(CropEnd::Apply(edit.rect));
            }
        });
    }
    end
}

/// `[ 256 × 128 at 10, 20 ][ Cancel ][ Apply ]` in the bottom-left corner, with its notes.
fn crop_bar(ui: &mut Ui, canvas: Rect, edit: &CropEdit) -> Option<CropEnd> {
    const HEIGHT: f32 = 28.0;
    let font = FontId::proportional(13.0);
    let [x, y, w, h] = edit.rect;
    let labels = [
        format!("{w} × {h} at {x}, {y}"),
        "Cancel".to_string(),
        "Apply".to_string(),
    ];
    let widths = labels.each_ref().map(|label| {
        ui.painter()
            .layout_no_wrap(label.clone(), font.clone(), TEXT)
            .size()
            .x
            + 16.0
    });
    let total: f32 = widths.iter().sum();
    let bar = Rect::from_min_size(
        canvas.left_bottom() + vec2(8.0, -HEIGHT - 8.0),
        vec2(total, HEIGHT),
    );
    let painter = ui.painter_at(canvas);
    painter.rect(
        bar,
        0.0,
        BG_BAR,
        Stroke::new(1.0, STROKE),
        StrokeKind::Inside,
    );
    let mut end = None;
    let mut left = bar.left();
    for (i, (label, width)) in labels.iter().zip(widths).enumerate() {
        let rect = Rect::from_min_size(pos2(left, bar.top()), vec2(width, HEIGHT));
        left += width;
        // Covers the whole bar so pressing on it never reaches the canvas.
        let response = ui.interact(rect, ui.id().with(("crop_bar", i)), Sense::click_and_drag());
        let enabled = match i {
            0 => false,
            1 => true,
            _ => !edit.whole(),
        };
        if enabled && response.hovered() {
            painter.rect_filled(rect.shrink(1.0), 0.0, BG_HEADER);
        }
        let color = if i == 2 && !enabled { TEXT_WEAK } else { TEXT };
        painter.text(
            rect.center(),
            Align2::CENTER_CENTER,
            label,
            font.clone(),
            color,
        );
        if enabled && response.clicked() {
            end = Some(if i == 1 {
                CropEnd::Cancel
            } else {
                CropEnd::Apply(edit.rect)
            });
        }
    }

    let mut notes = Vec::new();
    if edit.jpeg {
        let stem = edit.path.file_stem().unwrap_or_default().to_string_lossy();
        notes.push(format!("JPEG can't be written: saved as {stem}.png"));
    }
    if edit.mips {
        notes.push("Mip level files are not cropped".to_string());
    }
    let mut bottom = bar.top() - 4.0;
    for note in notes.iter().rev() {
        let galley = painter.layout_no_wrap(note.clone(), FontId::proportional(12.0), TEXT_WEAK);
        let plate = Rect::from_min_size(
            pos2(bar.left(), bottom - galley.size().y - 6.0),
            galley.size() + vec2(16.0, 6.0),
        );
        painter.rect_filled(plate, 0.0, BG_BAR);
        painter.galley(plate.min + vec2(8.0, 3.0), galley, TEXT_WEAK);
        bottom = plate.top();
    }
    end
}

#[cfg(test)]
mod tests {
    use super::*;

    const SIZE: [u32; 2] = [100, 50];

    #[test]
    fn edges_snap_and_stop_short_of_each_other() {
        let rect = [10, 10, 20, 20];
        let right = Grab::Edges([false, false, true, false]);
        assert_eq!(
            dragged(right, rect, [30.0, 5.0], [35.4, 9.0], SIZE),
            [10, 10, 25, 20]
        );
        // Past the left edge: one pixel wide; past the image: its edge.
        assert_eq!(
            dragged(right, rect, [30.0, 0.0], [0.0, 0.0], SIZE),
            [10, 10, 1, 20]
        );
        assert_eq!(
            dragged(right, rect, [30.0, 0.0], [500.0, 0.0], SIZE),
            [10, 10, 90, 20]
        );
        let top_left = Grab::Edges([true, true, false, false]);
        assert_eq!(
            dragged(top_left, rect, [10.0, 10.0], [4.6, -3.0], SIZE),
            [5, 0, 25, 30]
        );
    }

    #[test]
    fn moving_stays_inside() {
        let rect = [10, 10, 20, 20];
        assert_eq!(
            dragged(Grab::Move, rect, [0.0, 0.0], [3.0, 2.0], SIZE),
            [13, 12, 20, 20]
        );
        assert_eq!(
            dragged(Grab::Move, rect, [0.0, 0.0], [500.0, -50.0], SIZE),
            [80, 0, 20, 20]
        );
    }

    #[test]
    fn new_rectangles_go_either_way() {
        let rect = [0, 0, 100, 50];
        assert_eq!(
            dragged(Grab::New, rect, [40.2, 30.0], [10.0, 5.0], SIZE),
            [10, 5, 30, 25]
        );
        // A click-sized drag is 1 × 1; at the far edge it grows inward.
        assert_eq!(
            dragged(Grab::New, rect, [100.0, 50.0], [100.0, 60.0], SIZE),
            [99, 49, 1, 1]
        );
    }

    #[test]
    fn presses_grab_handles_borders_inside_and_outside() {
        let r = Rect::from_min_max(pos2(100.0, 100.0), pos2(200.0, 160.0));
        assert_eq!(
            grab_at(r, pos2(103.0, 98.0)),
            Grab::Edges([true, true, false, false])
        );
        assert_eq!(
            grab_at(r, pos2(150.0, 161.0)),
            Grab::Edges([false, false, false, true])
        );
        assert_eq!(
            grab_at(r, pos2(198.0, 120.0)),
            Grab::Edges([false, false, true, false])
        );
        assert_eq!(grab_at(r, pos2(150.0, 130.0)), Grab::Move);
        assert_eq!(grab_at(r, pos2(50.0, 50.0)), Grab::New);
        assert_eq!(
            cursor(Grab::Edges([false, true, true, false])),
            CursorIcon::ResizeNeSw
        );
    }
}
