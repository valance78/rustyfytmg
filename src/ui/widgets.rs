//! Small reusable drawing and layout helpers shared by all six styles.

use crate::format::{fmt_bytes, fmt_pct, fmt_rate};
use crate::ui::theme::Theme;
use egui::{
    Align, Align2, Color32, CornerRadius, FontId, Frame, Layout, Margin, Pos2, Rect, Response,
    RichText, Sense, Shape, Stroke, StrokeKind, Ui, Vec2,
};

#[derive(Clone, Copy)]
pub enum GraphUnit {
    Percent,
    Rate,
}

pub struct GraphSeries<'a> {
    pub values: &'a [f32],
    pub color: Color32,
    pub label: &'a str,
    pub glow: bool,
}

pub fn heading(ui: &mut Ui, t: &Theme, text: &str) {
    ui.label(
        RichText::new(text)
            .size(t.font_page)
            .strong()
            .color(t.text),
    );
}

pub fn section_title(ui: &mut Ui, t: &Theme, title: &str, subtitle: &str) {
    ui.label(
        RichText::new(title)
            .size(t.font_title)
            .strong()
            .color(t.text),
    );
    if !subtitle.is_empty() {
        ui.label(
            RichText::new(subtitle)
                .size(t.font_small)
                .color(t.text_muted),
        );
    }
}

pub fn muted(text: impl Into<String>, size: f32, color: Color32) -> RichText {
    RichText::new(text).size(size).color(color)
}

pub fn card<R>(ui: &mut Ui, t: &Theme, add: impl FnOnce(&mut Ui) -> R) -> egui::InnerResponse<R> {
    t.card_frame().show(ui, add)
}

pub fn stat_tile(
    ui: &mut Ui,
    t: &Theme,
    width: f32,
    title: &str,
    value: &str,
    sub: &str,
    accent: Color32,
) {
    let inner_width = (width - 2.0 * t.card_margin as f32).max(60.0);
    t.card_frame().show(ui, |ui| {
        ui.set_width(inner_width);
        ui.set_min_height((t.tile_height - 2.0 * t.card_margin as f32 - 4.0).max(30.0));
        ui.vertical(|ui| {
            ui.horizontal(|ui| {
                let (rect, _) = ui.allocate_exact_size(Vec2::splat(t.font_small * 0.65), Sense::hover());
                ui.painter().circle_filled(rect.center(), t.font_small * 0.3, accent);
                ui.add_space(2.0);
                ui.label(
                    RichText::new(title)
                        .size(t.font_small)
                        .color(t.text_muted),
                );
            });
            ui.label(
                RichText::new(value)
                    .size(t.font_metric)
                    .strong()
                    .color(t.text),
            );
            if !sub.is_empty() {
                ui.label(
                    RichText::new(sub)
                        .size(t.font_small)
                        .color(t.text_faint),
                );
            }
        });
    });
}

pub fn mini_stat(ui: &mut Ui, t: &Theme, label: &str, value: &str) {
    ui.label(
        RichText::new(label)
            .size(t.font_small)
            .color(t.text_muted),
    );
    ui.label(
        RichText::new(value)
            .size(t.font_body)
            .strong()
            .color(t.text),
    );
    ui.add_space(t.gap * 0.35);
}

pub fn pill(ui: &mut Ui, t: &Theme, text: &str, color: Color32) -> Response {
    Frame::new()
        .fill(color.gamma_multiply(if t.dark { 0.22 } else { 0.14 }))
        .stroke(Stroke::new(1.0, color.gamma_multiply(0.45)))
        .corner_radius(CornerRadius::same((t.radius + 8).min(20)))
        .inner_margin(Margin::symmetric(7, 1))
        .show(ui, |ui| {
            ui.label(RichText::new(text).size(t.font_small).strong().color(color));
        })
        .response
}

pub fn progress_bar(ui: &mut Ui, t: &Theme, fraction: f32, color: Color32, height: f32) -> Response {
    let width = ui.available_width().max(40.0);
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, height), Sense::hover());
    let radius = CornerRadius::same((height * 0.5).min(8.0) as u8);
    ui.painter().rect_filled(rect, radius, t.grid);
    let f = fraction.clamp(0.0, 1.0);
    if f > 0.0 {
        let mut fill = rect;
        fill.set_width((rect.width() * f).max(height.min(rect.width())));
        ui.painter().rect_filled(fill, radius, color);
    }
    resp
}

pub fn name_badge(ui: &mut Ui, t: &Theme, name: &str, size: f32) -> Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
    let palette = [
        t.accent,
        t.mem_color,
        t.success,
        t.warning,
        t.disk_color,
        t.gpu_color,
    ];
    let hash = name.bytes().fold(7u32, |acc, b| acc.wrapping_mul(31).wrapping_add(b as u32));
    let color = palette[(hash as usize) % palette.len()];
    let radius = CornerRadius::same((size * 0.26) as u8);
    ui.painter().rect_filled(rect, radius, color.gamma_multiply(if t.dark { 0.28 } else { 0.18 }));
    ui.painter().rect_stroke(
        rect,
        radius,
        Stroke::new(1.0, color.gamma_multiply(0.55)),
        StrokeKind::Inside,
    );
    let ch = name
        .chars()
        .find(|c| c.is_alphanumeric())
        .map(|c| c.to_ascii_uppercase())
        .unwrap_or('?');
    ui.painter().text(
        rect.center(),
        Align2::CENTER_CENTER,
        ch.to_string(),
        FontId::proportional(size * 0.5),
        color,
    );
    resp
}

