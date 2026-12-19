//! Details page: flat process list with PID, user, priority and extra columns.

use super::*;
use crate::format::{fmt_bytes, fmt_pct, fmt_rate};
use crate::ui::widgets::*;
use eframe::egui::{Align, Layout, RichText};
use egui_extras::{Column, TableBuilder};
use std::cmp::Ordering;

fn cmp_f32(a: f32, b: f32) -> Ordering {
    a.partial_cmp(&b).unwrap_or(Ordering::Equal)
}

fn cmp_detail(a: &ProcessInfo, b: &ProcessInfo, sort: DetailsSort) -> Ordering {
    match sort {
        DetailsSort::Name => a.name.to_lowercase().cmp(&b.name.to_lowercase()),
        DetailsSort::Pid => a.pid.cmp(&b.pid),
        DetailsSort::Status => (a.status == ProcessStatus::NotResponding)
            .cmp(&(b.status == ProcessStatus::NotResponding))
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase())),
        DetailsSort::User => a.user.to_lowercase().cmp(&b.user.to_lowercase()),
        DetailsSort::Cpu => cmp_f32(a.cpu, b.cpu),
        DetailsSort::Memory => a.memory.cmp(&b.memory),
        DetailsSort::Description => a.description.to_lowercase().cmp(&b.description.to_lowercase()),
        DetailsSort::Priority => (a.priority.full_label()).cmp(b.priority.full_label()),
        DetailsSort::Threads => a.threads.cmp(&b.threads),
        DetailsSort::Handles => a.handles.cmp(&b.handles),
        DetailsSort::Disk => a.disk_bps().cmp(&b.disk_bps()),
        DetailsSort::Session => a.session_id.cmp(&b.session_id),
    }
}

fn details_matches(p: &ProcessInfo, query: &str) -> bool {
    if query.is_empty() {
        return true;
    }
    let q = query.to_lowercase();
    p.name.to_lowercase().contains(&q)
        || p.title.to_lowercase().contains(&q)
        || p.description.to_lowercase().contains(&q)
        || p.path.to_lowercase().contains(&q)
        || p.publisher.to_lowercase().contains(&q)
        || p.user.to_lowercase().contains(&q)
        || p.user_full.to_lowercase().contains(&q)
        || p.pid.to_string() == q.trim()
}

impl RustyApp {
    pub(super) fn details_view(
        &mut self,
        ui: &mut Ui,
        _ctx: &Context,
        t: &Theme,
        snap: &Snapshot,
    ) {
        let search_width = if t.variant == UiVariant::Compact { 200.0 } else { 320.0 };
        let selected = self.selected_pid.and_then(|pid| snap.process_by_pid(pid));
        ui.horizontal(|ui| {
            search_box(ui, t, &mut self.details_search, search_width, "Search name, PID, user, path, description");
            if !self.details_search.is_empty() && ui.small_button("x").on_hover_text("Clear search").clicked() {
                self.details_search.clear();
            }
            if let Some(p) = selected {
                if ui.button("End task").clicked() {
                    self.request_end_task(p);
                }
                if ui.button("Properties").clicked() {
                    self.dialog = Dialog::Properties { pid: p.pid };
                }
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.label(
                    RichText::new(format!("{} processes", snap.processes.len()))
                        .size(t.font_small)
                        .color(t.text_faint),
                );
            });
        });
        ui.add_space(if t.row_height <= 22.0 { 2.0 } else { 4.0 });

        let query = self.details_search.trim().to_string();
        let sort = self.details_sort;
        let asc = self.details_asc;
        let mut list: Vec<&ProcessInfo> = snap
            .processes
            .iter()
            .filter(|p| details_matches(p, &query))
            .collect();
        list.sort_by(|a, b| {
            let ord = cmp_detail(a, b, sort).then_with(|| a.pid.cmp(&b.pid));
            if asc { ord } else { ord.reverse() }
        });
        if list.is_empty() {
            empty_state(
                ui,
                t,
                "No processes match your search",
                "Try a process name, PID, user name or part of a path.",
            );
            return;
        }

        let extra = self.settings.show_more_details;
        let show_full_account = self.settings.show_full_account;
        let row_height = t.row_height;
        let line_height = (row_height + 1.0).max(22.0);

