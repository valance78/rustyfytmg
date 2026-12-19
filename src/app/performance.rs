//! Performance page: resource navigator with live line charts and statistics.

use super::*;
use crate::format::{fmt_bytes, fmt_pct, fmt_rate, fmt_uptime};
use crate::ui::theme::LayoutKind;
use crate::ui::widgets::*;
use eframe::egui::{Painter, Pos2, Rect, RichText, ScrollArea, Sense, Shape, Stroke};

fn perf_nav_item(
    ui: &mut Ui,
    t: &Theme,
    title: &str,
    subtitle: &str,
    value: &str,
    color: Color32,
    active: bool,
    spark: &[f32],
) -> bool {
    let h = if t.variant == UiVariant::Compact { 42.0 } else { 56.0 };
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), h), Sense::click());
    let radius = CornerRadius::same(t.radius.min(12));
    let painter = ui.painter();
    if active {
        painter.rect_filled(rect, radius, t.accent_soft);
        let bar = Rect::from_min_max(
            Pos2::new(rect.left() + 1.0, rect.top() + 8.0),
            Pos2::new(rect.left() + 4.0, rect.bottom() - 8.0),
        );
        painter.rect_filled(bar, CornerRadius::same(2), t.accent);
    } else if resp.hovered() {
        painter.rect_filled(rect, radius, t.hover);
    }
    let left = rect.left() + 13.0;
    painter.text(
        Pos2::new(left, rect.top() + 9.0),
        Align2::LEFT_TOP,
        title,
        FontId::proportional(t.font_body),
        if active { t.text } else { t.text_muted },
    );
    painter.text(
        Pos2::new(rect.right() - 10.0, rect.top() + 9.0),
        Align2::RIGHT_TOP,
        value,
        FontId::proportional(t.font_body),
        if active { t.accent } else { t.text },
    );
    if t.variant == UiVariant::Compact {
        painter.text(
            Pos2::new(left, rect.bottom() - 14.0),
            Align2::LEFT_CENTER,
            subtitle,
            FontId::proportional(t.font_small),
            t.text_faint,
        );
    } else {
        painter.text(
            Pos2::new(left, rect.top() + 28.0),
            Align2::LEFT_TOP,
            subtitle,
            FontId::proportional(t.font_small),
            t.text_faint,
        );
        let spark_rect = Rect::from_min_max(
            Pos2::new(rect.right() - 76.0, rect.bottom() - 19.0),
            Pos2::new(rect.right() - 10.0, rect.bottom() - 7.0),
        );
        paint_tiny_spark(painter, spark_rect, spark, color);
    }
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp.clicked()
}

fn paint_tiny_spark(painter: &Painter, rect: Rect, values: &[f32], color: Color32) {
    if values.len() < 2 || rect.width() <= 2.0 {
        return;
    }
    let cap = 90usize;
    let n = values.len();
    let max = values.iter().copied().fold(1.0_f32, f32::max).max(1.0);
    let pts: Vec<Pos2> = values
        .iter()
        .enumerate()
        .map(|(i, v)| {
            let x = rect.left() + rect.width() * (i as f32 + (cap - n.min(cap)) as f32) / (cap - 1) as f32;
            let y = rect.bottom() - rect.height() * ((*v / max).clamp(0.0, 1.0));
            Pos2::new(x, y)
        })
        .collect();
    painter.add(Shape::line(pts, Stroke::new(1.4, color)));
}

fn stats_card(ui: &mut Ui, t: &Theme, title: &str, stats: &[(String, String)]) {
    ui.add_space(t.gap);
    card(ui, t, |ui| {
        section_title(ui, t, title, "");
        ui.add_space(4.0);
        let half = stats.len().div_ceil(2);
        ui.columns(2, |cols| {
            for (i, (label, value)) in stats.iter().enumerate() {
                let col = if i < half { &mut cols[0] } else { &mut cols[1] };
                col.label(RichText::new(label).size(t.font_small).color(t.text_muted));
                col.label(RichText::new(value).size(t.font_body).strong().color(t.text));
                col.add_space(5.0);
            }
        });
    });
}

