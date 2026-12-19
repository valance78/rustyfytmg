//! Application state, six UI shells, navigation, status bar and dialogs.

mod details;
mod performance;
mod processes;
mod settings;
mod system;

use crate::config::{save_settings, Settings};
use crate::format::{fmt_bytes, now_unix_ms};
use crate::model::*;
use crate::sampler::SamplerHandle;
use crate::ui::theme::{LayoutKind, Theme};
use crate::ui::widgets::*;
use eframe::egui::{
    self, Align, Align2, Color32, Context, CornerRadius, FontId, Frame, Key, Layout, Margin,
    RichText, Sense, Stroke, Ui, Vec2, ViewportCommand, Window, WindowLevel,
};
use std::collections::VecDeque;
use std::sync::Arc;
use std::time::Duration;

pub const APP_VERSION: &str = env!("CARGO_PKG_VERSION");

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum TabStyle {
    Classic,
    Pill,
    Underline,
    Compact,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ProcSort {
    Name,
    Status,
    Cpu,
    Memory,
    Disk,
    Network,
    Gpu,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum DetailsSort {
    Name,
    Pid,
    Status,
    User,
    Cpu,
    Memory,
    Description,
    Priority,
    Threads,
    Handles,
    Disk,
    Session,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum HistorySort {
    Name,
    Cpu,
    Memory,
    Disk,
    Running,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ServiceFilter {
    All,
    Running,
    Stopped,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum PerfResource {
    Cpu,
    Memory,
    Disk,
    Network,
    Gpu,
}

impl PerfResource {
    fn label(self) -> &'static str {
        match self {
            PerfResource::Cpu => "CPU",
            PerfResource::Memory => "Memory",
            PerfResource::Disk => "Disk",
            PerfResource::Network => "Wi-Fi / Ethernet",
            PerfResource::Gpu => "GPU",
        }
    }
}

#[derive(Clone)]
pub enum Dialog {
    None,
    RunTask { command: String, admin: bool },
    Confirm {
        title: String,
        message: String,
        confirm_label: String,
        action: Action,
    },
    Info {
        title: String,
        message: String,
    },
    Properties { pid: u32 },
    Affinity { pid: u32, name: String, mask: u64 },
    About,
}

#[derive(Clone, Default)]
pub struct Series {
    pub key: String,
    pub values: VecDeque<f32>,
}

#[derive(Clone)]
pub struct NetSeries {
    pub key: String,
    pub rx: VecDeque<f32>,
    pub tx: VecDeque<f32>,
}

pub struct History {
    pub cap: usize,
    pub cpu: VecDeque<f32>,
    pub cores: Vec<VecDeque<f32>>,
    pub memory: VecDeque<f32>,
    pub disk_total: VecDeque<f32>,
    pub disks: Vec<Series>,
    pub net_rx: VecDeque<f32>,
    pub net_tx: VecDeque<f32>,
    pub nets: Vec<NetSeries>,
    pub gpus: Vec<Series>,
}

impl History {
    pub fn new() -> Self {
        Self {
            cap: 90,
            cpu: VecDeque::new(),
            cores: Vec::new(),
            memory: VecDeque::new(),
            disk_total: VecDeque::new(),
            disks: Vec::new(),
            net_rx: VecDeque::new(),
            net_tx: VecDeque::new(),
            nets: Vec::new(),
            gpus: Vec::new(),
        }
    }

    fn push(queue: &mut VecDeque<f32>, value: f32, cap: usize) {
        queue.push_back(value);
        while queue.len() > cap {
            queue.pop_front();
        }
    }

    fn empty_series(key: &str) -> Series {
        Series {
            key: key.to_string(),
            values: VecDeque::new(),
        }
    }

    pub fn update(&mut self, snap: &Snapshot) {
        let cap = self.cap;
        Self::push(&mut self.cpu, snap.cpu_total, cap);
        Self::push(&mut self.memory, snap.memory_used_pct(), cap);
        let (disk_read, disk_write) = snap.total_disk();
        Self::push(&mut self.disk_total, (disk_read + disk_write) as f32, cap);
        let (rx, tx) = snap.total_network();
        Self::push(&mut self.net_rx, rx as f32, cap);
        Self::push(&mut self.net_tx, tx as f32, cap);

        if self.cores.len() != snap.per_core.len() {
            self.cores.resize_with(snap.per_core.len(), VecDeque::new);
        }
        for (i, core) in snap.per_core.iter().enumerate() {
            Self::push(&mut self.cores[i], *core, cap);
        }

        // Per-disk series (skip the synthetic total row).
        let mut old_disks = std::mem::take(&mut self.disks);
        let mut new_disks = Vec::new();
        for disk in snap.disks.iter().filter(|d| d.label != "Total") {
            let mut series = old_disks
                .iter()
                .position(|s| s.key == disk.name)
                .map(|idx| old_disks.remove(idx))
                .unwrap_or_else(|| Self::empty_series(&disk.name));
            Self::push(&mut series.values, disk.active_pct, cap);
            new_disks.push(series);
        }
        self.disks = new_disks;

        let mut old_nets = std::mem::take(&mut self.nets);
        let mut new_nets = Vec::new();
        for net in &snap.networks {
            let mut series = old_nets
                .iter()
                .position(|s| s.key == net.name)
                .map(|idx| old_nets.remove(idx))
                .unwrap_or_else(|| NetSeries {
                    key: net.name.clone(),
                    rx: VecDeque::new(),
                    tx: VecDeque::new(),
                });
            Self::push(&mut series.rx, net.received_bps as f32, cap);
            Self::push(&mut series.tx, net.sent_bps as f32, cap);
            new_nets.push(series);
        }
        self.nets = new_nets;

        self.gpus.clear();
        for (i, gpu) in snap.gpus.iter().enumerate() {
            let mut series = Self::empty_series(&format!("gpu:{i}:{}", gpu.name));
            Self::push(&mut series.values, gpu.utilization, cap);
            self.gpus.push(series);
        }
    }
}

pub struct RustyApp {
    sampler: SamplerHandle,
    snapshot: Arc<Snapshot>,
    settings: Settings,
    saved_settings: Settings,
    page: Page,

    history: History,
    last_seq: u64,
    last_notice_seq: u64,
    applied_on_top: Option<bool>,

    selected_pid: Option<u32>,
    proc_search: String,
    proc_sort: ProcSort,
    proc_asc: bool,

    details_search: String,
    details_sort: DetailsSort,
    details_asc: bool,

    history_search: String,
    history_sort: HistorySort,
    history_asc: bool,

    startup_search: String,
    service_search: String,
    service_filter: ServiceFilter,
    services_only_running: bool,

    perf_resource: PerfResource,
    perf_disk_idx: usize,
    perf_net_idx: usize,
    perf_gpu_idx: usize,

    dialog: Dialog,
}

impl RustyApp {
    pub fn new(
        _cc: &eframe::CreationContext<'_>,
        settings: Settings,
        page_override: Option<Page>,
    ) -> Self {
        let paused = settings.update_speed == UpdateSpeed::Paused;
        let sampler = SamplerHandle::spawn(settings.update_speed.interval_ms(), paused);
        let snapshot = sampler.latest();
        let page = page_override.unwrap_or(settings.default_page);
        Self {
            sampler,
            snapshot,
            saved_settings: settings.clone(),
            settings,
            page,
            history: History::new(),
            last_seq: 0,
            last_notice_seq: 0,
            applied_on_top: None,
            selected_pid: None,
            proc_search: String::new(),
            proc_sort: ProcSort::Cpu,
            proc_asc: false,
            details_search: String::new(),
            details_sort: DetailsSort::Cpu,
            details_asc: false,
            history_search: String::new(),
            history_sort: HistorySort::Cpu,
            history_asc: false,
            startup_search: String::new(),
            service_search: String::new(),
            service_filter: ServiceFilter::All,
            services_only_running: false,
            perf_resource: PerfResource::Cpu,
            perf_disk_idx: 0,
            perf_net_idx: 0,
            perf_gpu_idx: 0,
            dialog: Dialog::None,
        }
    }

    fn act(&self, ctx: &Context, action: Action) {
        let minimize = self.settings.minimize_on_use
            && matches!(
                action,
                Action::SwitchTo { .. }
                    | Action::OpenLocation { .. }
                    | Action::RunNewTask { .. }
                    | Action::OpenServicesConsole
            );
        self.sampler.act(action);
        if minimize {
            ctx.send_viewport_cmd(ViewportCommand::Minimized(true));
        }
    }

    fn confirm(&mut self, title: &str, message: String, confirm_label: &str, action: Action) {
        self.dialog = Dialog::Confirm {
            title: title.to_string(),
            message,
            confirm_label: confirm_label.to_string(),
            action,
        };
    }

    fn open_affinity_dialog(&mut self, p: &ProcessInfo, snap: &Snapshot) {
        let cpus = snap.logical_cpus.clamp(1, 64) as u32;
        let all = if cpus >= 64 {
            u64::MAX
        } else {
            (1u64 << cpus) - 1
        };
        let mut mask = p.affinity_mask & all;
        if mask == 0 {
            mask = all;
        }
        self.dialog = Dialog::Affinity {
            pid: p.pid,
            name: p.name.clone(),
            mask,
        };
    }

    fn request_end_task(&mut self, p: &ProcessInfo) {
        let action = Action::EndTask {
            pid: p.pid,
            hwnd: p.hwnd,
            name: p.name.clone(),
        };
        if self.settings.confirm_end_task {
            self.confirm(
                "End task",
                format!(
                    "End '{}' (PID {})?\nUnsaved data in this application may be lost.",
                    p.display_name(),
                    p.pid
                ),
                "End task",
                action,
            );
        } else {
            self.sampler.act(action);
        }
    }

    fn go_to_details(&mut self, pid: u32) {
        self.details_search = pid.to_string();
        self.page = Page::Details;
    }

    fn go_to_services_for_pid(&mut self, pid: u32) {
        self.service_filter = ServiceFilter::All;
        self.service_search = pid.to_string();
        self.page = Page::Services;
    }

    fn handle_shortcuts(&mut self, ctx: &Context) {
        let (f5, esc, ctrl_n, page_idx, nav) = ctx.input(|i| {
            let mut nav = None;
            let keys = [
                Key::Num1,
                Key::Num2,
                Key::Num3,
                Key::Num4,
                Key::Num5,
                Key::Num6,
                Key::Num7,
                Key::Num8,
            ];
            if i.modifiers.ctrl {
                for (idx, key) in keys.iter().enumerate() {
                    if i.key_pressed(*key) {
                        nav = Some(idx);
                    }
                }
            }
            let _ = &mut nav;
            (
                i.key_pressed(Key::F5),
                i.key_pressed(Key::Escape),
                i.modifiers.ctrl && i.key_pressed(Key::N),
                nav,
                (),
            )
        });
        let _ = (page_idx, nav);
        if f5 {
            self.sampler.refresh();
        }
        if esc && !matches!(self.dialog, Dialog::None) {
            self.dialog = Dialog::None;
        }
        if ctrl_n {
            self.dialog = Dialog::RunTask {
                command: String::new(),
                admin: false,
            };
        }
    }

    fn navigate_shortcuts(&mut self, ctx: &Context) {
        let keys = [
            Key::Num1,
            Key::Num2,
            Key::Num3,
            Key::Num4,
            Key::Num5,
            Key::Num6,
            Key::Num7,
            Key::Num8,
        ];
        for (idx, key) in keys.iter().enumerate() {
            if ctx.input(|i| i.modifiers.ctrl && i.key_pressed(*key)) {
                if let Some(page) = Page::ALL.get(idx) {
                    self.page = *page;
                }
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Brand, tabs and buttons
// ---------------------------------------------------------------------------

fn brand_mark(ui: &mut Ui, t: &Theme, size: f32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
    let radius = CornerRadius::same((size * 0.28) as u8);
    ui.painter().rect_filled(rect, radius, t.accent);
    ui.painter().text(
        rect.center(),
        Align2::CENTER_CENTER,
        "R",
        FontId::proportional(size * 0.56),
        t.accent_text,
    );
}

fn brand(ui: &mut Ui, t: &Theme, compact: bool) {
    let size = if compact { 22.0 } else { 30.0 };
    brand_mark(ui, t, size);
    ui.add_space(2.0);
    ui.vertical(|ui| {
        ui.spacing_mut().item_spacing.y = 0.0;
        ui.label(
            RichText::new("RustyFytmg")
                .size(if compact { t.font_body + 1.0 } else { t.font_title + 1.0 })
                .strong()
                .color(t.text),
        );
        if !compact {
            ui.label(
                RichText::new("Task Manager")
                    .size(t.font_small)
                    .color(t.text_muted),
            );
        }
    });
}

fn tab_button(ui: &mut Ui, t: &Theme, style: TabStyle, label: &str, active: bool) -> bool {
    let font = FontId::proportional(t.font_body);
    let text_color = match style {
        TabStyle::Pill if active => t.accent_text,
        TabStyle::Underline if active => t.text,
        TabStyle::Compact if active => t.accent,
        _ if active => t.accent,
        _ => t.text_muted,
    };
    let galley = ui
        .painter()
        .layout_no_wrap(label.to_string(), font.clone(), text_color);
    let (pad_x, height, radius) = match style {
        TabStyle::Classic => (13.0, (t.header_height - 2.0).max(24.0), t.radius.min(8) as u8),
        TabStyle::Pill => (15.0, (t.header_height - 4.0).max(26.0), ((t.header_height - 4.0) * 0.5) as u8),
        TabStyle::Underline => (12.0, (t.header_height + 2.0).max(30.0), t.radius.min(8) as u8),
        TabStyle::Compact => (8.0, (t.row_height + 2.0).max(22.0), 3u8),
    };
    let width = galley.size().x + pad_x * 2.0;
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, height), Sense::click());
    let painter = ui.painter();
    let hovered = resp.hovered();
    match style {
        TabStyle::Classic => {
            if active {
                painter.rect_filled(rect.shrink2(Vec2::new(0.0, 1.0)), CornerRadius::same(radius), t.panel);
                painter.rect_stroke(
                    rect.shrink2(Vec2::new(0.0, 1.0)),
                    CornerRadius::same(radius),
                    Stroke::new(1.0, t.border),
                    egui::StrokeKind::Inside,
                );
                painter.rect_filled(
                    egui::Rect::from_min_max(
                        egui::pos2(rect.left() + 1.0, rect.top() + 1.0),
                        egui::pos2(rect.right() - 1.0, rect.top() + 3.0),
                    ),
                    0,
                    t.accent,
                );
            } else if hovered {
                painter.rect_filled(rect.shrink2(Vec2::new(0.0, 1.0)), CornerRadius::same(radius), t.hover);
            }
        }
        TabStyle::Pill => {
            if active {
                painter.rect_filled(rect, CornerRadius::same(radius), t.accent);
            } else if hovered {
                painter.rect_filled(rect, CornerRadius::same(radius), t.hover);
            }
        }
        TabStyle::Underline => {
            if hovered && !active {
                painter.rect_filled(rect.shrink2(Vec2::new(0.0, 3.0)), CornerRadius::same(radius), t.hover);
            }
            if active {
                let bar = egui::Rect::from_min_max(
                    egui::pos2(rect.left() + 8.0, rect.bottom() - 3.0),
                    egui::pos2(rect.right() - 8.0, rect.bottom()),
                );
                painter.rect_filled(bar, CornerRadius::same(2), t.accent);
            }
        }
        TabStyle::Compact => {
            if active {
                painter.rect_filled(rect, CornerRadius::same(radius), t.accent_soft);
            } else if hovered {
                painter.rect_filled(rect, CornerRadius::same(radius), t.hover);
            }
        }
    }
    painter.text(
        egui::pos2(rect.left() + pad_x, rect.center().y),
        Align2::LEFT_CENTER,
        label,
        font,
        if active {
            text_color
        } else if hovered {
            t.text
        } else {
            t.text_muted
        },
    );
    if hovered {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp.clicked()
}

fn side_nav_button(ui: &mut Ui, t: &Theme, page: Page, active: bool, dashboard: bool) -> bool {
    let height = if dashboard { 34.0 } else { 38.0 };
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), height), Sense::click());
    let painter = ui.painter();
    let radius = CornerRadius::same(if dashboard { 6 } else { 9 });
    if active {
        painter.rect_filled(rect, radius, t.accent_soft);
    } else if resp.hovered() {
        painter.rect_filled(rect, radius, t.hover);
    }
    if active {
        if dashboard {
            let bar = egui::Rect::from_min_max(
                egui::pos2(rect.left() + 1.0, rect.top() + 7.0),
                egui::pos2(rect.left() + 4.0, rect.bottom() - 7.0),
            );
            painter.rect_filled(bar, CornerRadius::same(2), t.accent);
        } else {
            painter.circle_filled(egui::pos2(rect.left() + 11.0, rect.center().y), 3.0, t.accent);
        }
    }
    let glyph_x = if dashboard { 16.0 } else { 25.0 };
    let color = if active { t.accent } else { t.text_muted };
    painter.text(
        egui::pos2(rect.left() + glyph_x, rect.center().y),
        Align2::CENTER_CENTER,
        page.glyph(),
        FontId::proportional(t.font_body + 1.0),
        color,
    );
    painter.text(
        egui::pos2(rect.left() + 38.0, rect.center().y),
        Align2::LEFT_CENTER,
        page.short_label(),
        FontId::proportional(t.font_body),
        if active { t.text } else { t.text_muted },
    );
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp.clicked()
}

fn filled_button(ui: &mut Ui, t: &Theme, label: &str, fill: Color32, text_color: Color32) -> egui::Response {
    ui.add(
        egui::Button::new(
            RichText::new(label)
                .size(t.font_body)
                .strong()
                .color(text_color),
        )
        .fill(fill)
        .stroke(Stroke::NONE),
    )
}

// ---------------------------------------------------------------------------
// Shell rendering
// ---------------------------------------------------------------------------

impl RustyApp {
    fn content_frame(&self, t: &Theme) -> Frame {
        Frame::new()
            .fill(t.bg)
            .inner_margin(Margin::same(t.pad.max(6.0) as i8))
    }

    fn style_controls(&mut self, ui: &mut Ui, t: &Theme, compact: bool) {
        let style_width = if compact { 88.0 } else { 116.0 };
        egui::ComboBox::from_id_salt("style_select")
            .width(style_width)
            .selected_text(RichText::new(self.settings.ui.label()).size(t.font_body))
            .show_ui(ui, |ui| {
                for v in UiVariant::ALL {
                    ui.selectable_value(&mut self.settings.ui, v, v.label());
                }
            });
        let speed_width = if compact { 86.0 } else { 104.0 };
        egui::ComboBox::from_id_salt("speed_select")
            .width(speed_width)
            .selected_text(RichText::new(self.settings.update_speed.label()).size(t.font_body))
            .show_ui(ui, |ui| {
                for s in UpdateSpeed::ALL {
                    ui.selectable_value(&mut self.settings.update_speed, s, s.label());
                }
            });
    }

    fn quick_controls_right_to_left(&mut self, ui: &mut Ui, t: &Theme, compact: bool) {
        let run_label = if compact { "Run" } else { "Run new task" };
        if filled_button(ui, t, run_label, t.accent, t.accent_text).clicked() {
            self.dialog = Dialog::RunTask {
                command: String::new(),
                admin: false,
            };
        }
        let refresh_label = "Refresh";
        if ui
            .button(RichText::new(refresh_label).size(t.font_body))
            .on_hover_text("Refresh now (F5)")
            .clicked()
        {
            self.sampler.refresh();
        }
        self.style_controls(ui, t, compact);
    }

    fn render_classic_menu(&mut self, ctx: &Context, t: &Theme) {
        let frame = Frame::new()
            .fill(t.sidebar)
            .inner_margin(Margin::symmetric((t.pad + 2.0) as i8, 3));
        egui::TopBottomPanel::top("classic_menu")
            .frame(frame)
            .show(ctx, |ui| {
                egui::menu::bar(ui, |ui| {
                    ui.menu_button("File", |ui| {
                        if ui.button("Run new task...").clicked() {
                            self.dialog = Dialog::RunTask {
                                command: String::new(),
                                admin: false,
                            };
                            ui.close_menu();
                        }
                        ui.separator();
                        if ui.button("Exit").clicked() {
                            ui.ctx().send_viewport_cmd(ViewportCommand::Close);
                            ui.close_menu();
                        }
                    });
                    ui.menu_button("Options", |ui| {
                        ui.checkbox(&mut self.settings.always_on_top, "Always on top");
                        ui.checkbox(&mut self.settings.minimize_on_use, "Minimize on use");
                        ui.checkbox(&mut self.settings.show_full_account, "Show full account name");
                        ui.checkbox(&mut self.settings.show_more_details, "Show more details");
                        ui.checkbox(&mut self.settings.confirm_end_task, "Confirm before ending tasks");
                        ui.separator();
                        ui.menu_button("Update speed", |ui| {
                            for speed in UpdateSpeed::ALL {
                                if ui
                                    .selectable_label(self.settings.update_speed == speed, speed.label())
                                    .clicked()
                                {
                                    self.settings.update_speed = speed;
                                    ui.close_menu();
                                }
                            }
                        });
                        ui.separator();
                        if ui.button("Reset settings").clicked() {
                            self.settings = Settings::default();
                            ui.close_menu();
                        }
                    });
                    ui.menu_button("View", |ui| {
                        if ui.button("Refresh now    F5").clicked() {
                            self.sampler.refresh();
                            ui.close_menu();
                        }
                        ui.separator();
                        for page in Page::ALL {
                            if ui
                                .selectable_label(self.page == page, page.label())
                                .clicked()
                            {
                                self.page = page;
                                ui.close_menu();
                            }
                        }
                        ui.separator();
                        ui.menu_button("UI style", |ui| {
                            for v in UiVariant::ALL {
                                if ui
                                    .selectable_label(self.settings.ui == v, v.label())
                                    .clicked()
                                {
                                    self.settings.ui = v;
                                    ui.close_menu();
                                }
                            }
                        });
                    });
                    ui.menu_button("Help", |ui| {
                        if ui.button("About RustyFytmg").clicked() {
                            self.dialog = Dialog::About;
                            ui.close_menu();
                        }
                        if ui.button("Keyboard shortcuts").clicked() {
                            self.dialog = Dialog::Info {
                                title: "Keyboard shortcuts".to_string(),
                                message: "F5 — refresh now\nCtrl+N — run new task\nCtrl+1 … Ctrl+8 — switch page\nEsc — close a dialog".to_string(),
                            };
                            ui.close_menu();
                        }
                    });
                });
            });
    }

    fn render_classic_tabs(&mut self, ctx: &Context, t: &Theme) {
        let frame = Frame::new()
            .fill(t.bg)
            .inner_margin(Margin::symmetric((t.pad + 2.0) as i8, 5));
        egui::TopBottomPanel::top("classic_tabs")
            .frame(frame)
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    for page in Page::ALL {
                        if tab_button(ui, t, TabStyle::Classic, page.label(), self.page == page) {
                            self.page = page;
                        }
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        self.quick_controls_right_to_left(ui, t, false);
                    });
                });
            });
    }

    fn render_modern_header(&mut self, ctx: &Context, t: &Theme, pill: bool) {
        let frame = Frame::new()
            .fill(t.bg)
            .inner_margin(Margin::symmetric((t.pad + 4.0) as i8, 10));
        egui::TopBottomPanel::top("modern_header")
            .frame(frame)
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    brand(ui, t, false);
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        self.quick_controls_right_to_left(ui, t, false);
                    });
                });
                ui.add_space(if pill { 8.0 } else { 6.0 });
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = if pill { 6.0 } else { 2.0 };
                    for page in Page::ALL {
                        let style = if pill { TabStyle::Pill } else { TabStyle::Underline };
                        if tab_button(ui, t, style, page.label(), self.page == page) {
                            self.page = page;
                        }
                    }
                });
            });
    }

    fn render_compact_header(&mut self, ctx: &Context, t: &Theme) {
        let frame = Frame::new()
            .fill(t.panel)
            .inner_margin(Margin::symmetric(8, 4));
        egui::TopBottomPanel::top("compact_header")
            .frame(frame)
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    brand(ui, t, true);
                    ui.add_space(4.0);
                    ui.separator();
                    for page in Page::ALL {
                        if tab_button(ui, t, TabStyle::Compact, page.short_label(), self.page == page) {
                            self.page = page;
                        }
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        self.quick_controls_right_to_left(ui, t, true);
                    });
                });
            });
    }

    fn render_side_nav(&mut self, ctx: &Context, t: &Theme, dashboard: bool) {
        let frame = Frame::new()
            .fill(t.sidebar)
            .inner_margin(Margin::symmetric(10, 16));
        egui::SidePanel::left("side_nav")
            .resizable(false)
            .exact_width(t.sidebar_width)
            .frame(frame)
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    brand_mark(ui, t, 30.0);
                    ui.add_space(2.0);
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 0.0;
                        ui.label(RichText::new("RustyFytmg").size(t.font_title).strong().color(t.text));
                        ui.label(RichText::new("TASK MANAGER").size((t.font_small - 1.5).max(9.0)).color(t.text_faint));
                    });
                });
                ui.add_space(20.0);
                ui.label(
                    RichText::new("MONITOR")
                        .size((t.font_small - 1.0).max(9.0))
                        .color(t.text_faint),
                );
                ui.add_space(4.0);
                ui.spacing_mut().item_spacing.y = 3.0;
                for page in Page::ALL {
                    if side_nav_button(ui, t, page, self.page == page, dashboard) {
                        self.page = page;
                    }
                }

                ui.with_layout(Layout::bottom_up(Align::LEFT), |ui| {
                    ui.label(
                        RichText::new(format!("RustyFytmg {APP_VERSION}"))
                            .size(t.font_small)
                            .color(t.text_faint),
                    );
                    ui.add_space(4.0);
                    ui.horizontal(|ui| {
                        let (color, text) = if self.snapshot.demo {
                            (t.warning, "Demo data")
                        } else if self.snapshot.is_elevated {
                            (t.success, "Administrator")
                        } else {
                            (t.text_muted, "Standard user")
                        };
                        let (dot, _) = ui.allocate_exact_size(Vec2::splat(8.0), Sense::hover());
                        ui.painter().circle_filled(dot.center(), 3.0, color);
                        ui.label(RichText::new(text).size(t.font_small).color(t.text_muted));
                    });
                    ui.add_space(8.0);
                    ui.label(
                        RichText::new("Native Win32 sampling")
                            .size(t.font_small)
                            .color(t.text_faint),
                    );
                    ui.add_space(8.0);
                });
            });
    }

    fn render_status_panel(&mut self, ctx: &Context, t: &Theme, snap: &Snapshot) {
        let frame = Frame::new()
            .fill(t.sidebar)
            .inner_margin(Margin::symmetric((t.pad + 2.0) as i8, 4));
        egui::TopBottomPanel::bottom("status_bar")
            .frame(frame)
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    let paused = self.settings.update_speed == UpdateSpeed::Paused;
                    let (dot_color, status_text) = if snap.demo {
                        (t.warning, "Demo data — Windows APIs are available only on Windows".to_string())
                    } else if snap.seq == 0 {
                        (t.text_muted, "Collecting the first sample...".to_string())
                    } else if paused {
                        (t.text_muted, "Updates paused".to_string())
                    } else {
                        let age = now_unix_ms().saturating_sub(snap.collected_ms);
                        if age < 1200 {
                            (t.success, "Updated just now".to_string())
                        } else {
                            (t.success, format!("Updated {:.1} s ago", age as f64 / 1000.0))
                        }
                    };
                    let (dot, _) = ui.allocate_exact_size(Vec2::splat(8.0), Sense::hover());
                    ui.painter().circle_filled(dot.center(), 3.0, dot_color);
                    ui.label(RichText::new(status_text).size(t.font_small).color(t.text_muted));
                    ui.label(
                        RichText::new(format!(
                            "• {} processes • {} services",
                            snap.processes.len(),
                            snap.services.len()
                        ))
                        .size(t.font_small)
                        .color(t.text_faint),
                    );
                    if let Some(notice) = &snap.notice {
                        ui.label(
                            RichText::new(format!("• {}", notice.text))
                                .size(t.font_small)
                                .color(if notice.error { t.danger } else { t.text }),
                        );
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.label(
                            RichText::new(format!("RustyFytmg {APP_VERSION}"))
                                .size(t.font_small)
                                .color(t.text_faint),
                        );
                        ui.add_space(10.0);
                        let (role, color) = if snap.is_elevated {
                            ("Administrator", t.success)
                        } else {
                            ("Standard user", t.text_muted)
                        };
                        ui.label(RichText::new(role).size(t.font_small).color(color));
                    });
                });
            });
    }

    fn render_page_heading(&mut self, ui: &mut Ui, t: &Theme, page: Page, with_controls: bool) {
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 2.0;
                heading(ui, t, page.label());
                ui.label(
                    RichText::new(page_subtitle(page))
                        .size(t.font_small)
                        .color(t.text_muted),
                );
            });
            if with_controls {
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if filled_button(ui, t, "Run new task", t.accent, t.accent_text).clicked() {
                        self.dialog = Dialog::RunTask {
                            command: String::new(),
                            admin: false,
                        };
                    }
                    if ui.button("Refresh").on_hover_text("Refresh now (F5)").clicked() {
                        self.sampler.refresh();
                    }
                    egui::ComboBox::from_id_salt("style_select")
                        .width(116.0)
                        .selected_text(self.settings.ui.label())
                        .show_ui(ui, |ui| {
                            for v in UiVariant::ALL {
                                ui.selectable_value(&mut self.settings.ui, v, v.label());
                            }
                        });
                });
            }
        });
    }

    fn render_page_content(&mut self, ui: &mut Ui, ctx: &Context, t: &Theme, snap: &Snapshot) {
        match self.page {
            Page::Processes => self.processes_view(ui, ctx, t, snap),
            Page::Performance => self.performance_view(ui, ctx, t, snap),
            Page::AppHistory => self.history_view(ui, ctx, t, snap),
            Page::Startup => self.startup_view(ui, ctx, t, snap),
            Page::Users => self.users_view(ui, ctx, t, snap),
            Page::Details => self.details_view(ui, ctx, t, snap),
            Page::Services => self.services_view(ui, ctx, t, snap),
            Page::Settings => self.settings_view(ui, ctx, t, snap),
        }
    }

    fn render_shell(&mut self, ctx: &Context, t: &Theme, snap: &Snapshot) {
        self.navigate_shortcuts(ctx);
        match t.layout {
            LayoutKind::Classic => {
                self.render_classic_menu(ctx, t);
                self.render_classic_tabs(ctx, t);
                self.render_status_panel(ctx, t, snap);
                let frame = self.content_frame(t);
                egui::CentralPanel::default().frame(frame).show(ctx, |ui| {
                    self.render_page_content(ui, ctx, t, snap);
                });
            }
            LayoutKind::Fluent => {
                self.render_modern_header(ctx, t, true);
                self.render_status_panel(ctx, t, snap);
                let frame = self.content_frame(t);
                egui::CentralPanel::default().frame(frame).show(ctx, |ui| {
                    ui.add_space(2.0);
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 2.0;
                        heading(ui, t, self.page.label());
                        ui.label(
                            RichText::new(page_subtitle(self.page))
                                .size(t.font_body)
                                .color(t.text_muted),
                        );
                    });
                    ui.add_space(6.0);
                    self.render_page_content(ui, ctx, t, snap);
                });
            }
            LayoutKind::Focus => {
                self.render_modern_header(ctx, t, false);
                self.render_status_panel(ctx, t, snap);
                let frame = Frame::new()
                    .fill(t.bg)
                    .inner_margin(Margin::symmetric((t.pad + 10.0) as i8, t.pad as i8));
                egui::CentralPanel::default().frame(frame).show(ctx, |ui| {
                    ui.add_space(4.0);
                    heading(ui, t, self.page.label());
                    ui.add_space(2.0);
                    ui.label(
                        RichText::new(page_subtitle(self.page))
                            .size(t.font_body)
                            .color(t.text_muted),
                    );
                    ui.add_space(10.0);
                    self.render_page_content(ui, ctx, t, snap);
                });
            }
            LayoutKind::Compact => {
                self.render_compact_header(ctx, t);
                self.render_status_panel(ctx, t, snap);
                let frame = Frame::new()
                    .fill(t.bg)
                    .inner_margin(Margin::same((t.pad.max(5.0)) as i8));
                egui::CentralPanel::default().frame(frame).show(ctx, |ui| {
                    self.render_page_content(ui, ctx, t, snap);
                });
            }
            LayoutKind::Dashboard | LayoutKind::Sidebar => {
                let dashboard = t.layout == LayoutKind::Dashboard;
                self.render_side_nav(ctx, t, dashboard);
                self.render_status_panel(ctx, t, snap);
                let frame = self.content_frame(t);
                egui::CentralPanel::default().frame(frame).show(ctx, |ui| {
                    ui.add_space(2.0);
                    self.render_page_heading(ui, t, self.page, true);
                    ui.add_space(6.0);
                    self.render_page_content(ui, ctx, t, snap);
                });
            }
        }
    }

    fn show_dialogs(&mut self, ctx: &Context, t: &Theme, snap: &Snapshot) {
        if matches!(self.dialog, Dialog::None) {
            return;
        }
        let mut close = false;
        let mut action: Option<Action> = None;
        let mut choose_style: Option<UiVariant> = None;

        match &mut self.dialog {
            Dialog::None => {}
            Dialog::RunTask { command, admin } => {
                Window::new("Run new task")
                    .collapsible(false)
                    .resizable(false)
                    .anchor(Align2::CENTER_CENTER, [0.0, 0.0])
                    .show(ctx, |ui| {
                        ui.set_width(430.0);
                        ui.label(RichText::new("Enter a program, folder, document, or Internet resource. Windows will open it for you.").size(t.font_body).color(t.text_muted));
                        ui.add_space(6.0);
                        let edit = ui.add(
                            egui::TextEdit::singleline(command)
                                .hint_text("e.g. notepad, cmd, https://example.com")
                                .desired_width(f32::INFINITY),
                        );
                        if edit.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
                            if !command.trim().is_empty() {
                                action = Some(Action::RunNewTask {
                                    command: command.trim().to_string(),
                                    admin: *admin,
                                });
                            }
                        }
                        ui.add_space(6.0);
                        ui.checkbox(admin, "Create this task with administrative privileges");
                        ui.add_space(10.0);
                        ui.horizontal(|ui| {
                            if filled_button(ui, t, "Create this task", t.accent, t.accent_text).clicked()
                                && !command.trim().is_empty()
                            {
                                action = Some(Action::RunNewTask {
                                    command: command.trim().to_string(),
                                    admin: *admin,
                                });
                            }
                            if ui.button("Cancel").clicked() {
                                close = true;
                            }
                        });
                    });
            }
            Dialog::Confirm {
                title,
                message,
                confirm_label,
                action: act,
            } => {
                let mut confirmed = false;
                Window::new(title.as_str())
                    .collapsible(false)
                    .resizable(false)
                    .anchor(Align2::CENTER_CENTER, [0.0, 0.0])
                    .show(ctx, |ui| {
                        ui.set_width(420.0);
                        for line in message.lines() {
                            ui.label(RichText::new(line).size(t.font_body).color(t.text));
                        }
                        ui.add_space(10.0);
                        ui.horizontal(|ui| {
                            if act_is_destructive(act) {
                                if filled_button(ui, t, confirm_label, t.danger, Color32::WHITE).clicked() {
                                    confirmed = true;
                                }
                            } else if filled_button(ui, t, confirm_label, t.accent, t.accent_text).clicked() {
                                confirmed = true;
                            }
                            if ui.button("Cancel").clicked() {
                                close = true;
                            }
                        });
                    });
                if confirmed {
                    action = Some(act.clone());
                }
            }
            Dialog::Info { title, message } => {
                Window::new(title.as_str())
                    .collapsible(false)
                    .resizable(false)
                    .anchor(Align2::CENTER_CENTER, [0.0, 0.0])
                    .show(ctx, |ui| {
                        ui.set_width(420.0);
                        for line in message.lines() {
                            ui.label(RichText::new(line).size(t.font_body).color(t.text));
                        }
                        ui.add_space(10.0);
                        if filled_button(ui, t, "Got it", t.accent, t.accent_text).clicked() {
                            close = true;
                        }
                    });
            }
            Dialog::Properties { pid } => {
                Window::new("Process properties")
                    .collapsible(false)
                    .resizable(false)
                    .anchor(Align2::CENTER_CENTER, [0.0, 0.0])
                    .show(ctx, |ui| {
                        ui.set_width(560.0);
                        if let Some(p) = snap.process_by_pid(*pid) {
                            ui.horizontal(|ui| {
                                name_badge(ui, t, &p.name, 38.0);
                                ui.add_space(4.0);
                                ui.vertical(|ui| {
                                    ui.spacing_mut().item_spacing.y = 2.0;
                                    ui.label(RichText::new(p.display_name()).size(t.font_title).strong().color(t.text));
                                    ui.label(RichText::new(if p.description.is_empty() { p.name.as_str() } else { p.description.as_str() }).size(t.font_small).color(t.text_muted));
                                });
                            });
                            ui.add_space(8.0);
                            egui::Grid::new("props_grid")
                                .num_columns(2)
                                .spacing([18.0, 5.0])
                                .striped(false)
                                .show(ui, |ui| {
                                    let mut row = |k: &str, v: String| {
                                        ui.label(RichText::new(k).size(t.font_small).color(t.text_muted));
                                        ui.label(RichText::new(v).size(t.font_body).color(t.text));
                                        ui.end_row();
                                    };
                                    row("PID", p.pid.to_string());
                                    row("Parent PID", p.parent_pid.to_string());
                                    row("Status", p.status.label().to_string());
                                    row("User", if self.settings.show_full_account && !p.user_full.is_empty() { p.user_full.clone() } else { p.user.clone() });
                                    row("Session", p.session_id.to_string());
                                    row("Path", if p.path.is_empty() { "—".to_string() } else { p.path.clone() });
                                    row("Publisher", if p.publisher.is_empty() { "—".to_string() } else { p.publisher.clone() });
                                    row("Started", crate::format::fmt_unix_time(p.start_time_unix));
                                    row("CPU time", crate::format::fmt_duration_secs(p.cpu_time_secs));
                                    row("Memory (working set)", fmt_bytes(p.memory));
                                    row("Private bytes", fmt_bytes(p.private_bytes));
                                    row("Priority", p.priority.full_label().to_string());
                                    row("Threads", p.threads.to_string());
                                    row("Handles", p.handles.to_string());
                                    row("Elevated", if p.is_elevated { "Yes".into() } else { "No".into() });
                                    row("Efficiency mode", if p.is_efficiency { "On".into() } else { "Off".into() });
                                });
                        } else {
                            ui.label("This process has exited.");
                        }
                        ui.add_space(10.0);
                        if ui.button("Close").clicked() {
                            close = true;
                        }
                    });
            }
            Dialog::Affinity { pid, name, mask } => {
                let cpus = snap.logical_cpus.clamp(1, 64) as u32;
                let all = if cpus >= 64 { u64::MAX } else { (1u64 << cpus) - 1 };
                Window::new("Processor affinity")
                    .collapsible(false)
                    .resizable(false)
                    .anchor(Align2::CENTER_CENTER, [0.0, 0.0])
                    .show(ctx, |ui| {
                        ui.set_width(440.0);
                        ui.label(RichText::new(format!("{name} (PID {pid})")).size(t.font_title).strong().color(t.text));
                        ui.label(RichText::new("Select the logical processors this process may run on.").size(t.font_small).color(t.text_muted));
                        ui.add_space(8.0);
                        let columns = if cpus <= 16 { 4 } else { 8 };
                        egui::Grid::new("affinity_grid").num_columns(columns).spacing([14.0, 5.0]).show(ui, |ui| {
                            for cpu in 0..cpus {
                                let bit = 1u64 << cpu;
                                let mut selected = (*mask & bit) != 0;
                                if ui.checkbox(&mut selected, format!("CPU {cpu}")).changed() {
                                    if selected {
                                        *mask |= bit;
                                    } else {
                                        *mask &= !bit;
                                    }
                                }
                                if (cpu as usize + 1) % columns == 0 {
                                    ui.end_row();
                                }
                            }
                        });
                        ui.add_space(6.0);
                        ui.horizontal(|ui| {
                            if ui.button("Select all").clicked() {
                                *mask = all;
                            }
                            if ui.button("Clear").clicked() {
                                *mask = 0;
                            }
                        });
                        ui.add_space(8.0);
                        ui.horizontal(|ui| {
                            if filled_button(ui, t, "Apply", t.accent, t.accent_text).clicked() {
                                action = Some(Action::SetAffinity { pid: *pid, mask: *mask });
                            }
                            if ui.button("Cancel").clicked() {
                                close = true;
                            }
                        });
                    });
            }
            Dialog::About => {
                Window::new("About RustyFytmg")
                    .collapsible(false)
                    .resizable(false)
                    .anchor(Align2::CENTER_CENTER, [0.0, 0.0])
                    .show(ctx, |ui| {
                        ui.set_width(500.0);
                        ui.horizontal(|ui| {
                            brand_mark(ui, t, 44.0);
                            ui.add_space(4.0);
                            ui.vertical(|ui| {
                                ui.spacing_mut().item_spacing.y = 2.0;
                                ui.label(RichText::new("RustyFytmg").size(t.font_page).strong().color(t.text));
                                ui.label(RichText::new(format!("Task Manager {APP_VERSION} · {} / {}", std::env::consts::OS, std::env::consts::ARCH)).size(t.font_small).color(t.text_muted));
                            });
                        });
                        ui.add_space(10.0);
                        ui.label(RichText::new("A fast, native task manager for Windows written in Rust. Sampling runs on a background thread with PDH performance counters and Win32 APIs, so the window stays responsive.").size(t.font_body).color(t.text));
                        ui.add_space(8.0);
                        ui.label(RichText::new("Six UI styles: Classic, Fluent, Dashboard, Compact, Sidebar, Focus. Use the style picker in the header, or launch with --ui=<style>.").size(t.font_small).color(t.text_muted));
                        ui.add_space(8.0);
                        ui.label(RichText::new("Licensed under the MIT License. Built with egui/eframe and windows-sys.").size(t.font_small).color(t.text_faint));
                        ui.add_space(10.0);
                        ui.horizontal(|ui| {
                            ui.vertical(|ui| {
                                ui.label(RichText::new("Try another style").size(t.font_small).color(t.text_muted));
                                ui.horizontal(|ui| {
                                    for v in UiVariant::ALL {
                                        if ui.selectable_label(self.settings.ui == v, v.label()).clicked() {
                                            choose_style = Some(v);
                                        }
                                    }
                                });
                            });
                        });
                        ui.add_space(10.0);
                        if filled_button(ui, t, "Close", t.accent, t.accent_text).clicked() {
                            close = true;
                        }
                    });
            }
        }

        if let Some(v) = choose_style {
            self.settings.ui = v;
        }
        if close {
            self.dialog = Dialog::None;
        }
        if let Some(a) = action {
            self.dialog = Dialog::None;
            self.act(ctx, a);
        }
    }
}