pub fn format_unit(unit: GraphUnit, value: f32) -> String {
    match unit {
        GraphUnit::Percent => format!("{:.0}%", value.max(0.0)),
        GraphUnit::Rate => fmt_rate(value.max(0.0) as f64),
    }
}

/// Draw a line chart with grid, y-axis labels and optional glow.
pub fn graph(
    ui: &mut Ui,
    t: &Theme,
    height: f32,
    series: &[GraphSeries<'_>],
    unit: GraphUnit,
    fixed_max: Option<f32>,
    cap: usize,
) {
    let width = ui.available_width().max(120.0);
    let (resp, painter) = ui.allocate_painter(Vec2::new(width, height), Sense::hover());
    let rect = resp.rect;
    let radius = CornerRadius::same(t.radius.min(14));
    painter.rect_filled(rect, radius, t.graph_bg);
    painter.rect_stroke(rect, radius, Stroke::new(1.0, t.border), StrokeKind::Inside);

    let left = 48.0;
    let right = 10.0;
    let top = 20.0;
    let bottom = 20.0;
    let plot = Rect::from_min_max(
        Pos2::new(rect.left() + left, rect.top() + top),
        Pos2::new(rect.right() - right, rect.bottom() - bottom),
    );
    if plot.width() <= 4.0 || plot.height() <= 4.0 {
        return;
    }

    let data_max = series
        .iter()
        .flat_map(|s| s.values.iter())
        .copied()
        .filter(|v| v.is_finite())
        .fold(0.0_f32, f32::max);
    let max_val = match fixed_max {
        Some(v) => v.max(0.001),
        None => {
            let m = data_max * 1.15;
            if m < 1.0 {
                1.0
            } else {
                m
            }
        }
    };

    let grid_stroke = Stroke::new(1.0, t.grid);
    let small_font = FontId::proportional((t.font_small - 1.0).max(9.0));
    for i in 0..=4 {
        let f = i as f32 / 4.0;
        let y = plot.bottom() - plot.height() * f;
        painter.line_segment(
            [Pos2::new(plot.left(), y), Pos2::new(plot.right(), y)],
            grid_stroke,
        );
        painter.text(
            Pos2::new(plot.left() - 6.0, y),
            Align2::RIGHT_CENTER,
            format_unit(unit, max_val * f),
            small_font.clone(),
            t.text_faint,
        );
    }
    for i in 1..4 {
        let x = plot.left() + plot.width() * i as f32 / 4.0;
        painter.line_segment(
            [Pos2::new(x, plot.top()), Pos2::new(x, plot.bottom())],
            Stroke::new(1.0, t.grid.gamma_multiply(0.55)),
        );
    }

    let cap = cap.max(2);
    for s in series {
        let n = s.values.len();
        if n == 0 {
            continue;
        }
        let mut pts: Vec<Pos2> = Vec::with_capacity(n);
        for (i, v) in s.values.iter().enumerate() {
            let x = if n == 1 {
                plot.right()
            } else {
                plot.left() + plot.width() * (i as f32 + (cap - n.min(cap)) as f32) / (cap - 1) as f32
            };
            let y = plot.bottom() - plot.height() * ((*v / max_val).clamp(0.0, 1.0));
            pts.push(Pos2::new(x, y));
        }
        if pts.len() >= 2 {
            if s.glow {
                painter.add(Shape::line(
                    pts.clone(),
                    Stroke::new(7.0, s.color.gamma_multiply(0.13)),
                ));
            }
            painter.add(Shape::line(pts.clone(), Stroke::new(2.0, s.color)));
        }
        if let Some(last) = pts.last() {
            painter.circle_filled(*last, 3.0, s.color);
            painter.circle_filled(*last, 1.4, t.graph_bg);
        }
    }

    // Legend along the top edge.
    let mut x = plot.left();
    let y = rect.top() + 11.0;
    for s in series {
        if s.label.is_empty() {
            continue;
        }
        let dot = Pos2::new(x + 4.0, y);
        painter.circle_filled(dot, 3.5, s.color);
        let text_pos = Pos2::new(x + 12.0, y);
        let galley = painter.layout_no_wrap(s.label.to_string(), small_font.clone(), t.text_muted);
        let w = galley.size().x;
        painter.galley(text_pos, galley, t.text_muted);
        x += 12.0 + w + 16.0;
        if x > plot.right() - 30.0 {
            break;
        }
    }

    // Time span labels.
    painter.text(
        Pos2::new(plot.left(), plot.bottom() + 4.0),
        Align2::LEFT_TOP,
        format!("-{} s", cap.saturating_sub(1)),
        small_font.clone(),
        t.text_faint,
    );
    painter.text(
        Pos2::new(plot.right(), plot.bottom() + 4.0),
        Align2::RIGHT_TOP,
        "now",
        small_font,
        t.text_faint,
    );
}

/// Tiny line chart without axes, used for per-core CPU tiles.
pub fn sparkline(ui: &mut Ui, t: &Theme, size: Vec2, values: &[f32], color: Color32, cap: usize) {
    let (resp, painter) = ui.allocate_painter(size, Sense::hover());
    let rect = resp.rect;
    let radius = CornerRadius::same((t.radius.min(10)) as u8);
    painter.rect_filled(rect, radius, t.graph_bg);
    painter.rect_stroke(rect, radius, Stroke::new(1.0, t.border), StrokeKind::Inside);
    let plot = rect.shrink2(Vec2::new(4.0, 5.0));
    if values.is_empty() || plot.width() <= 2.0 || plot.height() <= 2.0 {
        return;
    }
    let cap = cap.max(2);
    let n = values.len();
    let pts: Vec<Pos2> = values
        .iter()
        .enumerate()
        .map(|(i, v)| {
            let x = if n == 1 {
                plot.right()
            } else {
                plot.left() + plot.width() * (i as f32 + (cap - n.min(cap)) as f32) / (cap - 1) as f32
            };
            let y = plot.bottom() - plot.height() * ((*v / 100.0).clamp(0.0, 1.0));
            Pos2::new(x, y)
        })
        .collect();
    let base_y = plot.bottom();
    painter.line_segment(
        [Pos2::new(plot.left(), base_y), Pos2::new(plot.right(), base_y)],
        Stroke::new(1.0, t.grid.gamma_multiply(0.7)),
    );
    if pts.len() >= 2 {
        painter.add(Shape::line(
            pts.clone(),
            Stroke::new(5.0, color.gamma_multiply(0.14)),
        ));
        painter.add(Shape::line(pts, Stroke::new(1.6, color)));
    }
}

pub fn right_cell(ui: &mut Ui, text: impl Into<RichText>) {
    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
        ui.label(text.into());
    });
}

