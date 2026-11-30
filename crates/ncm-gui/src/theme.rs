use eframe::egui::{
    self, vec2, Button, Color32, Frame, Margin, Response, RichText, Sense, Shape, Stroke, Ui,
};

pub const BACKGROUND: Color32 = Color32::from_rgb(246, 247, 251);
const INK: Color32 = Color32::from_rgb(26, 34, 53);
pub const MUTED: Color32 = Color32::from_rgb(91, 103, 124);
pub const BORDER: Color32 = Color32::from_rgb(224, 229, 239);
pub const PRIMARY: Color32 = Color32::from_rgb(52, 76, 198);
pub const PRIMARY_SOFT: Color32 = Color32::from_rgb(236, 240, 255);
pub const NEUTRAL_SOFT: Color32 = Color32::from_rgb(241, 243, 249);
pub const SUCCESS: Color32 = Color32::from_rgb(22, 108, 76);
pub const SUCCESS_SOFT: Color32 = Color32::from_rgb(230, 247, 239);
pub const CAUTION: Color32 = Color32::from_rgb(131, 79, 12);
pub const CAUTION_SOFT: Color32 = Color32::from_rgb(255, 246, 224);
pub const ERROR: Color32 = Color32::from_rgb(163, 43, 53);
pub const ERROR_SOFT: Color32 = Color32::from_rgb(255, 235, 239);

pub fn configure(style: &mut egui::Style) {
    style.spacing.item_spacing = vec2(8.0, 8.0);
    style.spacing.interact_size.y = 28.0;
    style.spacing.button_padding = vec2(11.0, 5.0);
    style.visuals.panel_fill = BACKGROUND;
    style.visuals.selection.bg_fill = PRIMARY_SOFT;
    style.visuals.selection.stroke = Stroke::new(1.0, PRIMARY);
    style.visuals.widgets.noninteractive.fg_stroke.color = INK;
    let widgets = &mut style.visuals.widgets;
    for widget in [
        &mut widgets.inactive,
        &mut widgets.hovered,
        &mut widgets.active,
    ] {
        widget.corner_radius = 7.into();
        widget.expansion = 0.0;
        widget.fg_stroke.color = INK;
    }
    widgets.inactive.weak_bg_fill = Color32::WHITE;
    widgets.inactive.bg_fill = Color32::WHITE;
    widgets.inactive.bg_stroke = Stroke::new(1.0, BORDER);
    widgets.hovered.weak_bg_fill = PRIMARY_SOFT;
    widgets.hovered.bg_fill = PRIMARY_SOFT;
    widgets.hovered.bg_stroke = Stroke::new(1.0, Color32::from_rgb(181, 195, 246));
    widgets.active.weak_bg_fill = PRIMARY_SOFT;
    widgets.active.bg_fill = PRIMARY_SOFT;
    widgets.active.bg_stroke = Stroke::new(1.0, PRIMARY);
}

pub fn card() -> Frame {
    Frame::new()
        .fill(Color32::WHITE)
        .stroke(Stroke::new(1.0, BORDER))
        .corner_radius(12)
}

pub fn primary_button(ui: &mut Ui, label: &str, enabled: bool, size: egui::Vec2) -> Response {
    ui.scope(|ui| {
        let widgets = &mut ui.visuals_mut().widgets;
        for (widget, fill) in [
            (&mut widgets.inactive, PRIMARY),
            (&mut widgets.hovered, Color32::from_rgb(43, 62, 174)),
            (&mut widgets.active, Color32::from_rgb(34, 49, 148)),
        ] {
            widget.weak_bg_fill = fill;
            widget.bg_stroke = Stroke::NONE;
        }
        if !enabled {
            widgets.inactive.weak_bg_fill = PRIMARY_SOFT;
        }
        let color = if enabled { Color32::WHITE } else { INK };
        ui.add_enabled(
            enabled,
            Button::new(RichText::new(label).strong().color(color)).min_size(size),
        )
    })
    .inner
}

pub fn quiet_button(label: &str) -> Button<'_> {
    Button::new(RichText::new(label).size(12.0)).frame_when_inactive(false)
}

pub fn status_badge(ui: &mut Ui, label: &str, ink: Color32, fill: Color32) {
    Frame::new()
        .fill(fill)
        .corner_radius(10)
        .inner_margin(Margin::symmetric(8, 3))
        .show(ui, |ui| {
            ui.allocate_ui_with_layout(
                vec2(60.0, 15.0),
                egui::Layout::centered_and_justified(egui::Direction::LeftToRight),
                |ui| ui.label(RichText::new(label).size(12.0).color(ink)),
            );
        });
}

pub enum Icon {
    Import,
    Folder,
    Audio,
}

pub fn icon_tile(ui: &mut Ui, icon: Icon, size: f32, fill: Color32, ink: Color32) {
    let (rect, _) = ui.allocate_exact_size(egui::Vec2::splat(size), Sense::hover());
    let painter = ui.painter();
    painter.rect_filled(rect, size / 4.0, fill);
    let point = |x, y| rect.center() + vec2(x, y) * (size / 40.0);
    let stroke = Stroke::new((size * 0.047).max(1.0), ink);
    match icon {
        Icon::Import => {
            painter.line_segment([point(0.0, -10.0), point(0.0, 2.0)], stroke);
            painter.add(Shape::line(
                vec![point(-4.5, -2.5), point(0.0, 2.0), point(4.5, -2.5)],
                stroke,
            ));
            painter.add(Shape::line(
                vec![
                    point(-10.0, 3.0),
                    point(-10.0, 9.0),
                    point(10.0, 9.0),
                    point(10.0, 3.0),
                ],
                stroke,
            ));
        }
        Icon::Folder => {
            painter.add(Shape::closed_line(
                vec![
                    point(-10.0, -8.0),
                    point(-2.0, -8.0),
                    point(1.0, -5.0),
                    point(10.0, -5.0),
                    point(10.0, 8.0),
                    point(-10.0, 8.0),
                ],
                stroke,
            ));
        }
        Icon::Audio => {
            for (x, height) in [(-9.0, 3.0), (-4.5, 6.0), (0.0, 9.0), (4.5, 6.0), (9.0, 3.0)] {
                painter.line_segment([point(x, -height), point(x, height)], stroke);
            }
        }
    }
}
