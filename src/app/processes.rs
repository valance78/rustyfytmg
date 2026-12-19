//! Processes page: summary tiles, searchable table, grouped apps/background, actions.

use super::*;
use crate::format::{fmt_pct, fmt_rate};
use crate::ui::widgets::*;
use eframe::egui::{Align, Layout, RichText};
use egui_extras::{Column, TableBuilder};
use std::cmp::Ordering;

enum ProcRow<'a> {
    Header(&'static str, usize),
    Proc(&'a ProcessInfo),
}

fn cmp_f32(a: f32, b: f32) -> Ordering {
    a.partial_cmp(&b).unwrap_or(Ordering::Equal)
}

fn cmp_process(a: &ProcessInfo, b: &ProcessInfo, sort: ProcSort) -> Ordering {
    match sort {
        ProcSort::Name => a
            .display_name()
            .to_lowercase()
            .cmp(&b.display_name().to_lowercase())
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
            .then_with(|| a.pid.cmp(&b.pid)),
        ProcSort::Status => (a.status == ProcessStatus::NotResponding)
            .cmp(&(b.status == ProcessStatus::NotResponding))
            .then_with(|| a.display_name().to_lowercase().cmp(&b.display_name().to_lowercase())),
        ProcSort::Cpu => cmp_f32(a.cpu, b.cpu),
        ProcSort::Memory => a.memory.cmp(&b.memory),
        ProcSort::Disk => a.disk_bps().cmp(&b.disk_bps()),
        ProcSort::Network => a.network_bps.cmp(&b.network_bps),
        ProcSort::Gpu => cmp_f32(a.gpu, b.gpu),
    }
}

fn process_matches(p: &ProcessInfo, query: &str) -> bool {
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
        || p.pid.to_string().contains(&q)
}

impl RustyApp {
    pub(super) fn processes_view(
        &mut self,
        ui: &mut Ui,
        ctx: &Context,
        t: &Theme,
        snap: &Snapshot,
    ) {
        // Summary tiles.
        let avail = ui.available_width();
        let gap = t.gap;
        let tile_w = ((avail - gap * 4.0) / 5.0).max(118.0);
        let (disk_r, disk_w) = snap.total_disk();
        let (net_rx, net_tx) = snap.total_network();
        let gpu = snap.gpu_utilization();
        let gpu_ded: u64 = snap.gpus.iter().map(|g| g.dedicated_used).sum();
        let gpu_shared: u64 = snap.gpus.iter().map(|g| g.shared_used).sum();
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = Vec2::new(gap, gap);
            stat_tile(
                ui,
                t,
                tile_w,
                "CPU",
                &fmt_pct(snap.cpu_total),
                &format!("{} logical CPUs", snap.logical_cpus.max(snap.per_core.len())),
                t.cpu_color,
            );
            stat_tile(
                ui,
                t,
                tile_w,
                "Memory",
                &fmt_pct(snap.memory_used_pct()),
                &format!("{} of {}", fmt_bytes(snap.memory_used), fmt_bytes(snap.memory_total)),
                t.mem_color,
            );
            stat_tile(
                ui,
                t,
                tile_w,
                "Disk",
                &fmt_rate(disk_r + disk_w),
                &format!("Read {} · Write {}", fmt_rate(disk_r), fmt_rate(disk_w)),
                t.disk_color,
            );
            stat_tile(
                ui,
                t,
                tile_w,
                "Network",
                &fmt_rate(net_rx + net_tx),
                &format!("In {} · Out {}", fmt_rate(net_rx), fmt_rate(net_tx)),
                t.warning,
            );
            if snap.gpus.is_empty() {
                stat_tile(ui, t, tile_w, "GPU", "N/A", "No GPU counters on this system", t.gpu_color);
            } else {
                stat_tile(
                    ui,
                    t,
                    tile_w,
                    "GPU",
                    &fmt_pct(gpu),
                    &format!("Dedicated {} · Shared {}", fmt_bytes(gpu_ded), fmt_bytes(gpu_shared)),
                    t.gpu_color,
                );
            }
        });
        ui.add_space(if t.row_height <= 22.0 { 4.0 } else { 8.0 });

        // Toolbar.
        let search_width = if t.variant == UiVariant::Compact { 180.0 } else { 280.0 };
        ui.horizontal(|ui| {
            search_box(ui, t, &mut self.proc_search, search_width, "Search name, PID, publisher, path");
            if !self.proc_search.is_empty() && ui.small_button("x").on_hover_text("Clear search").clicked() {
                self.proc_search.clear();
            }
            if let Some(pid) = self.selected_pid {
                if let Some(p) = snap.process_by_pid(pid) {
                    if ui.button("End task").on_hover_text(format!("End {}", p.display_name())).clicked() {
                        self.request_end_task(p);
                    }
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

        // Filter and sort.
        let query = self.proc_search.trim().to_string();
        let sort = self.proc_sort;
        let asc = self.proc_asc;
        let mut apps: Vec<&ProcessInfo> = snap
            .processes
            .iter()
            .filter(|p| p.is_app && process_matches(p, &query))
            .collect();
        let mut background: Vec<&ProcessInfo> = snap
            .processes
            .iter()
            .filter(|p| !p.is_app && process_matches(p, &query))
            .collect();
        for group in [&mut apps, &mut background] {
            group.sort_by(|a, b| {
                let ord = cmp_process(a, b, sort);
                if asc { ord } else { ord.reverse() }
            });
        }

        let mut rows: Vec<ProcRow<'_>> = Vec::with_capacity(apps.len() + background.len() + 2);
        if !apps.is_empty() {
            rows.push(ProcRow::Header("Apps", apps.len()));
            rows.extend(apps.iter().map(|p| ProcRow::Proc(p)));
        }
        if !background.is_empty() {
            rows.push(ProcRow::Header("Background processes", background.len()));
            rows.extend(background.iter().map(|p| ProcRow::Proc(p)));
        }

        if rows.is_empty() {
            empty_state(
                ui,
                t,
                "No processes match your search",
                "Clear the search box or try a different name, PID or publisher.",
            );
            return;
        }

        let extra = self.settings.show_more_details;
        let show_full_account = self.settings.show_full_account;
        let row_height = t.row_height;

        let mut table = TableBuilder::new(ui)
            .striped(false)
            .resizable(true)
            .sense(egui::Sense::click())
            .cell_layout(Layout::left_to_right(Align::Center))
            .column(Column::remainder().at_least(210.0).clip(true));
        if extra {
            table = table.column(Column::initial(58.0).at_least(48.0).clip(true));
        }
        table = table
            .column(Column::initial(108.0).at_least(78.0).clip(true))
            .column(Column::initial(64.0).at_least(52.0).clip(true))
            .column(Column::initial(86.0).at_least(70.0).clip(true))
            .column(Column::initial(92.0).at_least(70.0).clip(true))
            .column(Column::initial(88.0).at_least(68.0).clip(true))
            .column(Column::initial(56.0).at_least(48.0).clip(true));
        if extra {
            table = table.column(Column::initial(56.0).at_least(46.0).clip(true));
        }
        table = table
            .column(Column::exact(14.0))
            .min_scrolled_height(0.0)
            .auto_shrink([false, false]);

        let total_cols = if extra { 10 } else { 8 };
        let table = table
            .header(t.header_height, |mut header| {
                header.col(|ui| {
                    if sort_header(ui, t, "Name", sort == ProcSort::Name, asc, false) {
                        self.set_proc_sort(ProcSort::Name);
                    }
                });
                if extra {
                    header.col(|ui| {
                        if sort_header(ui, t, "PID", false, true, true) {
                            self.set_proc_sort(ProcSort::Name);
                        }
                    });
                }
                header.col(|ui| {
                    if sort_header(ui, t, "Status", sort == ProcSort::Status, asc, false) {
                        self.set_proc_sort(ProcSort::Status);
                    }
                });
                for (label, key, right) in [
                    ("CPU", ProcSort::Cpu, true),
                    ("Memory", ProcSort::Memory, true),
                    ("Disk", ProcSort::Disk, true),
                    ("Network", ProcSort::Network, true),
                    ("GPU", ProcSort::Gpu, true),
                ] {
                    header.col(|ui| {
                        if sort_header(ui, t, label, sort == key, asc, right) {
                            self.set_proc_sort(key);
                        }
                    });
                }
                if extra {
                    header.col(|ui| {
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            ui.label(RichText::new("Threads").size(t.font_small).strong().color(t.text_muted));
                        });
                    });
                }
                header.col(|_| {});
            })
            .body(|mut body| {
                body.rows(row_height, rows.len(), |mut row| {
                    let idx = row.index();
                    match &rows[idx] {
                        ProcRow::Header(title, count) => {
                            row.set_selected(false);
                            row.col(|ui| {
                                ui.label(
                                    RichText::new(format!("{title} ({count})"))
                                        .size(t.font_small)
                                        .strong()
                                        .color(t.text_muted),
                                );
                            });
                            for _ in 1..total_cols {
                                row.col(|_| {});
                            }
                        }
                        ProcRow::Proc(p) => {
                            row.set_selected(self.selected_pid == Some(p.pid));
                            row.col(|ui| {
                                let badge = if row_height >= 30.0 { 22.0 } else { 16.0 };
                                ui.horizontal(|ui| {
                                    ui.spacing_mut().item_spacing.x = 4.0;
                                    name_badge(ui, t, &p.name, badge);
                                    if row_height >= 30.0 {
                                        ui.vertical(|ui| {
                                            ui.spacing_mut().item_spacing.y = 0.0;
                                            ui.add(
                                                egui::Label::new(
                                                    RichText::new(p.display_name())
                                                        .size(t.font_body)
                                                        .color(t.text),
                                                )
                                                .truncate()
                                                .selectable(false),
                                            );
                                            if !p.title.is_empty() {
                                                ui.add(
                                                    egui::Label::new(
                                                        RichText::new(&p.name)
                                                            .size(t.font_small)
                                                            .color(t.text_faint),
                                                    )
                                                    .truncate()
                                                    .selectable(false),
                                                );
                                            }
                                        });
                                    } else {
                                        ui.add(
                                            egui::Label::new(
                                                RichText::new(p.display_name())
                                                    .size(t.font_body)
                                                    .color(t.text),
                                            )
                                            .truncate()
                                            .selectable(false),
                                        );
                                    }
                                    if p.is_efficiency {
                                        pill(ui, t, "Eco", t.accent);
                                    }
                                });
                            });
                            if extra {
                                row.col(|ui| {
                                    right_cell(ui, RichText::new(p.pid.to_string()).size(t.font_small).color(t.text_muted));
                                });
                            }
                            row.col(|ui| {
                                let (text, color) = if p.status == ProcessStatus::NotResponding {
                                    ("Not responding", t.danger)
                                } else if p.is_app {
                                    ("Running", t.success)
                                } else {
                                    ("Running", t.text_muted)
                                };
                                ui.add(
                                    egui::Label::new(RichText::new(text).size(t.font_small).color(color))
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
                                let text = if p.disk_bps() > 0 {
                                    fmt_rate(p.disk_bps() as f64)
                                } else {
                                    "—".to_string()
                                };
                                right_cell(ui, RichText::new(text).size(t.font_body).color(if p.disk_bps() > 0 { t.text } else { t.text_faint }));
                            });
                            row.col(|ui| {
                                let text = if p.network_bps > 0 {
                                    fmt_rate(p.network_bps as f64)
                                } else {
                                    "—".to_string()
                                };
                                right_cell(ui, RichText::new(text).size(t.font_body).color(if p.network_bps > 0 { t.text } else { t.text_faint }));
                            });
                            row.col(|ui| {
                                let text = if snap.gpus.is_empty() { "—".to_string() } else { fmt_pct(p.gpu) };
                                right_cell(ui, RichText::new(text).size(t.font_body).color(if p.gpu > 0.05 { t.text } else { t.text_faint }));
                            });
                            if extra {
                                row.col(|ui| {
                                    right_cell(ui, RichText::new(p.threads.to_string()).size(t.font_small).color(t.text_muted));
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
                                ui.set_min_width(200.0);
                                if p.is_app && ui.button("Switch to").clicked() {
                                    self.act(ui.ctx(), Action::SwitchTo { hwnd: p.hwnd });
                                    ui.close_menu();
                                }
                                if ui.button("End task").clicked() {
                                    self.selected_pid = Some(p.pid);
                                    self.request_end_task(p);
                                    ui.close_menu();
                                }
                                let eco_label = if p.is_efficiency {
                                    "Disable efficiency mode"
                                } else {
                                    "Efficiency mode"
                                };
                                if ui.button(eco_label).clicked() {
                                    self.act(
                                        ui.ctx(),
                                        Action::SetEfficiency {
                                            pid: p.pid,
                                            enabled: !p.is_efficiency,
                                        },
                                    );
                                    ui.close_menu();
                                }
                                ui.separator();
                                if ui.button("Create dump file").clicked() {
                                    self.act(ui.ctx(), Action::CreateDump { pid: p.pid, name: p.name.clone() });
                                    ui.close_menu();
                                }
                                if ui.button("Go to details").clicked() {
                                    self.go_to_details(p.pid);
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
                                        Action::OpenLocation {
                                            path: p.path.clone(),
                                            label: p.name.clone(),
                                        },
                                    );
                                    ui.close_menu();
                                }
                                if ui.button("Properties").clicked() {
                                    self.dialog = Dialog::Properties { pid: p.pid };
                                    ui.close_menu();
                                }
                                if ui.button("Copy path").clicked() {
                                    ui.ctx().copy_text(p.path.clone());
                                    ui.close_menu();
                                }
                                if show_full_account && !p.user_full.is_empty() && ui.button("Copy full account name").clicked() {
                                    ui.ctx().copy_text(p.user_full.clone());
                                    ui.close_menu();
                                }
                            });
                        }
                    }
                });
            });
    }

    fn set_proc_sort(&mut self, sort: ProcSort) {
        if self.proc_sort == sort {
            self.proc_asc = !self.proc_asc;
        } else {
            self.proc_sort = sort;
            self.proc_asc = !matches!(sort, ProcSort::Cpu | ProcSort::Memory | ProcSort::Disk | ProcSort::Network | ProcSort::Gpu);
        }
    }
}
