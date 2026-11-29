//! Before / after viewer for the pictures saved by benchmarks.

use eframe::egui::{self, Align2, Color32, Id, Pos2, Rect, RichText, Sense, Stroke, Vec2};

use crate::{
    NativeApp,
    ui::{components, theme},
};

const FRAME_URL: &str = "/api/benchmarks/frame?name=";
/// Pictures kept in memory while the viewer is open: one pair.
const MAX_TEXTURES: usize = 2;

#[derive(Clone, PartialEq, Debug)]
pub struct Compare {
    pub title: String,
    pub detail: String,
    pub before: String,
    pub after: String,
}

/// The part of the picture shown from the "before" side for a divider at `split`.
pub fn before_uv(split: f32) -> Rect {
    Rect::from_min_max(Pos2::ZERO, Pos2::new(split.clamp(0.0, 1.0), 1.0))
}

impl NativeApp {
    pub(crate) fn open_compare(&mut self, compare: Compare) {
        self.compare_split = 0.5;
        self.bench_frames.clear();
        self.bench_frames_failed.clear();
        for name in [&compare.before, &compare.after] {
            self.request_frame(name);
        }
        self.compare = Some(compare);
    }

    fn request_frame(&mut self, name: &str) {
        if self.bench_frames.len() < MAX_TEXTURES
            && self.bench_frames_loading.insert(name.to_owned())
        {
            self.get(&format!("{FRAME_URL}{name}"));
        }
    }

    pub(crate) fn close_compare(&mut self) {
        self.compare = None;
        // Give the picture memory back as soon as the viewer closes.
        self.bench_frames.clear();
        self.bench_frames_loading.clear();
        self.bench_frames_failed.clear();
    }

    pub(crate) fn compare_dialog(&mut self, ctx: &egui::Context) {
        let Some(compare) = self.compare.clone() else {
            return;
        };
        let palette = self.palette();
        let width = (ctx.content_rect().width() - 160.0).clamp(320.0, 960.0);
        let size = Vec2::new(width, width * 9.0 / 16.0);
        let mut close = false;
        let modal = egui::Modal::new(Id::unique("benchmark-compare")).show(ctx, |ui| {
            ui.set_width(width);
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 1.0;
                    ui.label(
                        RichText::new(&compare.title)
                            .font(theme::title_font(16.0))
                            .color(palette.text),
                    );
                    ui.label(
                        RichText::new(&compare.detail)
                            .size(12.0)
                            .color(palette.secondary),
                    );
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    close = components::icon_button(ui, "close", "Close", true).clicked();
                });
            });
            ui.add_space(theme::space::SM);
            let before = self.bench_frames.get(&compare.before).cloned();
            let after = self.bench_frames.get(&compare.after).cloned();
            let failed = self.bench_frames_failed.contains(&compare.before)
                || self.bench_frames_failed.contains(&compare.after);
            let (rect, response) = ui.allocate_exact_size(size, Sense::click_and_drag());
            let (Some(before), Some(after)) = (before, after) else {
                ui.painter().rect_filled(rect, 12.0, palette.elevated);
                let message = if failed {
                    "These pictures are no longer on disk. Run the benchmark again."
                } else {
                    "Loading…"
                };
                ui.painter().text(
                    rect.center(),
                    Align2::CENTER_CENTER,
                    message,
                    egui::FontId::proportional(13.0),
                    palette.secondary,
                );
                return;
            };
            if let Some(pointer) = response.interact_pointer_pos()
                && (response.dragged() || response.clicked())
            {
                self.compare_split = ((pointer.x - rect.left()) / rect.width()).clamp(0.0, 1.0);
            }
            let split = self.compare_split;
            let painter = ui.painter_at(rect);
            painter.image(
                after.id(),
                rect,
                Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                Color32::WHITE,
            );
            let divider = rect.left() + rect.width() * split;
            painter.image(
                before.id(),
                Rect::from_min_max(rect.min, Pos2::new(divider, rect.bottom())),
                before_uv(split),
                Color32::WHITE,
            );
            painter.line_segment(
                [
                    Pos2::new(divider, rect.top()),
                    Pos2::new(divider, rect.bottom()),
                ],
                Stroke::new(2.0, Color32::WHITE),
            );
            let handle = Pos2::new(divider, rect.center().y);
            painter.circle_filled(handle, 15.0, palette.accent);
            painter.circle_stroke(handle, 15.0, Stroke::new(2.0, Color32::WHITE));
            painter.text(
                handle,
                Align2::CENTER_CENTER,
                "↔",
                egui::FontId::proportional(15.0),
                theme::contrast_text(palette.accent),
            );
            for (text, at, align) in [
                ("BEFORE", rect.left_top() + Vec2::new(12.0, 12.0), Align2::LEFT_TOP),
                ("AFTER", rect.right_top() + Vec2::new(-12.0, 12.0), Align2::RIGHT_TOP),
            ] {
                let galley = painter.layout_no_wrap(
                    text.to_owned(),
                    theme::title_font(11.0),
                    Color32::WHITE,
                );
                let tag = align.anchor_size(at, galley.size()).expand2(Vec2::new(8.0, 4.0));
                painter.rect_filled(tag, 6.0, Color32::from_black_alpha(150));
                painter.galley(tag.min + Vec2::new(8.0, 4.0), galley, Color32::WHITE);
            }
            response.on_hover_cursor(egui::CursorIcon::ResizeHorizontal);
            ui.add_space(theme::space::XS);
            ui.label(
                RichText::new("Drag the handle to compare. A frame from a synthetic test clip, not your footage.")
                    .size(11.0)
                    .color(palette.muted),
            );
        });
        if close || modal.should_close() {
            self.close_compare();
        }
    }

    /// The newest finished benchmark that saved a picture for this model.
    pub(crate) fn latest_preview(&self, category: &str, model: &str) -> Option<Compare> {
        self.benchmarks["results"]
            .as_array()?
            .iter()
            .rev()
            .find(|item| {
                item["backend"] == self.backend.as_str()
                    && item["category"] == category
                    && item["model"] == model
                    && item["status"] == "complete"
                    && item["frame_after"].is_string()
            })
            .and_then(|item| {
                Some(Compare {
                    title: model.to_owned(),
                    detail: format!(
                        "{} · {:.1} fps",
                        item["resolution"].as_str()?,
                        item["measured_fps"].as_f64().unwrap_or(0.0)
                    ),
                    before: item["frame_before"].as_str()?.to_owned(),
                    after: item["frame_after"].as_str()?.to_owned(),
                })
            })
    }
}

#[cfg(test)]
mod tests {
    use super::before_uv;

    #[test]
    fn before_picture_is_cut_at_the_divider() {
        assert_eq!(before_uv(0.25).max.x, 0.25);
        assert_eq!(before_uv(7.0).max.x, 1.0);
        assert_eq!(before_uv(-1.0).max.x, 0.0);
    }
}
