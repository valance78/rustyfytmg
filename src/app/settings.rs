//! Settings page: UI style picker, behavior toggles, update speed and defaults.

use super::*;
use crate::ui::theme::Theme as AppTheme;
use crate::ui::widgets::*;
use eframe::egui::{RichText, ScrollArea};

fn toggle_row(ui: &mut Ui, t: &Theme, label: &str, description: &str, value: &mut bool) {
    if ui.checkbox(value, RichText::new(label).size(t.font_body).color(t.text)).changed() {
        // The value is stored through the &mut reference; nothing else to do.
    }
    ui.label(RichText::new(description).size(t.font_small).color(t.text_faint));
    ui.add_space(t.gap * 0.45);
}

fn style_card(ui: &mut Ui, t: &Theme, variant: UiVariant, active: bool, width: f32) -> bool {
    let preview = AppTheme::for_variant(variant);
    let frame = Frame::new()
        .fill(if active { t.accent_soft } else { t.card_alt })
        .stroke(Stroke::new(if active { 2.0 } else { 1.0 }, if active { t.accent } else { t.border }))
        .corner_radius(CornerRadius::same(t.radius.min(14)))
        .inner_margin(Margin::same(10));
    let inner_width = (width - 24.0).max(120.0);
    let resp = frame
        .show(ui, |ui| {
            ui.vertical(|ui| {
            ui.set_width(inner_width);
            ui.horizontal(|ui| {
                // Mini preview: background, card and accent swatches.
                for color in [preview.bg, preview.card, preview.accent, preview.text] {
                    let (swatch, _) = ui.allocate_exact_size(Vec2::new(18.0, 14.0), Sense::hover());
                    ui.painter().rect_filled(
                        swatch,
                        CornerRadius::same(4),
                        color,
                    );
                    ui.painter().rect_stroke(
                        swatch,
                        CornerRadius::same(4),
                        Stroke::new(1.0, t.border_strong),
                        egui::StrokeKind::Inside,
                    );
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if active {
                        ui.label(RichText::new("Selected").size(t.font_small).strong().color(t.accent));
                    }
                });
            });
            ui.add_space(4.0);
            ui.label(
                RichText::new(variant.label())
                    .size(t.font_title)
                    .strong()
                    .color(t.text),
            );
            ui.add_space(1.0);
            ui.add(
                egui::Label::new(
                    RichText::new(variant.description())
                        .size(t.font_small)
                        .color(t.text_muted),
                )
                .wrap(),
            );
            });
        })
        .response;
    let click = ui.interact(resp.rect, ui.id().with(("style_card", variant.id())), Sense::click());
    if click.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    click.clicked()
}