fn act_is_destructive(action: &Action) -> bool {
    matches!(
        action,
        Action::EndTask { .. }
            | Action::EndProcess { .. }
            | Action::EndProcessTree { .. }
            | Action::ServiceAction {
                action: ServiceAction::Stop | ServiceAction::Restart | ServiceAction::Pause,
                ..
            }
            | Action::SignOffSession { .. }
            | Action::DisconnectSession { .. }
    )
}

pub fn page_subtitle(page: Page) -> &'static str {
    match page {
        Page::Processes => "Live CPU, memory, disk, network and GPU use for running processes",
        Page::Performance => "Real-time graphs and statistics for hardware resources",
        Page::AppHistory => "Resource use of visible apps since RustyFytmg started",
        Page::Startup => "Programs that start with Windows. Enable or disable them here",
        Page::Users => "Signed-in users and their sessions on this computer",
        Page::Details => "Every process with PID, user, priority and extra columns",
        Page::Services => "Windows services with start, stop, restart and startup type",
        Page::Settings => "Appearance, update speed, behavior and defaults",
    }
}

impl eframe::App for RustyApp {
    fn update(&mut self, ctx: &Context, _frame: &mut eframe::Frame) {
        let snap = self.sampler.latest();
        if snap.seq != self.last_seq {
            if snap.seq != 0 && self.last_seq != 0 {
                self.history.update(&snap);
            } else if snap.seq != 0 {
                self.history.update(&snap);
            }
            self.last_seq = snap.seq;
        }
        if let Some(notice) = &snap.notice {
            if notice.seq > self.last_notice_seq {
                self.last_notice_seq = notice.seq;
            }
        }
        self.snapshot = snap;
        let snap = Arc::clone(&self.snapshot);
        let theme = Theme::for_variant(self.settings.ui);
        theme.apply(ctx);

        self.handle_shortcuts(ctx);
        self.render_shell(ctx, &theme, &snap);
        self.show_dialogs(ctx, &theme, &snap);

        if self.applied_on_top != Some(self.settings.always_on_top) {
            ctx.send_viewport_cmd(ViewportCommand::WindowLevel(
                if self.settings.always_on_top {
                    WindowLevel::AlwaysOnTop
                } else {
                    WindowLevel::Normal
                },
            ));
            self.applied_on_top = Some(self.settings.always_on_top);
        }

        if self.settings != self.saved_settings {
            if self.settings.update_speed != self.saved_settings.update_speed {
                let paused = self.settings.update_speed == UpdateSpeed::Paused;
                self.sampler
                    .set_speed(self.settings.update_speed.interval_ms(), paused);
            }
            if let Err(err) = save_settings(&self.settings) {
                eprintln!("rustyfytmg: {err}");
            }
            self.saved_settings = self.settings.clone();
        }

        let paused = self.settings.update_speed == UpdateSpeed::Paused;
        ctx.request_repaint_after(Duration::from_millis(if paused { 400 } else { 200 }));
    }
}