        let mut table = TableBuilder::new(ui)
            .striped(false)
            .resizable(true)
            .sense(egui::Sense::click())
            .cell_layout(Layout::left_to_right(Align::Center))
            .column(Column::remainder().at_least(170.0).clip(true))
            .column(Column::initial(58.0).at_least(48.0).clip(true))
            .column(Column::initial(96.0).at_least(74.0).clip(true))
            .column(Column::initial(96.0).at_least(70.0).clip(true))
            .column(Column::initial(62.0).at_least(50.0).clip(true))
            .column(Column::initial(84.0).at_least(68.0).clip(true))
            .column(Column::initial(190.0).at_least(110.0).clip(true));
        if extra {
            table = table
                .column(Column::initial(92.0).at_least(72.0).clip(true))
                .column(Column::initial(52.0).at_least(44.0).clip(true))
                .column(Column::initial(56.0).at_least(46.0).clip(true))
                .column(Column::initial(84.0).at_least(66.0).clip(true))
                .column(Column::initial(50.0).at_least(42.0).clip(true));
        }
        table = table
            .column(Column::exact(14.0))
            .min_scrolled_height(0.0)
            .auto_shrink([false, false]);

        table
            .header(t.header_height, |mut header| {
                header.col(|ui| {
                    if sort_header(ui, t, "Name", sort == DetailsSort::Name, asc, false) {
                        self.set_details_sort(DetailsSort::Name);
                    }
                });
                for (label, key, right) in [
                    ("PID", DetailsSort::Pid, false),
                    ("Status", DetailsSort::Status, false),
                    ("User name", DetailsSort::User, false),
                    ("CPU", DetailsSort::Cpu, true),
                    ("Memory", DetailsSort::Memory, true),
                    ("Description", DetailsSort::Description, false),
                ] {
                    header.col(|ui| {
                        if sort_header(ui, t, label, sort == key, asc, right) {
                            self.set_details_sort(key);
                        }
                    });
                }
                if extra {
                    for (label, key, right) in [
                        ("Priority", DetailsSort::Priority, false),
                        ("Threads", DetailsSort::Threads, true),
                        ("Handles", DetailsSort::Handles, true),
                        ("Disk", DetailsSort::Disk, true),
                        ("Session", DetailsSort::Session, true),
                    ] {
                        header.col(|ui| {
                            if sort_header(ui, t, label, sort == key, asc, right) {
                                self.set_details_sort(key);
                            }
                        });
                    }
                }
                header.col(|_| {});
            })
            .body(|mut body| {
                body.rows(line_height, list.len(), |mut row| {
                    let idx = row.index();
                    let p = list[idx];
                    row.set_selected(self.selected_pid == Some(p.pid));
                    row.col(|ui| {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 5.0;
                            name_badge(ui, t, &p.name, if row_height >= 30.0 { 21.0 } else { 16.0 });
                            ui.add(
                                egui::Label::new(RichText::new(&p.name).size(t.font_body).color(t.text))
                                    .truncate()
                                    .selectable(false),
                            );
                        });
                    });
                    row.col(|ui| {
                        right_cell(ui, RichText::new(p.pid.to_string()).size(t.font_body).color(t.text));
                    });
                    row.col(|ui| {
                        let (text, color) = if p.status == ProcessStatus::NotResponding {
                            ("Not responding", t.danger)
                        } else {
                            ("Running", t.success)
                        };
                        ui.add(
                            egui::Label::new(RichText::new(text).size(t.font_small).color(color))
                                .truncate()
                                .selectable(false),
                        );
                    });
                    row.col(|ui| {
                        let user = if show_full_account && !p.user_full.is_empty() {
                            p.user_full.as_str()
                        } else if p.user.is_empty() {
                            "—"
                        } else {
                            p.user.as_str()
                        };
                        ui.add(
                            egui::Label::new(RichText::new(user).size(t.font_body).color(if p.user.is_empty() { t.text_faint } else { t.text }))
                                .truncate()
                                .selectable(false),
                        );
                    });
                    row.col(|ui| {
                        right_cell(
                            ui,
                            RichText::new(fmt_pct(p.cpu))
                                .size(t.font_body)
                                .color(if p.cpu >= 10.0 { cpu_usage_color(t, p.cpu) } else if p.cpu > 0.05 { t.text } else { t.text_faint }),
                        );
                    });
                    row.col(|ui| {
                        right_cell(ui, RichText::new(fmt_bytes(p.memory)).size(t.font_body).color(t.text));
                    });
                    row.col(|ui| {
                        let desc = if p.description.is_empty() { "—" } else { p.description.as_str() };
                        ui.add(
                            egui::Label::new(RichText::new(desc).size(t.font_small).color(if p.description.is_empty() { t.text_faint } else { t.text_muted }))
                                .truncate()
                                .selectable(false),
                        );
                    });
                    if extra {
                        row.col(|ui| {
                            ui.add(
                                egui::Label::new(RichText::new(p.priority.label()).size(t.font_small).color(if p.priority == Priority::Normal { t.text_muted } else { t.text }))
                                    .truncate()
                                    .selectable(false),
                            );
                        });
                        row.col(|ui| {
                            right_cell(ui, RichText::new(p.threads.to_string()).size(t.font_small).color(t.text_muted));
                        });
                        row.col(|ui| {
                            right_cell(ui, RichText::new(p.handles.to_string()).size(t.font_small).color(t.text_muted));
                        });
                        row.col(|ui| {
                            let text = if p.disk_bps() > 0 { fmt_rate(p.disk_bps() as f64) } else { "—".to_string() };
                            right_cell(ui, RichText::new(text).size(t.font_small).color(if p.disk_bps() > 0 { t.text } else { t.text_faint }));
                        });
                        row.col(|ui| {
                            right_cell(ui, RichText::new(p.session_id.to_string()).size(t.font_small).color(t.text_muted));
                        });
                    }
                    row.col(|_| {});

                    let resp = row.response();
                    if resp.clicked() {
                        self.selected_pid = Some(p.pid);
                    }
                    if resp.double_clicked() {
                        self.selected_pid = Some(p.pid);
                        self.dialog = Dialog::Properties { pid: p.pid };
                    }
                    resp.context_menu(|ui| {
                        ui.set_min_width(205.0);
                        if ui.button("End task").clicked() {
                            self.selected_pid = Some(p.pid);
                            self.request_end_task(p);
                            ui.close_menu();
                        }
                        if ui.button("End process tree").clicked() {
                            self.selected_pid = Some(p.pid);
                            self.confirm(
                                "End process tree",
                                format!(
                                    "End '{}' (PID {}) and all child processes?\nUnsaved data in these processes may be lost.",
                                    p.name, p.pid
                                ),
                                "End process tree",
                                Action::EndProcessTree { pid: p.pid, name: p.name.clone() },
                            );
                            ui.close_menu();
                        }
                        ui.menu_button("Set priority", |ui| {
                            for pr in Priority::ALL {
                                if ui.selectable_label(p.priority == pr, pr.full_label()).clicked() {
                                    self.act(ui.ctx(), Action::SetPriority { pid: p.pid, priority: pr });
                                    ui.close_menu();
                                }
                            }
                        });
                        if ui.button("Set affinity...").clicked() {
                            self.open_affinity_dialog(p, snap);
                            ui.close_menu();
                        }
                        let eco_label = if p.is_efficiency { "Disable efficiency mode" } else { "Efficiency mode" };
                        if ui.button(eco_label).clicked() {
                            self.act(ui.ctx(), Action::SetEfficiency { pid: p.pid, enabled: !p.is_efficiency });
                            ui.close_menu();
                        }
                        ui.separator();
                        if ui.button("Create dump file").clicked() {
                            self.act(ui.ctx(), Action::CreateDump { pid: p.pid, name: p.name.clone() });
                            ui.close_menu();
                        }
                        if snap.details_match(p.pid).is_some() && ui.button("Go to service(s)").clicked() {
                            self.go_to_services_for_pid(p.pid);
                            ui.close_menu();
                        }
                        ui.separator();
                        if ui.button("Open file location").clicked() {
                            self.act(
                                ui.ctx(),
                                Action::OpenLocation { path: p.path.clone(), label: p.name.clone() },
                            );
                            ui.close_menu();
                        }
                        if ui.button("Properties").clicked() {
                            self.dialog = Dialog::Properties { pid: p.pid };
                            ui.close_menu();
                        }
                        if ui.button("Copy PID").clicked() {
                            ui.ctx().copy_text(p.pid.to_string());
                            ui.close_menu();
                        }
                        if ui.button("Copy path").clicked() {
                            ui.ctx().copy_text(p.path.clone());
                            ui.close_menu();
                        }
                        if ui.button("Copy full command line").clicked() {
                            ui.ctx().copy_text(format!("\"{}\"", p.path));
                            ui.close_menu();
                        }
                    });
                });
            });
    }

    fn set_details_sort(&mut self, sort: DetailsSort) {
        if self.details_sort == sort {
            self.details_asc = !self.details_asc;
        } else {
            self.details_sort = sort;
            self.details_asc = !matches!(
                sort,
                DetailsSort::Cpu
                    | DetailsSort::Memory
                    | DetailsSort::Threads
                    | DetailsSort::Handles
                    | DetailsSort::Disk
            );
        }
    }
}