impl RustyApp {
    pub(super) fn settings_view(
        &mut self,
        ui: &mut Ui,
        _ctx: &Context,
        t: &Theme,
        snap: &Snapshot,
    ) {
        ScrollArea::vertical()
            .id_salt("settings_scroll")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                self.settings_content(ui, t, snap);
                ui.add_space(t.gap);
            });
    }

    fn settings_content(&mut self, ui: &mut Ui, t: &Theme, snap: &Snapshot) {
        // Interface style picker.
        card(ui, t, |ui| {
            section_title(ui, t, "Interface style", "Six complete layouts. You can also switch styles from the header picker or with --ui=<style>.");
            ui.add_space(6.0);
            let avail = ui.available_width();
            let gap = t.gap;
            let cols = if avail >= 900.0 { 3 } else if avail >= 600.0 { 2 } else { 1 };
            let card_w = ((avail - gap * (cols as f32 - 1.0)) / cols as f32).max(180.0);
            let mut chosen: Option<UiVariant> = None;
            let rows: Vec<Vec<UiVariant>> = UiVariant::ALL
                .chunks(cols)
                .map(|chunk| chunk.to_vec())
                .collect();
            for (row_idx, row) in rows.iter().enumerate() {
                if row_idx > 0 {
                    ui.add_space(gap);
                }
                ui.columns(cols, |columns| {
                    for (col_idx, v) in row.iter().enumerate() {
                        if let Some(col) = columns.get_mut(col_idx) {
                            if style_card(col, t, *v, self.settings.ui == *v, card_w) {
                                chosen = Some(*v);
                            }
                        }
                    }
                });
            }
            if let Some(v) = chosen {
                self.settings.ui = v;
            }
        });

        ui.add_space(t.gap);
        // Update settings and defaults.
        card(ui, t, |ui| {
            section_title(ui, t, "Update speed and default page", "How often RustyFytmg samples Windows performance data.");
            ui.add_space(8.0);
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(8.0, 8.0);
                for speed in UpdateSpeed::ALL {
                    let label = match speed {
                        UpdateSpeed::High => "High (0.5 s)",
                        UpdateSpeed::Normal => "Normal (1 s)",
                        UpdateSpeed::Low => "Low (2 s)",
                        UpdateSpeed::Paused => "Paused",
                    };
                    if ui.selectable_label(self.settings.update_speed == speed, label).clicked() {
                        self.settings.update_speed = speed;
                    }
                }
                if ui.button("Refresh now (F5)").clicked() {
                    self.sampler.refresh();
                }
            });
            ui.add_space(6.0);
            ui.label(
                RichText::new("Paused freezes the tables and graphs. Actions such as ending a task still take one fresh sample and show a notice.")
                    .size(t.font_small)
                    .color(t.text_faint),
            );
            ui.add_space(10.0);
            ui.horizontal(|ui| {
                ui.label(RichText::new("Default start page").size(t.font_body).color(t.text));
                ui.add_space(8.0);
                egui::ComboBox::from_id_salt("default_page_select")
                    .width(200.0)
                    .selected_text(self.settings.default_page.label())
                    .show_ui(ui, |ui| {
                        for page in Page::ALL {
                            ui.selectable_value(&mut self.settings.default_page, page, page.label());
                        }
                    });
                ui.label(
                    RichText::new("Used the next time RustyFytmg starts without --page.")
                        .size(t.font_small)
                        .color(t.text_faint),
                );
            });
            ui.add_space(6.0);
            if ui.button("Use current page as default").clicked() {
                self.settings.default_page = self.page;
            }
        });

        ui.add_space(t.gap);
        // Behavior.
        card(ui, t, |ui| {
            section_title(ui, t, "Behavior", "Window and table options. Changes are saved to your user profile automatically.");
            ui.add_space(8.0);
            let avail = ui.available_width();
            ui.columns(2, |cols| {
                toggle_row(
                    &mut cols[0],
                    t,
                    "Always on top",
                    "Keep the RustyFytmg window above other windows.",
                    &mut self.settings.always_on_top,
                );
                toggle_row(
                    &mut cols[0],
                    t,
                    "Minimize on use",
                    "Minimize RustyFytmg after switching to an app, opening a location or starting a task.",
                    &mut self.settings.minimize_on_use,
                );
                toggle_row(
                    &mut cols[0],
                    t,
                    "Confirm before ending tasks",
                    "Ask for confirmation before End task. Process tree, service stop and sign off always ask.",
                    &mut self.settings.confirm_end_task,
                );
                toggle_row(
                    &mut cols[1],
                    t,
                    "Show full account name",
                    "Show DOMAIN\\user instead of the short user name in process tables and Properties.",
                    &mut self.settings.show_full_account,
                );
                toggle_row(
                    &mut cols[1],
                    t,
                    "Show more details",
                    "Show extra columns such as PID, Threads, Handles, Priority, Disk and Session.",
                    &mut self.settings.show_more_details,
                );
                let _ = avail;
            });
        });

        ui.add_space(t.gap);
        // About and reset.
        card(ui, t, |ui| {
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    section_title(ui, t, "About RustyFytmg", &format!("Version {APP_VERSION} · {} / {}", std::env::consts::OS, std::env::consts::ARCH));
                    ui.add_space(4.0);
                    ui.label(
                        RichText::new(format!("{} · {}", snap.hostname, snap.os_name))
                            .size(t.font_small)
                            .color(t.text_muted),
                    );
                    ui.label(
                        RichText::new(if snap.is_elevated {
                            "Running as Administrator: all actions, including all-users startup items and services, are available."
                        } else {
                            "Running as a standard user: some system actions need an elevated launch (Run as administrator)."
                        })
                        .size(t.font_small)
                        .color(if snap.is_elevated { t.success } else { t.warning }),
                    );
                    ui.add_space(4.0);
                    ui.label(
                        RichText::new("Settings are stored in %APPDATA%\\RustyFytmg\\settings.conf on Windows.")
                            .size(t.font_small)
                            .color(t.text_faint),
                    );
                });
                ui.with_layout(Layout::right_to_left(Align::TOP), |ui| {
                    if ui.button("About RustyFytmg").clicked() {
                        self.dialog = Dialog::About;
                    }
                    if ui.button("Reset all settings").clicked() {
                        self.settings = Settings::default();
                    }
                });
            });
        });
    }
}
