use eframe::egui::{self, Color32, FontId, RichText, Stroke, TextStyle};

pub const ACCENT: Color32 = Color32::from_rgb(45, 212, 191);
const PRIMARY_TEXT: Color32 = Color32::from_rgb(9, 42, 40);

#[derive(Clone, Copy)]
pub enum Icon {
    Up,
    Down,
    Close,
    Include,
    Exclude,
    Highlight,
}

/// Painted icons avoid dependence on optional Unicode glyphs in the active font.
pub fn icon_button(ui: &mut egui::Ui, icon: Icon, label: &str, selected: bool) -> egui::Response {
    let response = ui.add(
        egui::Button::new("")
            .selected(selected)
            .min_size(egui::vec2(28.0, 28.0)),
    );
    response.widget_info(|| {
        egui::WidgetInfo::labeled(egui::WidgetType::Button, ui.is_enabled(), label)
    });
    let center = response.rect.center();
    let stroke = Stroke::new(
        1.6_f32,
        ui.style()
            .interact_selectable(&response, selected)
            .fg_stroke
            .color,
    );
    let line = |a: [f32; 2], b: [f32; 2]| {
        ui.painter().line_segment(
            [
                center + egui::vec2(a[0], a[1]),
                center + egui::vec2(b[0], b[1]),
            ],
            stroke,
        );
    };
    match icon {
        Icon::Up | Icon::Down => {
            let direction = if matches!(icon, Icon::Up) { -1.0 } else { 1.0 };
            line([0.0, -6.0], [0.0, 6.0]);
            line([-5.0, 0.0], [0.0, 6.0 * direction]);
            line([5.0, 0.0], [0.0, 6.0 * direction]);
        }
        Icon::Close => {
            line([-4.0, -4.0], [4.0, 4.0]);
            line([-4.0, 4.0], [4.0, -4.0]);
        }
        Icon::Include => {
            line([-5.0, 0.0], [5.0, 0.0]);
            line([0.0, -5.0], [0.0, 5.0]);
        }
        Icon::Exclude => line([-5.0, 0.0], [5.0, 0.0]),
        Icon::Highlight => {
            ui.painter().circle_stroke(center, 6.0, stroke);
            ui.painter().circle_filled(center, 2.0, stroke.color);
        }
    }
    response.on_hover_text(label)
}

pub fn theme(ctx: &egui::Context, dark: bool) {
    let mut visuals = if dark {
        egui::Visuals::dark()
    } else {
        egui::Visuals::light()
    };
    let (background, surface, raised, border, text, muted) = if dark {
        (
            Color32::from_rgb(13, 18, 27),
            Color32::from_rgb(19, 26, 37),
            Color32::from_rgb(28, 38, 52),
            Color32::from_rgb(43, 55, 72),
            Color32::from_rgb(226, 234, 244),
            Color32::from_rgb(139, 156, 177),
        )
    } else {
        (
            Color32::from_rgb(241, 245, 249),
            Color32::WHITE,
            Color32::from_rgb(232, 239, 245),
            Color32::from_rgb(211, 222, 233),
            Color32::from_rgb(25, 42, 60),
            Color32::from_rgb(89, 108, 128),
        )
    };
    visuals.panel_fill = surface;
    visuals.window_fill = surface;
    visuals.extreme_bg_color = background;
    visuals.faint_bg_color = raised;
    visuals.override_text_color = Some(text);
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, border);
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, muted);
    for widget in [
        &mut visuals.widgets.inactive,
        &mut visuals.widgets.hovered,
        &mut visuals.widgets.active,
        &mut visuals.widgets.open,
    ] {
        widget.corner_radius = egui::CornerRadius::same(7);
        widget.bg_stroke = Stroke::new(1.0_f32, border);
        widget.fg_stroke = Stroke::new(1.0_f32, text);
    }
    visuals.widgets.inactive.weak_bg_fill = raised;
    visuals.widgets.inactive.bg_fill = raised;
    visuals.widgets.hovered.weak_bg_fill = if dark {
        Color32::from_rgb(40, 58, 74)
    } else {
        Color32::from_rgb(213, 231, 237)
    };
    visuals.widgets.active.bg_stroke = Stroke::new(1.0_f32, ACCENT);
    visuals.selection.bg_fill = if dark {
        Color32::from_rgb(24, 78, 79)
    } else {
        Color32::from_rgb(185, 237, 228)
    };
    visuals.selection.stroke = Stroke::new(
        1.0_f32,
        if dark {
            ACCENT
        } else {
            Color32::from_rgb(10, 105, 96)
        },
    );
    visuals.window_corner_radius = egui::CornerRadius::same(10);
    ctx.set_visuals(visuals);
    ctx.style_mut(|style| {
        style.spacing.item_spacing = egui::vec2(10.0, 8.0);
        style.spacing.button_padding = egui::vec2(12.0, 7.0);
        style.spacing.interact_size.y = 32.0;
        style.spacing.combo_width = 130.0;
        style
            .text_styles
            .insert(TextStyle::Heading, FontId::proportional(23.0));
        style
            .text_styles
            .insert(TextStyle::Body, FontId::proportional(14.0));
        style
            .text_styles
            .insert(TextStyle::Button, FontId::proportional(13.0));
        style
            .text_styles
            .insert(TextStyle::Small, FontId::proportional(11.0));
    });
}