fn kv(label: &str, value: impl Into<String>) -> (String, String) {
    (label.to_string(), value.into())
}

fn link_speed(bits_per_sec: u64) -> String {
    if bits_per_sec == 0 {
        "—".to_string()
    } else if bits_per_sec >= 1_000_000_000 {
        format!("{:.1} Gbps", bits_per_sec as f64 / 1_000_000_000.0)
    } else {
        format!("{:.0} Mbps", bits_per_sec as f64 / 1_000_000.0)
    }
}

impl RustyApp {
    pub(super) fn performance_view(
        &mut self,
        ui: &mut Ui,
        _ctx: &Context,
        t: &Theme,
        snap: &Snapshot,
    ) {
        let nav_width = if t.variant == UiVariant::Compact { 168.0 } else { 196.0 };
        let disk_count = snap.disks.iter().filter(|d| d.label != "Total").count();
        let net_count = snap.networks.len();
        let gpu_count = snap.gpus.len();
        if self.perf_disk_idx >= disk_count {
            self.perf_disk_idx = 0;
        }
        if self.perf_net_idx >= net_count {
            self.perf_net_idx = 0;
        }
        if self.perf_gpu_idx >= gpu_count {
            self.perf_gpu_idx = 0;
        }

        ScrollArea::vertical()
            .id_salt("performance_scroll")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.horizontal_top(|ui| {
                    ui.vertical(|ui| {
                        ui.set_width(nav_width);
                        self.perf_nav(ui, t, snap);
                    });
                    ui.add_space(t.gap + 4.0);
                    ui.vertical(|ui| {
                        self.perf_detail(ui, t, snap);
                    });
                });
                ui.add_space(t.gap);
            });
    }

    fn perf_nav(&mut self, ui: &mut Ui, t: &Theme, snap: &Snapshot) {
        ui.spacing_mut().item_spacing.y = 4.0;
        let cpu_spark: Vec<f32> = self.history.cpu.iter().copied().collect();
        if perf_nav_item(
            ui,
            t,
            "CPU",
            &format!("{} logical processors", snap.logical_cpus.max(snap.per_core.len())),
            &fmt_pct(snap.cpu_total),
            t.cpu_color,
            self.perf_resource == PerfResource::Cpu,
            &cpu_spark,
        ) {
            self.perf_resource = PerfResource::Cpu;
        }
        let mem_spark: Vec<f32> = self.history.memory.iter().copied().collect();
        if perf_nav_item(
            ui,
            t,
            "Memory",
            &format!("{} of {}", fmt_bytes(snap.memory_used), fmt_bytes(snap.memory_total)),
            &fmt_pct(snap.memory_used_pct()),
            t.mem_color,
            self.perf_resource == PerfResource::Memory,
            &mem_spark,
        ) {
            self.perf_resource = PerfResource::Memory;
        }

        let disks: Vec<(String, f32, String, Vec<f32>)> = snap
            .disks
            .iter()
            .filter(|d| d.label != "Total")
            .enumerate()
            .map(|(i, d)| {
                let spark = self
                    .history
                    .disks
                    .get(i)
                    .map(|s| s.values.iter().copied().collect())
                    .unwrap_or_default();
                let subtitle = if d.total_bytes > 0 {
                    format!("{} free of {}", fmt_bytes(d.free_bytes), fmt_bytes(d.total_bytes))
                } else {
                    format!("Read {} · Write {}", fmt_rate(d.read_bps), fmt_rate(d.write_bps))
                };
                (d.label.clone(), d.active_pct, subtitle, spark)
            })
            .collect();
        if disks.is_empty() {
            if perf_nav_item(ui, t, "Disk", "No disk counters", "—", t.disk_color, self.perf_resource == PerfResource::Disk, &[]) {
                self.perf_resource = PerfResource::Disk;
                self.perf_disk_idx = 0;
            }
        } else {
            for (i, (label, active, subtitle, spark)) in disks.iter().enumerate() {
                if perf_nav_item(
                    ui,
                    t,
                    label,
                    subtitle,
                    &fmt_pct(*active),
                    t.disk_color,
                    self.perf_resource == PerfResource::Disk && self.perf_disk_idx == i,
                    spark,
                ) {
                    self.perf_resource = PerfResource::Disk;
                    self.perf_disk_idx = i;
                }
            }
        }

        let nets: Vec<(String, String, f64, Vec<f32>)> = self
            .history
            .nets
            .iter()
            .enumerate()
            .map(|(i, n)| {
                let info = snap.networks.get(i);
                let subtitle = info
                    .map(|x| {
                        if x.description.is_empty() {
                            link_speed(x.link_speed_bps)
                        } else {
                            x.description.clone()
                        }
                    })
                    .unwrap_or_else(|| "Network adapter".to_string());
                let total = n.rx.back().copied().unwrap_or(0.0) + n.tx.back().copied().unwrap_or(0.0);
                (n.key.clone(), subtitle, total as f64, n.rx.iter().copied().collect())
            })
            .collect();
        if nets.is_empty() {
            if perf_nav_item(ui, t, "Network", "No active adapters", "—", t.warning, self.perf_resource == PerfResource::Network, &[]) {
                self.perf_resource = PerfResource::Network;
                self.perf_net_idx = 0;
            }
        } else {
            for (i, (name, subtitle, total, spark)) in nets.iter().enumerate() {
                if perf_nav_item(
                    ui,
                    t,
                    name,
                    subtitle,
                    &fmt_rate(*total),
                    t.warning,
                    self.perf_resource == PerfResource::Network && self.perf_net_idx == i,
                    spark,
                ) {
                    self.perf_resource = PerfResource::Network;
                    self.perf_net_idx = i;
                }
            }
        }

        let gpus: Vec<(String, String, f32, Vec<f32>)> = snap
            .gpus
            .iter()
            .enumerate()
            .map(|(i, g)| {
                let spark = self
                    .history
                    .gpus
                    .get(i)
                    .map(|s| s.values.iter().copied().collect())
                    .unwrap_or_default();
                (
                    g.name.clone(),
                    format!("Dedicated {} · Shared {}", fmt_bytes(g.dedicated_used), fmt_bytes(g.shared_used)),
                    g.utilization,
                    spark,
                )
            })
            .collect();
        if gpus.is_empty() {
            if perf_nav_item(ui, t, "GPU", "No GPU counters", "N/A", t.gpu_color, self.perf_resource == PerfResource::Gpu, &[]) {
                self.perf_resource = PerfResource::Gpu;
                self.perf_gpu_idx = 0;
            }
        } else {
            for (i, (name, subtitle, util, spark)) in gpus.iter().enumerate() {
                if perf_nav_item(
                    ui,
                    t,
                    name,
                    subtitle,
                    &fmt_pct(*util),
                    t.gpu_color,
                    self.perf_resource == PerfResource::Gpu && self.perf_gpu_idx == i,
                    spark,
                ) {
                    self.perf_resource = PerfResource::Gpu;
                    self.perf_gpu_idx = i;
                }
            }
        }
    }

    fn perf_detail(&mut self, ui: &mut Ui, t: &Theme, snap: &Snapshot) {
        let graph_h = match t.layout {
            LayoutKind::Compact => 150.0,
            LayoutKind::Focus => 280.0,
            LayoutKind::Classic => 205.0,
            _ => 225.0,
        };
        let cap = self.history.cap;
        match self.perf_resource {
            PerfResource::Cpu => {
                section_title(ui, t, "CPU", &snap.cpu_name);
                ui.add_space(6.0);
                let values: Vec<f32> = self.history.cpu.iter().copied().collect();
                graph(
                    ui,
                    t,
                    graph_h,
                    &[GraphSeries {
                        values: &values,
                        color: t.cpu_color,
                        label: "Total utilization",
                        glow: true,
                    }],
                    GraphUnit::Percent,
                    Some(100.0),
                    cap,
                );
                let threads: u32 = snap.processes.iter().map(|p| p.threads).sum();
                let handles: u32 = snap.processes.iter().map(|p| p.handles).sum();
                let stats = vec![
                    kv("Utilization", fmt_pct(snap.cpu_total)),
                    kv("Speed", crate::format::fmt_mhz(snap.cpu_base_mhz)),
                    kv("Processes", snap.processes.len().to_string()),
                    kv("Threads", threads.to_string()),
                    kv("Handles", handles.to_string()),
                    kv("Up time", fmt_uptime(snap.uptime_secs)),
                    kv("Sockets", snap.sockets.to_string()),
                    kv("Cores", snap.physical_cores.to_string()),
                    kv("Logical processors", snap.logical_cpus.max(snap.per_core.len()).to_string()),
                    kv(
                        "Virtualization",
                        match snap.virtualization {
                            Some(true) => "Enabled",
                            Some(false) => "Disabled",
                            None => "Unknown",
                        },
                    ),
                    kv("Base speed", crate::format::fmt_mhz(snap.cpu_base_mhz)),
                    kv("Processor", snap.cpu_name.clone()),
                ];
                stats_card(ui, t, "Statistics", &stats);

                ui.add_space(t.gap + 2.0);
                section_title(ui, t, "Logical processors", "Utilization of each logical processor");
                ui.add_space(4.0);
                let core_count = snap.per_core.len().max(1);
                let avail = ui.available_width();
                let cols = if avail >= 880.0 {
                    4
                } else if avail >= 560.0 {
                    3
                } else {
                    2
                };
                let gap = t.gap;
                let tile_w = ((avail - gap * (cols as f32 - 1.0)) / cols as f32).max(120.0);
                let cores_hist: Vec<Vec<f32>> = (0..core_count)
                    .map(|i| {
                        self.history
                            .cores
                            .get(i)
                            .map(|q| q.iter().copied().collect())
                            .unwrap_or_default()
                    })
                    .collect();
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = Vec2::new(gap, gap);
                    for i in 0..core_count {
                        let value = snap.per_core.get(i).copied().unwrap_or(0.0);
                        let inner_w = (tile_w - 2.0 * t.card_margin as f32).max(60.0);
                        t.card_frame().show(ui, |ui| {
                            ui.vertical(|ui| {
                            ui.set_width(inner_w);
                            ui.horizontal(|ui| {
                                ui.label(RichText::new(format!("CPU {}", i)).size(t.font_small).color(t.text_muted));
                                ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                                    ui.label(
                                        RichText::new(fmt_pct(value))
                                            .size(t.font_body)
                                            .strong()
                                            .color(if value >= 80.0 { t.warning } else { t.text }),
                                    );
                                });
                            });
                            crate::ui::widgets::sparkline(
                                ui,
                                t,
                                Vec2::new(inner_w, if t.variant == UiVariant::Compact { 26.0 } else { 34.0 }),
                                cores_hist.get(i).map(|v| v.as_slice()).unwrap_or(&[]),
                                t.cpu_color,
                                cap,
                            );
                            });
                        });
                    }
                });
            }
            PerfResource::Memory => {
                section_title(ui, t, "Memory", &format!("{} of {} in use", fmt_bytes(snap.memory_used), fmt_bytes(snap.memory_total)));
                ui.add_space(6.0);
                let values: Vec<f32> = self.history.memory.iter().copied().collect();
                graph(
                    ui,
                    t,
                    graph_h,
                    &[GraphSeries {
                        values: &values,
                        color: t.mem_color,
                        label: "Memory usage",
                        glow: true,
                    }],
                    GraphUnit::Percent,
                    Some(100.0),
                    cap,
                );
                let stats = vec![
                    kv("In use", fmt_bytes(snap.memory_used)),
                    kv("Available", fmt_bytes(snap.memory_avail)),
                    kv("Committed", format!("{} / {}", fmt_bytes(snap.commit_total), fmt_bytes(snap.commit_limit))),
                    kv("Cached", fmt_bytes(snap.cached_bytes)),
                    kv("Paged pool", fmt_bytes(snap.paged_pool)),
                    kv("Nonpaged pool", fmt_bytes(snap.nonpaged_pool)),
                    kv("Total physical memory", fmt_bytes(snap.memory_total)),
                    kv("Page size", fmt_bytes(snap.page_size)),
                ];
                stats_card(ui, t, "Statistics", &stats);

                ui.add_space(t.gap);
                card(ui, t, |ui| {
                    section_title(ui, t, "Memory composition", "");
                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("In use").size(t.font_small).color(t.text_muted));
                        ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                            ui.label(RichText::new(fmt_pct(snap.memory_used_pct())).size(t.font_small).strong().color(t.text));
                        });
                    });
                    progress_bar(ui, t, snap.memory_used_pct() / 100.0, t.mem_color, 12.0);
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("Committed").size(t.font_small).color(t.text_muted));
                        ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                            let pct = if snap.commit_limit > 0 { snap.commit_total as f32 / snap.commit_limit as f32 * 100.0 } else { 0.0 };
                            ui.label(RichText::new(format!("{} ({})", fmt_bytes(snap.commit_total), fmt_pct(pct))).size(t.font_small).strong().color(t.text));
                        });
                    });
                    let commit_frac = if snap.commit_limit > 0 { snap.commit_total as f32 / snap.commit_limit as f32 } else { 0.0 };
                    progress_bar(ui, t, commit_frac, t.accent, 12.0);
                    ui.add_space(6.0);
                    ui.label(
                        RichText::new(format!("{} in use  ·  {} available  ·  {} committed of {}", fmt_bytes(snap.memory_used), fmt_bytes(snap.memory_avail), fmt_bytes(snap.commit_total), fmt_bytes(snap.commit_limit)))
                            .size(t.font_small)
                            .color(t.text_faint),
                    );
                });
            }
            PerfResource::Disk => {
                let disks: Vec<&DiskPerf> = snap.disks.iter().filter(|d| d.label != "Total").collect();
                let Some(disk) = disks.get(self.perf_disk_idx) else {
                    empty_state(ui, t, "No disk performance counters", "The physical disk counters are not available on this system.");
                    return;
                };
                section_title(ui, t, &disk.label, "Physical disk activity");
                ui.add_space(6.0);
                let values: Vec<f32> = self
                    .history
                    .disks
                    .get(self.perf_disk_idx)
                    .map(|s| s.values.iter().copied().collect())
                    .unwrap_or_default();
                graph(
                    ui,
                    t,
                    graph_h,
                    &[GraphSeries {
                        values: &values,
                        color: t.disk_color,
                        label: "Active time",
                        glow: true,
                    }],
                    GraphUnit::Percent,
                    Some(100.0),
                    cap,
                );
                let free_pct = if disk.total_bytes > 0 {
                    fmt_pct(disk.free_bytes as f32 / disk.total_bytes as f32 * 100.0)
                } else {
                    "—".to_string()
                };
                let stats = vec![
                    kv("Active time", fmt_pct(disk.active_pct)),
                    kv("Read speed", fmt_rate(disk.read_bps)),
                    kv("Write speed", fmt_rate(disk.write_bps)),
                    kv("Capacity", if disk.total_bytes > 0 { fmt_bytes(disk.total_bytes) } else { "—".to_string() }),
                    kv("Free space", if disk.total_bytes > 0 { format!("{} ({free_pct})", fmt_bytes(disk.free_bytes)) } else { "—".to_string() }),
                    kv("Instance", disk.name.clone()),
                ];
                stats_card(ui, t, "Statistics", &stats);

                ui.add_space(t.gap);
                card(ui, t, |ui| {
                    section_title(ui, t, "Volumes", "Logical drives on this computer");
                    ui.add_space(6.0);
                    if snap.volumes.is_empty() {
                        ui.label(RichText::new("No mounted fixed volumes were found.").size(t.font_body).color(t.text_muted));
                    }
                    for v in &snap.volumes {
                        let frac = if v.total_bytes > 0 { v.free_bytes as f32 / v.total_bytes as f32 } else { 0.0 };
                        ui.horizontal(|ui| {
                            ui.label(RichText::new(&v.mount).size(t.font_body).strong().color(t.text));
                            ui.label(RichText::new(&v.label).size(t.font_small).color(t.text_muted));
                            ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                                ui.label(
                                    RichText::new(format!("{} free of {}", fmt_bytes(v.free_bytes), fmt_bytes(v.total_bytes)))
                                        .size(t.font_small)
                                        .color(t.text_muted),
                                );
                            });
                        });
                        progress_bar(ui, t, 1.0 - frac, t.disk_color, 8.0);
                        ui.add_space(6.0);
                    }
                });
            }
            PerfResource::Network => {
                let Some(net) = snap.networks.get(self.perf_net_idx) else {
                    empty_state(ui, t, "No active network adapters", "Connect a network adapter or check that the IP Helper service is running.");
                    return;
                };
                section_title(ui, t, &net.name, &net.description);
                ui.add_space(6.0);
                let (rx, tx) = self
                    .history
                    .nets
                    .get(self.perf_net_idx)
                    .map(|n| (n.rx.iter().copied().collect::<Vec<f32>>(), n.tx.iter().copied().collect::<Vec<f32>>()))
                    .unwrap_or_default();
                let series = [
                    GraphSeries { values: &rx, color: t.net_rx_color, label: "Receive", glow: true },
                    GraphSeries { values: &tx, color: t.net_tx_color, label: "Send", glow: false },
                ];
                graph(ui, t, graph_h, &series, GraphUnit::Rate, None, cap);
                let stats = vec![
                    kv("Receive", fmt_rate(net.received_bps)),
                    kv("Send", fmt_rate(net.sent_bps)),
                    kv("Adapter", net.name.clone()),
                    kv("Description", if net.description.is_empty() { "—".to_string() } else { net.description.clone() }),
                    kv("Link speed", link_speed(net.link_speed_bps)),
                    kv("Active adapters", snap.networks.len().to_string()),
                ];
                stats_card(ui, t, "Statistics", &stats);
            }
            PerfResource::Gpu => {
                let Some(gpu) = snap.gpus.get(self.perf_gpu_idx) else {
                    empty_state(ui, t, "No GPU performance counters", "This system has no WDDM GPU counters, or the graphics driver does not expose them.");
                    return;
                };
                section_title(ui, t, &gpu.name, "Graphics engine utilization");
                ui.add_space(6.0);
                let values: Vec<f32> = self
                    .history
                    .gpus
                    .get(self.perf_gpu_idx)
                    .map(|s| s.values.iter().copied().collect())
                    .unwrap_or_default();
                graph(
                    ui,
                    t,
                    graph_h,
                    &[GraphSeries {
                        values: &values,
                        color: t.gpu_color,
                        label: "GPU utilization",
                        glow: true,
                    }],
                    GraphUnit::Percent,
                    Some(100.0),
                    cap,
                );
                let stats = vec![
                    kv("Utilization", fmt_pct(gpu.utilization)),
                    kv("Dedicated GPU memory", fmt_bytes(gpu.dedicated_used)),
                    kv("Shared GPU memory", fmt_bytes(gpu.shared_used)),
                    kv("Adapters reported", snap.gpus.len().to_string()),
                ];
                stats_card(ui, t, "Statistics", &stats);
            }
        }
    }
}
