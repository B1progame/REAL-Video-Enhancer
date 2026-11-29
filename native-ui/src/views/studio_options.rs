//! The Studio's output location and per-render options.

use eframe::egui::{self, Color32, RichText, Sense, Stroke, Vec2};
use serde_json::{Value, json};

use crate::{
    NativeApp, RUNTIME_PAGE, backend_is_installed,
    ui::{art, components, icons, theme},
};

pub const BACKENDS: [&str; 3] = ["pytorch", "ncnn", "tensorrt"];
pub const BACKEND_NAMES: [&str; 3] = ["PyTorch", "NCNN", "TensorRT"];
/// Picture and short purpose for each backend, in the same order.
const BACKEND_STYLE: [(&str, &str); 3] = [
    ("upscale", "Most models"),
    ("interpolate", "Vulkan, any GPU"),
    ("deblur", "Fastest on NVIDIA"),
];

/// Which backends can be chosen. Everything stays selectable until the engine
/// has reported what is installed.
pub fn usable_backends(available: &Value) -> [bool; 3] {
    let known = available.as_array().is_some_and(|list| !list.is_empty());
    BACKENDS.map(|name| !known || backend_is_installed(available, name))
}

/// Keep the wanted backend if it works, otherwise the first one that does.
pub fn pick_backend(available: &Value, wanted: &str) -> String {
    if usable_backends(available)
        .iter()
        .zip(BACKENDS)
        .any(|(usable, name)| *usable && name == wanted)
    {
        return wanted.to_owned();
    }
    BACKENDS
        .iter()
        .find(|name| backend_is_installed(available, name))
        .map_or_else(|| wanted.to_owned(), |name| (*name).to_owned())
}

/// One selectable backend. Missing ones are greyed out and lead to Runtime.
fn backend_tile(ui: &mut egui::Ui, index: usize, usable: bool, selected: bool) -> egui::Response {
    let palette = components::palette_of(ui);
    let (picture, purpose) = BACKEND_STYLE[index];
    let tone = if usable {
        [palette.accent, palette.accent_alt, palette.warning][index]
    } else {
        Color32::from_gray(128)
    };
    let id = egui::Id::unique(("backend-tile", index));
    let lit = ui
        .ctx()
        .animate_bool_with_time(id, selected, ui.style().animation_time);
    let frame = egui::Frame::new()
        .fill(if selected {
            palette.accent.gamma_multiply(0.14 * lit)
        } else {
            palette.elevated.gamma_multiply(0.5)
        })
        .stroke(Stroke::new(
            if selected { 1.6 } else { 1.0 },
            if selected {
                palette.accent
            } else {
                palette.border
            },
        ))
        .corner_radius(theme::control_radius() + 4)
        .inner_margin(egui::Margin::same(10))
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.scope(|ui| {
                if !usable {
                    ui.multiply_opacity(0.45);
                }
                art::banner(ui, picture, tone, 46.0);
                ui.label(
                    RichText::new(BACKEND_NAMES[index])
                        .font(theme::title_font(14.0))
                        .color(palette.text),
                );
                ui.add(
                    egui::Label::new(RichText::new(purpose).size(11.0).color(palette.secondary))
                        .truncate(),
                );
            });
            let (icon, label, color) = if selected && usable {
                ("check", "Selected", palette.accent)
            } else if usable {
                ("check", "Installed", palette.success)
            } else {
                ("download", "Not installed", palette.muted)
            };
            ui.horizontal(|ui| {
                ui.add(icons::styled(icon, color, 13.0));
                ui.label(RichText::new(label).size(11.0).color(color));
            });
        });
    let response = ui
        .interact(frame.response.rect, id.with("click"), Sense::click())
        .on_hover_cursor(egui::CursorIcon::PointingHand);
    response.widget_info(|| {
        egui::WidgetInfo::selected(
            egui::Role::RadioButton,
            usable,
            selected,
            BACKEND_NAMES[index],
        )
    });
    if usable {
        response
    } else {
        response.on_hover_text("Not installed. Click to open Runtime and install it.")
    }
}

impl NativeApp {
    pub(crate) fn output_configuration_card(&mut self, ui: &mut egui::Ui) {
        let palette = self.palette();
        components::section(
            ui,
            "output",
            "Output",
            "The enhanced file is written here.",
            |ui| {
                if self.output_to_mpv {
                    components::notice(
                        ui,
                        "play",
                        palette.accent,
                        "Sending enhanced video to MPV instead of saving it.",
                    );
                    return;
                }
                ui.add_sized(
                    Vec2::new(ui.available_width(), 36.0),
                    egui::TextEdit::singleline(&mut self.output_folder)
                        .margin(Vec2::new(12.0, 9.0))
                        .hint_text("Choose an output folder"),
                );
                if components::icon_button(ui, "folder", "Browse…", true).clicked() {
                    self.get("/api/dialog/select_output");
                }
            },
        );
    }

