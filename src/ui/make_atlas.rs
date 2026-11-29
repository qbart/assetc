//! The Make Atlas dialog: an atlas folder from selected images; see
//! docs/features/groups.md#make-atlas.

use bevy_egui::egui::{self, Align, ComboBox, Frame, Layout, RichText, Stroke, TextEdit, vec2};

use super::config_dialog::dialog_button;
use super::make_material::{End, fixed};
use crate::atlas::Packing;
use crate::groups::AtlasPlan;
use crate::theme::{BG_PANEL, CHANNEL_R, STROKE, TEXT, TEXT_WEAK};

const WIDTH: f32 = 560.0;

/// Shows the dialog; `input` is the input directory, for where the atlas goes.
pub fn show(ctx: &egui::Context, plan: &mut AtlasPlan, input: &std::path::Path) -> End {
    let frame = Frame::window(&ctx.global_style())
        .fill(BG_PANEL)
        .stroke(Stroke::new(1.0, STROKE))
        .corner_radius(8)
        .inner_margin(24);
    let mut end = End::Open;
    let modal = egui::Modal::new(egui::Id::new("make_atlas"))
        .frame(frame)
        .show(ctx, |ui| {
            ui.set_width(WIDTH);
            ui.label(RichText::new("Make Atlas").size(16.0).color(TEXT));
            ui.add_space(12.0);
            fields(ui, plan, input);
            let problems = plan.problems();
            if !problems.is_empty() {
                ui.add_space(8.0);
                for problem in &problems {
                    ui.label(RichText::new(problem).size(13.0).color(CHANNEL_R));
                }
            }
            ui.add_space(24.0);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                if dialog_button(ui, "Make Atlas", true, problems.is_empty()).clicked() {
                    end = End::Make;
                }
                if dialog_button(ui, "Cancel", false, true).clicked() {
                    end = End::Cancel;
                }
            });
        });
    if end == End::Open && modal.should_close() {
        end = End::Cancel;
    }
    end
}

fn label(text: &str) -> RichText {
    RichText::new(text).size(13.0).color(TEXT)
}

fn weak(text: &str) -> RichText {
    RichText::new(text).size(13.0).color(TEXT_WEAK)
}

fn fields(ui: &mut egui::Ui, plan: &mut AtlasPlan, input: &std::path::Path) {
    ui.horizontal(|ui| {
        fixed(ui, 96.0, label("Name"));
        ui.add(
            TextEdit::singleline(&mut plan.name)
                .desired_width(WIDTH - 104.0)
                .font(egui::FontId::proportional(13.0)),
        );
    });
    ui.add_space(6.0);
    ui.horizontal(|ui| {
        fixed(ui, 96.0, label("Packing"));
        ComboBox::from_id_salt("make_atlas_packing")
            .width(120.0)
            .selected_text(plan.packing.name())
            .show_ui(ui, |ui| {
                for p in Packing::ALL {
                    ui.selectable_value(&mut plan.packing, p, p.name());
                }
            });
    });
    if plan.pads() {
        ui.add_space(6.0);
        ui.checkbox(&mut plan.pad, label("Pad frame numbers"));
    }
    ui.add_space(12.0);
    egui::ScrollArea::vertical()
        .max_height(280.0)
        .auto_shrink([false, true])
        .show(ui, |ui| {
            egui::Grid::new("make_atlas_frames")
                .num_columns(3)
                .spacing(vec2(12.0, 6.0))
                .show(ui, |ui| {
                    for (index, (file, name)) in plan.frames().into_iter().enumerate() {
                        fixed(ui, 32.0, weak(&index.to_string()));
                        let frame = crate::build::strip_extension(&name);
                        fixed(ui, 220.0, label(frame)).on_hover_text(&name);
                        let before = file
                            .file_name()
                            .map(|n| n.to_string_lossy().into_owned())
                            .unwrap_or_default();
                        if before != name {
                            ui.add(egui::Label::new(weak(&format!("was {before}"))).truncate());
                        } else {
                            ui.label("");
                        }
                        ui.end_row();
                    }
                });
        });
    ui.add_space(12.0);
    let goes = plan
        .folder()
        .strip_prefix(input)
        .map(|p| p.to_string_lossy().replace('\\', "/"))
        .unwrap_or_else(|_| plan.folder().to_string_lossy().into_owned());
    ui.add(egui::Label::new(weak(&format!("Goes to {goes}"))).truncate());
}
