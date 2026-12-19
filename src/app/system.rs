//! App history, Startup apps, Users and Services pages.

use super::*;
use crate::format::{fmt_bytes, fmt_duration_secs, fmt_pct, fmt_rate, fmt_unix_time};
use crate::ui::widgets::*;
use eframe::egui::{Align, Layout, RichText};
use egui_extras::{Column, TableBuilder};
use std::cmp::Ordering;

fn cmp_f32(a: f32, b: f32) -> Ordering {
    a.partial_cmp(&b).unwrap_or(Ordering::Equal)
}

impl RustyApp {
    // -----------------------------------------------------------------------
    // App history
    // -----------------------------------------------------------------------
    pub(super) fn history_view(
        &mut self,
        ui: &mut Ui,
        _ctx: &Context,
        t: &Theme,
        snap: &Snapshot,
    ) {
        let compact = t.variant == UiVariant::Compact;
        if !compact {
            let avail = ui.available_width();
            let gap = t.gap;
            let tile_w = ((avail - gap * 3.0) / 4.0).max(140.0);
            let running = snap.app_history.iter().filter(|e| e.running).count();
            let total_cpu: f64 = snap.app_history.iter().map(|e| e.cpu_time_secs).sum();
            let peak = snap.app_history.iter().map(|e| e.peak_memory).max().unwrap_or(0);
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(gap, gap);
                stat_tile(ui, t, tile_w, "Apps tracked", &snap.app_history.len().to_string(), "Visible windows since launch", t.accent);
                stat_tile(ui, t, tile_w, "Running now", &running.to_string(), "Apps with a window on screen", t.success);
                stat_tile(ui, t, tile_w, "CPU time", &fmt_duration_secs(total_cpu), "Sum of tracked apps", t.cpu_color);
                stat_tile(ui, t, tile_w, "Peak memory", &fmt_bytes(peak), "Largest app working set", t.mem_color);
            });
            ui.add_space(if t.row_height <= 22.0 { 4.0 } else { 8.0 });
        }

        let search_width = if compact { 180.0 } else { 280.0 };
        ui.horizontal(|ui| {
            search_box(ui, t, &mut self.history_search, search_width, "Search apps or publishers");
            if !self.history_search.is_empty() && ui.small_button("x").clicked() {
                self.history_search.clear();
            }
            if ui.button("Clear history").on_hover_text("Reset CPU time, disk and peak memory counters").clicked() {
                self.confirm(
                    "Clear app history",
                    "Reset CPU time, disk and peak memory counters for all tracked apps?".to_string(),
                    "Clear history",
                    Action::ClearAppHistory,
                );
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.label(
                    RichText::new("CPU time and disk use are collected since RustyFytmg started")
                        .size(t.font_small)
                        .color(t.text_faint),
                );
            });
        });
        ui.add_space(if compact { 2.0 } else { 4.0 });

        let query = self.history_search.trim().to_lowercase();
        let sort = self.history_sort;
        let asc = self.history_asc;
        let mut list: Vec<&AppHistoryEntry> = snap
            .app_history
            .iter()
            .filter(|e| {
                query.is_empty()
                    || e.name.to_lowercase().contains(&query)
                    || e.path.to_lowercase().contains(&query)
                    || e.publisher.to_lowercase().contains(&query)
            })
            .collect();
        list.sort_by(|a, b| {
            let ord = match sort {
                HistorySort::Name => a.name.to_lowercase().cmp(&b.name.to_lowercase()),
                HistorySort::Cpu => a.cpu_time_secs.partial_cmp(&b.cpu_time_secs).unwrap_or(Ordering::Equal),
                HistorySort::Memory => a.peak_memory.cmp(&b.peak_memory),
                HistorySort::Disk => a.disk_bytes.cmp(&b.disk_bytes),
                HistorySort::Running => a.running.cmp(&b.running).then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase())),
            };
            if asc { ord } else { ord.reverse() }
        });
        if list.is_empty() {
            empty_state(
                ui,
                t,
                if snap.app_history.is_empty() { "No app history yet" } else { "No apps match your search" },
                if snap.app_history.is_empty() {
                    "Open an app with a window. RustyFytmg records its CPU time, disk I/O and peak memory while it runs."
                } else {
                    "Clear the search box or try another app name."
                },
            );
            return;
        }

        let wide = t.variant != UiVariant::Compact;
        let row_height = t.row_height;
        let mut table = TableBuilder::new(ui)
            .striped(false)
            .resizable(true)
            .cell_layout(Layout::left_to_right(Align::Center))
            .column(Column::remainder().at_least(200.0).clip(true));
        if wide {
            table = table.column(Column::initial(150.0).at_least(90.0).clip(true));
        }
        table = table
            .column(Column::initial(92.0).at_least(74.0).clip(true))
            .column(Column::initial(92.0).at_least(74.0).clip(true))
            .column(Column::initial(88.0).at_least(70.0).clip(true))
            .column(Column::initial(86.0).at_least(70.0).clip(true))
            .column(Column::exact(14.0))
            .min_scrolled_height(0.0)
            .auto_shrink([false, false]);

        table
            .header(t.header_height, |mut header| {
                header.col(|ui| {
                    if sort_header(ui, t, "Name", sort == HistorySort::Name, asc, false) {
                        self.set_history_sort(HistorySort::Name);
                    }
                });
                if wide {
                    header.col(|ui| column_header(ui, t, "Publisher", false));
                }
                header.col(|ui| {
                    if sort_header(ui, t, "CPU time", sort == HistorySort::Cpu, asc, true) {
                        self.set_history_sort(HistorySort::Cpu);
                    }
                });
                header.col(|ui| {
                    if sort_header(ui, t, "Peak memory", sort == HistorySort::Memory, asc, true) {
                        self.set_history_sort(HistorySort::Memory);
                    }
                });
                header.col(|ui| {
                    if sort_header(ui, t, "Disk", sort == HistorySort::Disk, asc, true) {
                        self.set_history_sort(HistorySort::Disk);
                    }
                });
                header.col(|ui| {
                    if sort_header(ui, t, "Status", sort == HistorySort::Running, asc, false) {
                        self.set_history_sort(HistorySort::Running);
                    }
                });
                header.col(|_| {});
            })
            .body(|mut body| {
                body.rows(row_height, list.len(), |mut row| {
                    let idx = row.index();
                    let e = list[idx];
                    let badge = if row_height >= 30.0 { 22.0 } else { 16.0 };
                    row.col(|ui| {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 5.0;
                            name_badge(ui, t, &e.name, badge);
                            if row_height >= 30.0 {
                                ui.vertical(|ui| {
                                    ui.spacing_mut().item_spacing.y = 0.0;
                                    ui.add(
                                        egui::Label::new(RichText::new(&e.name).size(t.font_body).color(t.text))
                                            .truncate()
                                            .selectable(false),
                                    );
                                    if !e.path.is_empty() {
                                        ui.add(
                                            egui::Label::new(RichText::new(&e.path).size(t.font_small).color(t.text_faint))
                                                .truncate()
                                                .selectable(false),
                                        );
                                    }
                                });
                            } else {
                                ui.add(
                                    egui::Label::new(RichText::new(&e.name).size(t.font_body).color(t.text))
                                        .truncate()
                                        .selectable(false),
                                );
                            }
                        });
                    });
                    if wide {
                        row.col(|ui| {
                            let text = if e.publisher.is_empty() { "—" } else { e.publisher.as_str() };
                            ui.add(
                                egui::Label::new(RichText::new(text).size(t.font_small).color(t.text_muted))
                                    .truncate()
                                    .selectable(false),
                            );
                        });
                    }
                    row.col(|ui| {
                        right_cell(ui, RichText::new(fmt_duration_secs(e.cpu_time_secs)).size(t.font_body).color(t.text));
                    });
                    row.col(|ui| {
                        right_cell(ui, RichText::new(fmt_bytes(e.peak_memory)).size(t.font_body).color(t.text));
                    });
                    row.col(|ui| {
                        let text = if e.disk_bytes > 0 { fmt_bytes(e.disk_bytes) } else { "—".to_string() };
                        right_cell(ui, RichText::new(text).size(t.font_body).color(if e.disk_bytes > 0 { t.text } else { t.text_faint }));
                    });
                    row.col(|ui| {
                        if e.running {
                            pill(ui, t, "Running", t.success);
                        } else {
                            pill(ui, t, "Closed", t.text_muted);
                        }
                    });
                    row.col(|_| {});

                    let resp = row.response();
                    resp.context_menu(|ui| {
                        ui.set_min_width(190.0);
                        if e.running && e.hwnd != 0 && ui.button("Switch to").clicked() {
                            self.act(ui.ctx(), Action::SwitchTo { hwnd: e.hwnd });
                            ui.close_menu();
                        }
                        if e.running {
                            if let Some(pid) = e.current_pid {
                                if ui.button("End task").clicked() {
                                    let action = Action::EndTask { pid, hwnd: e.hwnd, name: e.name.clone() };
                                    if self.settings.confirm_end_task {
                                        self.confirm(
                                            "End task",
                                            format!("End '{}' (PID {pid})?\nUnsaved data in this application may be lost.", e.name),
                                            "End task",
                                            action,
                                        );
                                    } else {
                                        self.act(ui.ctx(), action);
                                    }
                                    ui.close_menu();
                                }
                                if ui.button("Go to details").clicked() {
                                    self.go_to_details(pid);
                                    ui.close_menu();
                                }
                            }
                        }
                        ui.separator();
                        if ui.button("Open file location").clicked() {
                            self.act(
                                ui.ctx(),
                                Action::OpenLocation { path: e.path.clone(), label: e.name.clone() },
                            );
                            ui.close_menu();
                        }
                        if ui.button("Copy path").clicked() {
                            ui.ctx().copy_text(e.path.clone());
                            ui.close_menu();
                        }
                    });
                });
            });
    }

    fn set_history_sort(&mut self, sort: HistorySort) {
        if self.history_sort == sort {
            self.history_asc = !self.history_asc;
        } else {
            self.history_sort = sort;
            self.history_asc = !matches!(sort, HistorySort::Cpu | HistorySort::Memory | HistorySort::Disk);
        }
    }

    // -----------------------------------------------------------------------
    // Startup apps
    // -----------------------------------------------------------------------
    pub(super) fn startup_view(
        &mut self,
        ui: &mut Ui,
        _ctx: &Context,
        t: &Theme,
        snap: &Snapshot,
    ) {
        let compact = t.variant == UiVariant::Compact;
        let search_width = if compact { 180.0 } else { 280.0 };
        ui.horizontal(|ui| {
            search_box(ui, t, &mut self.startup_search, search_width, "Search startup apps");
            if !self.startup_search.is_empty() && ui.small_button("x").clicked() {
                self.startup_search.clear();
            }
            if ui.button("Refresh").clicked() {
                self.sampler.refresh();
            }
            ui.label(
                RichText::new("Right-click or double-click an item to enable or disable it")
                    .size(t.font_small)
                    .color(t.text_faint),
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let enabled = snap.startup.iter().filter(|e| e.enabled).count();
                ui.label(
                    RichText::new(format!("{} enabled · {} total", enabled, snap.startup.len()))
                        .size(t.font_small)
                        .color(t.text_faint),
                );
            });
        });
        ui.add_space(if compact { 2.0 } else { 4.0 });

        let query = self.startup_search.trim().to_lowercase();
        let list: Vec<&StartupEntry> = snap
            .startup
            .iter()
            .filter(|e| {
                query.is_empty()
                    || e.name.to_lowercase().contains(&query)
                    || e.command.to_lowercase().contains(&query)
                    || e.publisher.to_lowercase().contains(&query)
                    || e.location.to_lowercase().contains(&query)
            })
            .collect();
        if list.is_empty() {
            empty_state(
                ui,
                t,
                if snap.startup.is_empty() { "No startup items found" } else { "No startup items match your search" },
                "Startup apps come from the Run registry keys and the Startup folders for this user and all users.",
            );
            return;
        }

        let wide = !compact;
        let row_height = t.row_height;
        let ui_ctx = ui.ctx().clone();
        let mut table = TableBuilder::new(ui)
            .striped(false)
            .resizable(true)
            .sense(egui::Sense::click())
            .cell_layout(Layout::left_to_right(Align::Center))
            .column(Column::remainder().at_least(190.0).clip(true));
        if wide {
            table = table.column(Column::initial(140.0).at_least(80.0).clip(true));
        }
        table = table
            .column(Column::initial(92.0).at_least(76.0).clip(true))
            .column(Column::initial(82.0).at_least(64.0).clip(true));
        if wide {
            table = table.column(Column::initial(180.0).at_least(100.0).clip(true));
        }
        table = table
            .column(Column::exact(14.0))
            .min_scrolled_height(0.0)
            .auto_shrink([false, false]);

        table
            .header(t.header_height, |mut header| {
                header.col(|ui| column_header(ui, t, "Name", false));
                if wide {
                    header.col(|ui| column_header(ui, t, "Publisher", false));
                }
                header.col(|ui| column_header(ui, t, "Status", false));
                header.col(|ui| column_header(ui, t, "Impact (est.)", false));
                if wide {
                    header.col(|ui| column_header(ui, t, "Location", false));
                }
                header.col(|_| {});
            })
            .body(|body| {
                body.rows(row_height, list.len(), |mut row| {
                    let idx = row.index();
                    let e = list[idx];
                    let badge = if row_height >= 30.0 { 22.0 } else { 16.0 };
                    row.col(|ui| {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 5.0;
                            name_badge(ui, t, &e.name, badge);
                            if row_height >= 30.0 {
                                ui.vertical(|ui| {
                                    ui.spacing_mut().item_spacing.y = 0.0;
                                    ui.add(
                                        egui::Label::new(RichText::new(&e.name).size(t.font_body).color(t.text))
                                            .truncate()
                                            .selectable(false),
                                    );
                                    ui.add(
                                        egui::Label::new(RichText::new(&e.command).size(t.font_small).color(t.text_faint))
                                            .truncate()
                                            .selectable(false),
                                    );
                                });
                            } else {
                                ui.add(
                                    egui::Label::new(RichText::new(&e.name).size(t.font_body).color(t.text))
                                        .truncate()
                                        .selectable(false),
                                );
                            }
                        });
                    });
                    if wide {
                        row.col(|ui| {
                            let text = if e.publisher.is_empty() { "—" } else { e.publisher.as_str() };
                            ui.add(
                                egui::Label::new(RichText::new(text).size(t.font_small).color(t.text_muted))
                                    .truncate()
                                    .selectable(false),
                            );
                        });
                    }
                    row.col(|ui| {
                        if e.enabled {
                            pill(ui, t, "Enabled", t.success);
                        } else {
                            pill(ui, t, "Disabled", t.text_muted);
                        }
                    });
                    row.col(|ui| {
                        let color = match e.impact {
                            "Low" => t.success,
                            "Medium" => t.warning,
                            "High" => t.danger,
                            _ => t.text_faint,
                        };
                        ui.label(RichText::new(e.impact).size(t.font_small).color(color));
                    });
                    if wide {
                        row.col(|ui| {
                            ui.add(
                                egui::Label::new(RichText::new(&e.location).size(t.font_small).color(t.text_muted))
                                    .truncate()
                                    .selectable(false),
                            );
                        });
                    }
                    row.col(|_| {});

                    let resp = row.response();
                    if resp.double_clicked() {
                        self.act(
                            &ui_ctx,
                            Action::ToggleStartup { id: e.id.clone(), enable: !e.enabled },
                        );
                    }
                    resp.context_menu(|ui| {
                        ui.set_min_width(190.0);
                        let toggle = if e.enabled { "Disable" } else { "Enable" };
                        if ui.button(toggle).clicked() {
                            self.act(
                                &ui_ctx,
                                Action::ToggleStartup { id: e.id.clone(), enable: !e.enabled },
                            );
                            ui.close_menu();
                        }
                        ui.separator();
                        if ui.button("Open file location").clicked() {
                            self.act(
                                &ui_ctx,
                                Action::OpenLocation { path: e.target_path.clone(), label: e.name.clone() },
                            );
                            ui.close_menu();
                        }
                        if ui.button("Copy command").clicked() {
                            ui.ctx().copy_text(e.command.clone());
                            ui.close_menu();
                        }
                        if ui.button("Copy location").clicked() {
                            ui.ctx().copy_text(e.location.clone());
                            ui.close_menu();
                        }
                    });
                });
            });
    }

    // -----------------------------------------------------------------------
    // Users
    // -----------------------------------------------------------------------
    pub(super) fn users_view(
        &mut self,
        ui: &mut Ui,
        _ctx: &Context,
        t: &Theme,
        snap: &Snapshot,
    ) {
        let compact = t.variant == UiVariant::Compact;
        if !compact {
            let avail = ui.available_width();
            let gap = t.gap;
            let tile_w = ((avail - gap * 3.0) / 4.0).max(140.0);
            let active = snap.users.iter().filter(|u| u.state == SessionState::Active).count();
            let disconnected = snap.users.iter().filter(|u| u.state == SessionState::Disconnected).count();
            let mem: u64 = snap.users.iter().map(|u| u.memory).sum();
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(gap, gap);
                stat_tile(ui, t, tile_w, "Users signed in", &snap.users.len().to_string(), "Interactive sessions with a user", t.accent);
                stat_tile(ui, t, tile_w, "Active sessions", &active.to_string(), "Sessions in use right now", t.success);
                stat_tile(ui, t, tile_w, "Disconnected", &disconnected.to_string(), "Sessions kept in memory", t.warning);
                stat_tile(ui, t, tile_w, "Session memory", &fmt_bytes(mem), "Working set of user processes", t.mem_color);
            });
            ui.add_space(if t.row_height <= 22.0 { 4.0 } else { 8.0 });
        }
        ui.horizontal(|ui| {
            ui.label(
                RichText::new("Users and sessions reported by Windows Terminal Services")
                    .size(t.font_small)
                    .color(t.text_faint),
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.label(
                    RichText::new("Right-click a session to sign off or disconnect")
                        .size(t.font_small)
                        .color(t.text_faint),
                );
            });
        });
        ui.add_space(if compact { 2.0 } else { 4.0 });

        if snap.users.is_empty() {
            empty_state(
                ui,
                t,
                "No signed-in users found",
                "Windows did not return any interactive sessions with a user name.",
            );
            return;
        }

        let row_height = t.row_height;
        let mut table = TableBuilder::new(ui)
            .striped(false)
            .resizable(true)
            .sense(egui::Sense::click())
            .cell_layout(Layout::left_to_right(Align::Center))
            .column(Column::remainder().at_least(190.0).clip(true))
            .column(Column::initial(104.0).at_least(82.0).clip(true))
            .column(Column::initial(64.0).at_least(52.0).clip(true))
            .column(Column::initial(86.0).at_least(68.0).clip(true))
            .column(Column::initial(88.0).at_least(68.0).clip(true))
            .column(Column::initial(74.0).at_least(58.0).clip(true))
            .column(Column::initial(58.0).at_least(46.0).clip(true))
            .column(Column::initial(120.0).at_least(80.0).clip(true))
            .column(Column::exact(14.0))
            .min_scrolled_height(0.0)
            .auto_shrink([false, false]);
        table
            .header(t.header_height, |mut header| {
                header.col(|ui| column_header(ui, t, "User", false));
                header.col(|ui| column_header(ui, t, "Status", false));
                for (label, right) in [
                    ("CPU", true),
                    ("Memory", true),
                    ("Disk", true),
                    ("Processes", true),
                    ("Session ID", true),
                    ("Session name", false),
                ] {
                    header.col(|ui| column_header(ui, t, label, right));
                }
                header.col(|_| {});
            })
            .body(|mut body| {
                body.rows(row_height, snap.users.len(), |mut row| {
                    let idx = row.index();
                    let u = &snap.users[idx];
                    let full_user = u.full_user();
                    let is_me = u.session_id == snap.current_session_id;
                    row.col(|ui| {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 5.0;
                            name_badge(ui, t, &u.user, if row_height >= 30.0 { 22.0 } else { 16.0 });
                            ui.add(
                                egui::Label::new(RichText::new(&full_user).size(t.font_body).color(t.text))
                                    .truncate()
                                    .selectable(false),
                            );
                            if is_me {
                                pill(ui, t, "You", t.accent);
                            }
                        });
                    });
                    row.col(|ui| {
                        let color = match u.state {
                            SessionState::Active => t.success,
                            SessionState::Disconnected => t.warning,
                            _ => t.text_muted,
                        };
                        ui.label(RichText::new(u.state.label()).size(t.font_small).color(color));
                    });
                    row.col(|ui| right_cell(ui, RichText::new(fmt_pct(u.cpu)).size(t.font_body).color(t.text)));
                    row.col(|ui| right_cell(ui, RichText::new(fmt_bytes(u.memory)).size(t.font_body).color(t.text)));
                    row.col(|ui| {
                        let text = if u.disk_bps > 0 { fmt_rate(u.disk_bps as f64) } else { "—".to_string() };
                        right_cell(ui, RichText::new(text).size(t.font_body).color(if u.disk_bps > 0 { t.text } else { t.text_faint }));
                    });
                    row.col(|ui| right_cell(ui, RichText::new(u.processes.to_string()).size(t.font_body).color(t.text)));
                    row.col(|ui| right_cell(ui, RichText::new(u.session_id.to_string()).size(t.font_body).color(t.text_muted)));
                    row.col(|ui| {
                        let text = if u.name.is_empty() { "—" } else { u.name.as_str() };
                        ui.add(
                            egui::Label::new(RichText::new(text).size(t.font_small).color(t.text_muted))
                                .truncate()
                                .selectable(false),
                        );
                    });
                    row.col(|_| {});

                    let resp = row.response();
                    resp.context_menu(|ui| {
                        ui.set_min_width(210.0);
                        let must_warn = is_me;
                        let mut signoff = false;
                        let mut disconnect = false;
                        if ui.button("Sign off").clicked() {
                            signoff = true;
                            ui.close_menu();
                        }
                        if ui
                            .add_enabled(u.state == SessionState::Active, egui::Button::new("Disconnect"))
                            .clicked()
                        {
                            disconnect = true;
                            ui.close_menu();
                        }
                        ui.separator();
                        if ui.button("Copy user name").clicked() {
                            ui.ctx().copy_text(full_user.clone());
                            ui.close_menu();
                        }
                        if signoff {
                            let msg = if must_warn {
                                format!("Sign off {full_user}?\nThis is your current session. All apps will close and Windows will sign you out.")
                            } else {
                                format!("Sign off {full_user}?\nAll apps in this session will close and unsaved data may be lost.")
                            };
                            self.confirm(
                                "Sign off user",
                                msg,
                                "Sign off",
                                Action::SignOffSession { id: u.session_id, user: full_user.clone() },
                            );
                        }
                        if disconnect {
                            let msg = if must_warn {
                                format!("Disconnect {full_user}?\nThis is your current session. The desktop will lock and apps keep running.")
                            } else {
                                format!("Disconnect {full_user}?\nApps keep running and the user can reconnect later.")
                            };
                            self.confirm(
                                "Disconnect session",
                                msg,
                                "Disconnect",
                                Action::DisconnectSession { id: u.session_id, user: full_user.clone() },
                            );
                        }
                    });
                });
            });
    }

    // -----------------------------------------------------------------------
    // Services
    // -----------------------------------------------------------------------
    pub(super) fn services_view(
        &mut self,
        ui: &mut Ui,
        _ctx: &Context,
        t: &Theme,
        snap: &Snapshot,
    ) {
        let compact = t.variant == UiVariant::Compact;
        let search_width = if compact { 170.0 } else { 280.0 };
        ui.horizontal(|ui| {
            search_box(ui, t, &mut self.service_search, search_width, "Search name, PID, description, account");
            if !self.service_search.is_empty() && ui.small_button("x").clicked() {
                self.service_search.clear();
            }
            for (filter, label) in [
                (ServiceFilter::All, "All"),
                (ServiceFilter::Running, "Running"),
                (ServiceFilter::Stopped, "Stopped"),
            ] {
                if ui.selectable_label(self.service_filter == filter, label).clicked() {
                    self.service_filter = filter;
                }
            }
            if ui.button("Open Services").on_hover_text("Open the Windows services.msc console").clicked() {
                self.act(ui.ctx(), Action::OpenServicesConsole);
            }
            if ui.button("Refresh").clicked() {
                self.sampler.refresh();
            }
        });
        ui.add_space(if compact { 2.0 } else { 4.0 });

        let query = self.service_search.trim().to_lowercase();
        let filter = self.service_filter;
        let list: Vec<&ServiceInfo> = snap
            .services
            .iter()
            .filter(|s| {
                let state_ok = match filter {
                    ServiceFilter::All => true,
                    ServiceFilter::Running => s.state == ServiceState::Running,
                    ServiceFilter::Stopped => s.state == ServiceState::Stopped,
                };
                let query_ok = query.is_empty()
                    || s.name.to_lowercase().contains(&query)
                    || s.display_name.to_lowercase().contains(&query)
                    || s.description.to_lowercase().contains(&query)
                    || s.account.to_lowercase().contains(&query)
                    || s.pid.to_string() == query;
                state_ok && query_ok
            })
            .collect();
        if list.is_empty() {
            empty_state(
                ui,
                t,
                if snap.services.is_empty() { "No services available" } else { "No services match the filter" },
                if snap.services.is_empty() {
                    "The Service Control Manager did not return any Win32 services."
                } else {
                    "Clear the search box or choose another status filter."
                },
            );
            return;
        }

        let wide = !compact;
        let row_height = t.row_height;
        let mut table = TableBuilder::new(ui)
            .striped(false)
            .resizable(true)
            .sense(egui::Sense::click())
            .cell_layout(Layout::left_to_right(Align::Center))
            .column(Column::remainder().at_least(190.0).clip(true))
            .column(Column::initial(58.0).at_least(48.0).clip(true))
            .column(Column::initial(98.0).at_least(78.0).clip(true))
            .column(Column::initial(96.0).at_least(76.0).clip(true));
        if wide {
            table = table
                .column(Column::initial(120.0).at_least(80.0).clip(true))
                .column(Column::initial(200.0).at_least(110.0).clip(true));
        }
        table = table
            .column(Column::exact(14.0))
            .min_scrolled_height(0.0)
            .auto_shrink([false, false]);

        table
            .header(t.header_height, |mut header| {
                header.col(|ui| column_header(ui, t, "Name", false));
                header.col(|ui| column_header(ui, t, "PID", true));
                header.col(|ui| column_header(ui, t, "Status", false));
                header.col(|ui| column_header(ui, t, "Startup type", false));
                if wide {
                    header.col(|ui| column_header(ui, t, "Log On As", false));
                    header.col(|ui| column_header(ui, t, "Description", false));
                }
                header.col(|_| {});
            })
            .body(|mut body| {
                body.rows(row_height, list.len(), |mut row| {
                    let idx = row.index();
                    let s = list[idx];
                    row.col(|ui| {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 5.0;
                            name_badge(ui, t, &s.name, if row_height >= 30.0 { 22.0 } else { 16.0 });
                            if row_height >= 30.0 {
                                ui.vertical(|ui| {
                                    ui.spacing_mut().item_spacing.y = 0.0;
                                    ui.add(
                                        egui::Label::new(RichText::new(s.sorted_name()).size(t.font_body).color(t.text))
                                            .truncate()
                                            .selectable(false),
                                    );
                                    ui.add(
                                        egui::Label::new(RichText::new(&s.name).size(t.font_small).color(t.text_faint))
                                            .truncate()
                                            .selectable(false),
                                    );
                                });
                            } else {
                                ui.add(
                                    egui::Label::new(RichText::new(s.sorted_name()).size(t.font_body).color(t.text))
                                        .truncate()
                                        .selectable(false),
                                );
                            }
                        });
                    });
                    row.col(|ui| {
                        let text = if s.pid == 0 { "—".to_string() } else { s.pid.to_string() };
                        right_cell(ui, RichText::new(text).size(t.font_body).color(if s.pid == 0 { t.text_faint } else { t.text }));
                    });
                    row.col(|ui| {
                        let color = match s.state {
                            ServiceState::Running => t.success,
                            ServiceState::Stopped => t.text_muted,
                            ServiceState::Paused => t.warning,
                            _ => t.accent,
                        };
                        ui.add(
                            egui::Label::new(RichText::new(s.state.label()).size(t.font_small).color(color))
                                .truncate()
                                .selectable(false),
                        );
                    });
                    row.col(|ui| {
                        ui.add(
                            egui::Label::new(RichText::new(s.start_type.label()).size(t.font_small).color(t.text_muted))
                                .truncate()
                                .selectable(false),
                        );
                    });
                    if wide {
                        row.col(|ui| {
                            let text = if s.account.is_empty() { "—" } else { s.account.as_str() };
                            ui.add(
                                egui::Label::new(RichText::new(text).size(t.font_small).color(t.text_muted))
                                    .truncate()
                                    .selectable(false),
                            );
                        });
                        row.col(|ui| {
                            let text = if s.description.is_empty() { "—" } else { s.description.as_str() };
                            ui.add(
                                egui::Label::new(RichText::new(text).size(t.font_small).color(if s.description.is_empty() { t.text_faint } else { t.text_muted }))
                                    .truncate()
                                    .selectable(false),
                            );
                        });
                    }
                    row.col(|_| {});

                    let resp = row.response();
                    if resp.double_clicked() {
                        self.dialog = Dialog::Properties {
                            pid: s.pid,
                        };
                    }
                    resp.context_menu(|ui| {
                        ui.set_min_width(215.0);
                        let busy = s.state.is_busy();
                        let mut pending: Option<(String, String, String, Action)> = None;
                        let can_start = !busy && matches!(s.state, ServiceState::Stopped | ServiceState::Paused);
                        let can_stop = !busy && matches!(s.state, ServiceState::Running | ServiceState::Paused);
                        let can_restart = !busy && s.state == ServiceState::Running;
                        let can_pause = !busy && s.state == ServiceState::Running;
                        let can_resume = !busy && s.state == ServiceState::Paused;
                        if ui.add_enabled(can_start, egui::Button::new("Start")).clicked() {
                            self.act(ui.ctx(), Action::ServiceAction { name: s.name.clone(), action: ServiceAction::Start });
                            ui.close_menu();
                        }
                        if ui.add_enabled(can_stop, egui::Button::new("Stop")).clicked() {
                            pending = Some((
                                "Stop service".to_string(),
                                format!("Stop '{}'?\nDependent services may also stop and the system may lose functionality.", s.sorted_name()),
                                "Stop".to_string(),
                                Action::ServiceAction { name: s.name.clone(), action: ServiceAction::Stop },
                            ));
                            ui.close_menu();
                        }
                        if ui.add_enabled(can_restart, egui::Button::new("Restart")).clicked() {
                            pending = Some((
                                "Restart service".to_string(),
                                format!("Restart '{}'?\nThe service and its dependents will be unavailable for a moment.", s.sorted_name()),
                                "Restart".to_string(),
                                Action::ServiceAction { name: s.name.clone(), action: ServiceAction::Restart },
                            ));
                            ui.close_menu();
                        }
                        if ui.add_enabled(can_pause, egui::Button::new("Pause")).clicked() {
                            pending = Some((
                                "Pause service".to_string(),
                                format!("Pause '{}'?", s.sorted_name()),
                                "Pause".to_string(),
                                Action::ServiceAction { name: s.name.clone(), action: ServiceAction::Pause },
                            ));
                            ui.close_menu();
                        }
                        if ui.add_enabled(can_resume, egui::Button::new("Resume")).clicked() {
                            self.act(ui.ctx(), Action::ServiceAction { name: s.name.clone(), action: ServiceAction::Resume });
                            ui.close_menu();
                        }
                        ui.separator();
                        if ui
                            .add_enabled(s.pid != 0, egui::Button::new("Go to process"))
                            .clicked()
                        {
                            self.go_to_details(s.pid);
                            ui.close_menu();
                        }
                        ui.menu_button("Startup type", |ui| {
                            for st in [
                                ServiceStartType::Automatic,
                                ServiceStartType::Manual,
                                ServiceStartType::Disabled,
                            ] {
                                if ui.selectable_label(s.start_type == st, st.label()).clicked() {
                                    self.act(
                                        ui.ctx(),
                                        Action::SetServiceStartType { name: s.name.clone(), start_type: st },
                                    );
                                    ui.close_menu();
                                }
                            }
                        });
                        if ui.button("Open Services console").clicked() {
                            self.act(ui.ctx(), Action::OpenServicesConsole);
                            ui.close_menu();
                        }
                        ui.separator();
                        if ui.button("Copy service name").clicked() {
                            ui.ctx().copy_text(s.name.clone());
                            ui.close_menu();
                        }
                        if ui.button("Copy PID").clicked() {
                            ui.ctx().copy_text(s.pid.to_string());
                            ui.close_menu();
                        }
                        if let Some((title, message, label, action)) = pending {
                            self.confirm(&title, message, &label, action);
                        }
                    });
                });
            });

        let _ = (fmt_unix_time, cmp_f32);
    }
}