    pub(crate) fn advanced_processing_card(&mut self, ui: &mut egui::Ui) {
        let installed = self.bootstrap["system"]["available_backends"].clone();
        let mut changed = false;
        let mut preview = self.saved_settings["advanced"]["preview_enabled"]
            .as_bool()
            .unwrap_or(true);
        components::section(
            ui,
            "sliders",
            "Fine tuning",
            "Which engine runs this render, and how.",
            |ui| {
                self.backend_picker(ui, &installed, &mut changed);
                ui.add_space(theme::space::SM);
                let wide = ui.available_width() >= 700.0;
                if wide {
                    ui.columns(2, |columns| {
                        self.motion_settings(&mut columns[0], &mut changed);
                        self.memory_settings(&mut columns[1], &mut changed);
                    });
                } else {
                    self.motion_settings(ui, &mut changed);
                    self.memory_settings(ui, &mut changed);
                }
                ui.add_space(theme::space::SM);
                self.option_tiles(ui, &mut preview, &mut changed);
            },
        );
        if changed {
            if !self.saved_settings["advanced"].is_object() {
                self.saved_settings["advanced"] = json!({});
            }
            self.saved_settings["advanced"]["preview_enabled"] = json!(preview);
            self.save_render_defaults();
        }
    }

    fn backend_picker(&mut self, ui: &mut egui::Ui, installed: &Value, changed: &mut bool) {
        let usable = usable_backends(installed);
        let mut clicked = None;
        ui.columns(3, |columns| {
            for (index, column) in columns.iter_mut().enumerate() {
                let selected = self.backend == BACKENDS[index];
                if backend_tile(column, index, usable[index], selected).clicked() {
                    clicked = Some(index);
                }
            }
        });
        match clicked {
            Some(index) if !usable[index] => self.page = RUNTIME_PAGE,
            Some(index) if self.backend != BACKENDS[index] => {
                self.backend = BACKENDS[index].to_owned();
                self.get(&format!("/api/models?backend={}", self.backend));
                *changed = true;
            }
            _ => {}
        }
    }

    fn motion_settings(&mut self, ui: &mut egui::Ui, changed: &mut bool) {
        components::row(
            ui,
            "interpolate",
            "Frame multiplier",
            "For interpolation.",
            |ui| {
                *changed |= ui
                    .add(egui::Slider::new(&mut self.interpolate_factor, 2.0..=8.0).suffix("×"))
                    .changed();
            },
        );
        components::row(
            ui,
            "upscale",
            "Scale override",
            "0 keeps the model's.",
            |ui| {
                *changed |= ui
                    .add(egui::Slider::new(&mut self.upscale_scale, 0..=4).suffix("×"))
                    .changed();
            },
        );
        components::row(
            ui,
            "target",
            "Precision",
            "float16 is faster on new GPUs.",
            |ui| {
                egui::ComboBox::from_id_salt("studio-precision")
                    .selected_text(&self.precision)
                    .show_ui(ui, |ui| {
                        for option in ["auto", "float16", "float32"] {
                            *changed |= ui
                                .selectable_value(&mut self.precision, option.to_owned(), option)
                                .changed();
                        }
                    });
            },
        );
    }

    fn memory_settings(&mut self, ui: &mut egui::Ui, changed: &mut bool) {
        components::row(ui, "grid", "Tile size", "0 is automatic.", |ui| {
            *changed |= ui
                .add(egui::DragValue::new(&mut self.tile_size).range(0..=4096))
                .changed();
        });
        components::row(ui, "layers", "Tile overlap", "Hides tile seams.", |ui| {
            *changed |= ui
                .add(egui::DragValue::new(&mut self.overlap).range(0..=256))
                .changed();
        });
        let ncnn = self.backend == "ncnn";
        components::row(ui, "gpu", "GPU", "Which graphics card to use.", |ui| {
            let id = if ncnn {
                &mut self.ncnn_gpu_id
            } else {
                &mut self.pytorch_gpu_id
            };
            *changed |= ui.add(egui::DragValue::new(id).range(0..=64)).changed();
        });
    }

    fn option_tiles(&mut self, ui: &mut egui::Ui, preview: &mut bool, changed: &mut bool) {
        let accent = self.prefs.accent;
        let still = self.prefs.reduce_motion;
        let mut options = [
            ("sun", "HDR", "Keep HDR", &mut self.auto_hdr),
            ("monitor", "UHD mode", "Large video", &mut self.uhd_mode),
            ("crop", "Crop borders", "Remove bars", &mut self.auto_crop),
            (
                "save",
                "Replace output",
                "Overwrite files",
                &mut self.overwrite,
            ),
            ("eye", "Live preview", "Show frames", preview),
        ];
        let columns = ((ui.available_width() / 230.0) as usize).clamp(1, 3);
        for row in options.chunks_mut(columns) {
            ui.columns(columns, |cells| {
                for (cell, (icon, title, detail, value)) in cells.iter_mut().zip(row) {
                    components::row(cell, icon, title, detail, |ui| {
                        *changed |= components::toggle(ui, value, title, accent, still).changed();
                    });
                }
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{pick_backend, usable_backends};
    use serde_json::{Value, json};

    #[test]
    fn missing_backends_cannot_be_chosen_once_detection_has_answered() {
        let available = json!(["pytorch", "tensorrt"]);
        assert_eq!(usable_backends(&available), [true, false, true]);
        assert_eq!(usable_backends(&Value::Null), [true, true, true]);
    }

    #[test]
    fn a_saved_backend_that_is_gone_falls_back_to_an_installed_one() {
        let available = json!(["ncnn"]);
        assert_eq!(pick_backend(&available, "tensorrt"), "ncnn");
        assert_eq!(pick_backend(&available, "ncnn"), "ncnn");
        assert_eq!(pick_backend(&json!([]), "tensorrt"), "tensorrt");
    }
}