pub fn badge(ui: &mut egui::Ui, text: &str, color: Color32, filled: bool) {
    egui::Frame::new()
        .fill(color.gamma_multiply(0.13))
        .corner_radius(20)
        .inner_margin(egui::Margin::symmetric(10, 5))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                let (rect, _) = ui.allocate_exact_size(egui::vec2(8.0, 8.0), egui::Sense::hover());
                if filled {
                    ui.painter().circle_filled(rect.center(), 3.5, color);
                } else {
                    ui.painter()
                        .circle_stroke(rect.center(), 3.0, Stroke::new(1.0_f32, color));
                }
                ui.label(RichText::new(text).size(12.0).color(color));
            });
        });
}

pub fn metric(ui: &mut egui::Ui, label: &str, value: String) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 5.0;
        ui.label(RichText::new(label).small().weak());
        ui.label(RichText::new(value).monospace().size(12.0));
    });
}

pub fn primary(text: &str) -> egui::Button<'_> {
    egui::Button::new(RichText::new(text).color(PRIMARY_TEXT).strong())
        .fill(ACCENT)
        .min_size(egui::vec2(96.0, 34.0))
}

pub fn send_button(ui: &mut egui::Ui, enabled: bool) -> egui::Response {
    ui.add_enabled_ui(enabled, |ui| {
        let response = ui.add(primary("Send"));
        let tip = response.rect.right_center() - egui::vec2(15.0, 0.0);
        let stroke = Stroke::new(1.6_f32, PRIMARY_TEXT);
        ui.painter()
            .line_segment([tip - egui::vec2(10.0, 0.0), tip], stroke);
        ui.painter().add(egui::Shape::line(
            vec![tip - egui::vec2(4.0, 4.0), tip, tip - egui::vec2(4.0, -4.0)],
            stroke,
        ));
        response
    })
    .inner
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn send_button_paints_an_arrow_inside_the_button() {
        let ctx = egui::Context::default();
        let mut button = egui::Rect::NOTHING;
        let output = ctx.run(egui::RawInput::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                button = send_button(ui, true).rect;
            });
        });
        assert!(output.shapes.iter().any(|shape| {
            matches!(&shape.shape, egui::Shape::Path(arrow)
                if arrow.points.len() == 3
                    && arrow.points.iter().all(|&point| button.contains(point))
                    && arrow.points[1].x > arrow.points[0].x
                    && arrow.points[1].x > arrow.points[2].x)
        }));
    }
}