pub fn empty_state(ui: &mut Ui, t: &Theme, title: &str, text: &str) {
    ui.vertical_centered(|ui| {
        ui.add_space(36.0);
        ui.label(RichText::new(title).size(t.font_title).strong().color(t.text_muted));
        ui.add_space(4.0);
        ui.label(RichText::new(text).size(t.font_body).color(t.text_faint));
        ui.add_space(36.0);
    });
}

pub fn search_box(ui: &mut Ui, t: &Theme, value: &mut String, width: f32, hint: &str) -> bool {
    let resp = ui.add(
        egui::TextEdit::singleline(value)
            .hint_text(RichText::new(hint).color(t.text_faint))
            .desired_width(width)
            .margin(Margin::symmetric(8, if t.variant == crate::model::UiVariant::Compact { 3 } else { 5 })),
    );
    resp.changed()
}

/// Non-sortable table header.
pub fn column_header(ui: &mut Ui, t: &Theme, label: &str, right_aligned: bool) {
    let rich = RichText::new(label)
        .size(t.font_small)
        .strong()
        .color(t.text_muted);
    if right_aligned {
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.label(rich);
        });
    } else {
        ui.label(rich);
    }
}

/// Clickable table header that shows the active sort column and direction.
pub fn sort_header(
    ui: &mut Ui,
    t: &Theme,
    label: &str,
    active: bool,
    ascending: bool,
    right_aligned: bool,
) -> bool {
    let text = if active {
        format!("{} {}", label, if ascending { "^" } else { "v" })
    } else {
        label.to_string()
    };
    let rich = RichText::new(text)
        .size(t.font_small)
        .strong()
        .color(if active { t.accent } else { t.text_muted });
    let clicked = |ui: &mut Ui| {
        ui.add(egui::Button::new(rich).frame(false))
            .on_hover_text("Click to sort")
            .clicked()
    };
    if right_aligned {
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| clicked(ui))
            .inner
    } else {
        clicked(ui)
    }
}

pub fn cpu_usage_color(t: &Theme, pct: f32) -> Color32 {
    if pct >= 85.0 {
        t.danger
    } else if pct >= 60.0 {
        t.warning
    } else {
        t.cpu_color
    }
}

pub fn status_color(t: &Theme, text: &str) -> Color32 {
    let lower = text.to_ascii_lowercase();
    if lower.contains("running") || lower.contains("active") || lower.contains("enabled") {
        t.success
    } else if lower.contains("stop") || lower.contains("disconnect") || lower.contains("not respond") {
        t.danger
    } else if lower.contains("pending") || lower.contains("paus") || lower.contains("connect") {
        t.warning
    } else {
        t.text_muted
    }
}

pub fn fmt_pct_label(value: f32) -> String {
    fmt_pct(value)
}

pub fn fmt_mem_label(bytes: u64) -> String {
    fmt_bytes(bytes)
}
