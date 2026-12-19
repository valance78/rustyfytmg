//! Six visual styles. Each style changes colors, density, fonts, corners and layout chrome.

use crate::model::UiVariant;
use egui::{
    Color32, Context, CornerRadius, FontFamily, FontId, Margin, Shadow, Stroke, Style, TextStyle,
    Visuals,
};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum LayoutKind {
    Classic,
    Fluent,
    Dashboard,
    Compact,
    Sidebar,
    Focus,
}

#[derive(Clone, Copy, Debug)]
pub struct Theme {
    pub variant: UiVariant,
    pub layout: LayoutKind,
    pub dark: bool,

    pub bg: Color32,
    pub sidebar: Color32,
    pub panel: Color32,
    pub card: Color32,
    pub card_alt: Color32,
    pub elevated: Color32,
    pub hover: Color32,
    pub border: Color32,
    pub border_strong: Color32,
    pub graph_bg: Color32,
    pub grid: Color32,

    pub text: Color32,
    pub text_muted: Color32,
    pub text_faint: Color32,
    pub accent: Color32,
    pub accent_text: Color32,
    pub accent_soft: Color32,
    pub success: Color32,
    pub warning: Color32,
    pub danger: Color32,
    pub info: Color32,

    pub cpu_color: Color32,
    pub mem_color: Color32,
    pub disk_color: Color32,
    pub net_rx_color: Color32,
    pub net_tx_color: Color32,
    pub gpu_color: Color32,

    pub radius: u8,
    pub card_margin: i8,
    pub gap: f32,
    pub pad: f32,
    pub font_body: f32,
    pub font_small: f32,
    pub font_title: f32,
    pub font_page: f32,
    pub font_metric: f32,
    pub row_height: f32,
    pub header_height: f32,
    pub button_pad_x: f32,
    pub button_pad_y: f32,
    pub sidebar_width: f32,
    pub tile_height: f32,
}

fn c(hex: u32) -> Color32 {
    Color32::from_rgb((hex >> 16) as u8, (hex >> 8) as u8, hex as u8)
}

impl Theme {
    pub fn for_variant(variant: UiVariant) -> Self {
        match variant {
            UiVariant::Classic => Self::classic(),
            UiVariant::Fluent => Self::fluent(),
            UiVariant::Dashboard => Self::dashboard(),
            UiVariant::Compact => Self::compact(),
            UiVariant::Sidebar => Self::sidebar(),
            UiVariant::Focus => Self::focus(),
        }
    }

    fn classic() -> Self {
        Self {
            variant: UiVariant::Classic,
            layout: LayoutKind::Classic,
            dark: false,
            bg: c(0xF0F2F5),
            sidebar: c(0xE7EBF0),
            panel: c(0xFFFFFF),
            card: c(0xFFFFFF),
            card_alt: c(0xF7F8FA),
            elevated: c(0xFFFFFF),
            hover: c(0xE8F1FC),
            border: c(0xC9CFD8),
            border_strong: c(0xAAB3C0),
            graph_bg: c(0xF7FAFD),
            grid: c(0xDDE3EB),
            text: c(0x1B1F24),
            text_muted: c(0x5B6470),
            text_faint: c(0x87909C),
            accent: c(0x0A64C8),
            accent_text: c(0xFFFFFF),
            accent_soft: c(0xD6E7FB),
            success: c(0x107C10),
            warning: c(0x9A5B00),
            danger: c(0xC42B1C),
            info: c(0x0A64C8),
            cpu_color: c(0x16A34A),
            mem_color: c(0x7C3AED),
            disk_color: c(0x0284C7),
            net_rx_color: c(0xD97706),
            net_tx_color: c(0xDC2626),
            gpu_color: c(0xDB2777),
            radius: 2,
            card_margin: 8,
            gap: 6.0,
            pad: 8.0,
            font_body: 13.0,
            font_small: 11.0,
            font_title: 15.0,
            font_page: 19.0,
            font_metric: 17.0,
            row_height: 24.0,
            header_height: 26.0,
            button_pad_x: 8.0,
            button_pad_y: 3.0,
            sidebar_width: 0.0,
            tile_height: 66.0,
        }
    }

    fn fluent() -> Self {
        Self {
            variant: UiVariant::Fluent,
            layout: LayoutKind::Fluent,
            dark: true,
            bg: c(0x1B1B1F),
            sidebar: c(0x17171A),
            panel: c(0x27272B),
            card: c(0x2D2D31),
            card_alt: c(0x34343A),
            elevated: c(0x3A3A40),
            hover: c(0x44444C),
            border: c(0x3E3E45),
            border_strong: c(0x55555F),
            graph_bg: c(0x222226),
            grid: c(0x3B3B43),
            text: c(0xF4F4F5),
            text_muted: c(0xB8B8C0),
            text_faint: c(0x8A8A94),
            accent: c(0x60CDFF),
            accent_text: c(0x00243D),
            accent_soft: c(0x1F3A4D),
            success: c(0x6CCB5F),
            warning: c(0xFCE100),
            danger: c(0xFF99A4),
            info: c(0x60CDFF),
            cpu_color: c(0x60CDFF),
            mem_color: c(0xC38BFF),
            disk_color: c(0x4CC2FF),
            net_rx_color: c(0xF7B955),
            net_tx_color: c(0xFF8FA3),
            gpu_color: c(0xFF7BD5),
            radius: 10,
            card_margin: 12,
            gap: 8.0,
            pad: 12.0,
            font_body: 13.5,
            font_small: 11.5,
            font_title: 16.0,
            font_page: 26.0,
            font_metric: 24.0,
            row_height: 32.0,
            header_height: 34.0,
            button_pad_x: 12.0,
            button_pad_y: 6.0,
            sidebar_width: 0.0,
            tile_height: 88.0,
        }
    }

    fn dashboard() -> Self {
        Self {
            variant: UiVariant::Dashboard,
            layout: LayoutKind::Dashboard,
            dark: true,
            bg: c(0x0B1020),
            sidebar: c(0x0F172A),
            panel: c(0x111827),
            card: c(0x131C31),
            card_alt: c(0x18233B),
            elevated: c(0x1C2942),
            hover: c(0x243354),
            border: c(0x24324D),
            border_strong: c(0x35486B),
            graph_bg: c(0x0D1527),
            grid: c(0x22304A),
            text: c(0xE7EEF8),
            text_muted: c(0x93A4BE),
            text_faint: c(0x667893),
            accent: c(0x38BDF8),
            accent_text: c(0x05131F),
            accent_soft: c(0x12314A),
            success: c(0x34D399),
            warning: c(0xFBBF24),
            danger: c(0xF87171),
            info: c(0x38BDF8),
            cpu_color: c(0x34D399),
            mem_color: c(0xA78BFA),
            disk_color: c(0x38BDF8),
            net_rx_color: c(0xFBBF24),
            net_tx_color: c(0xFB7185),
            gpu_color: c(0xF472B6),
            radius: 8,
            card_margin: 14,
            gap: 10.0,
            pad: 14.0,
            font_body: 13.0,
            font_small: 11.0,
            font_title: 16.0,
            font_page: 24.0,
            font_metric: 24.0,
            row_height: 31.0,
            header_height: 34.0,
            button_pad_x: 12.0,
            button_pad_y: 6.0,
            sidebar_width: 190.0,
            tile_height: 92.0,
        }
    }

    fn compact() -> Self {
        Self {
            variant: UiVariant::Compact,
            layout: LayoutKind::Compact,
            dark: false,
            bg: c(0xF4F5F7),
            sidebar: c(0xECEFF3),
            panel: c(0xFFFFFF),
            card: c(0xFFFFFF),
            card_alt: c(0xF7F8FA),
            elevated: c(0xFFFFFF),
            hover: c(0xE7F0FF),
            border: c(0xD5DAE1),
            border_strong: c(0xB5BDC8),
            graph_bg: c(0xFBFCFD),
            grid: c(0xE2E6EC),
            text: c(0x15191E),
            text_muted: c(0x56606C),
            text_faint: c(0x87919C),
            accent: c(0x2563EB),
            accent_text: c(0xFFFFFF),
            accent_soft: c(0xDCE8FF),
            success: c(0x15803D),
            warning: c(0xB45309),
            danger: c(0xC62828),
            info: c(0x2563EB),
            cpu_color: c(0x16A34A),
            mem_color: c(0x7C3AED),
            disk_color: c(0x0284C7),
            net_rx_color: c(0xD97706),
            net_tx_color: c(0xDC2626),
            gpu_color: c(0xDB2777),
            radius: 3,
            card_margin: 6,
            gap: 4.0,
            pad: 6.0,
            font_body: 11.5,
            font_small: 10.0,
            font_title: 13.0,
            font_page: 16.0,
            font_metric: 15.0,
            row_height: 20.0,
            header_height: 22.0,
            button_pad_x: 6.0,
            button_pad_y: 2.0,
            sidebar_width: 0.0,
            tile_height: 46.0,
        }
    }

    fn sidebar() -> Self {
        Self {
            variant: UiVariant::Sidebar,
            layout: LayoutKind::Sidebar,
            dark: true,
            bg: c(0x0F1B1E),
            sidebar: c(0x0A1315),
            panel: c(0x152428),
            card: c(0x1A2D31),
            card_alt: c(0x1F353A),
            elevated: c(0x243D42),
            hover: c(0x2A4A50),
            border: c(0x294247),
            border_strong: c(0x3A5C62),
            graph_bg: c(0x112024),
            grid: c(0x294247),
            text: c(0xE6F0F1),
            text_muted: c(0x9BB3B7),
            text_faint: c(0x6F8B90),
            accent: c(0x2DD4BF),
            accent_text: c(0x042420),
            accent_soft: c(0x13403F),
            success: c(0x4ADE80),
            warning: c(0xFBBF24),
            danger: c(0xFB7185),
            info: c(0x2DD4BF),
            cpu_color: c(0x2DD4BF),
            mem_color: c(0xA78BFA),
            disk_color: c(0x60A5FA),
            net_rx_color: c(0xFBBF24),
            net_tx_color: c(0xFB7185),
            gpu_color: c(0xF472B6),
            radius: 12,
            card_margin: 14,
            gap: 10.0,
            pad: 14.0,
            font_body: 13.5,
            font_small: 11.5,
            font_title: 16.0,
            font_page: 25.0,
            font_metric: 24.0,
            row_height: 32.0,
            header_height: 34.0,
            button_pad_x: 12.0,
            button_pad_y: 6.0,
            sidebar_width: 208.0,
            tile_height: 92.0,
        }
    }

    fn focus() -> Self {
        Self {
            variant: UiVariant::Focus,
            layout: LayoutKind::Focus,
            dark: false,
            bg: c(0xF7F5EF),
            sidebar: c(0xEFECE3),
            panel: c(0xFFFFFF),
            card: c(0xFFFFFF),
            card_alt: c(0xFBFAF6),
            elevated: c(0xFFFFFF),
            hover: c(0xE8F3F1),
            border: c(0xE3DED2),
            border_strong: c(0xCBC4B5),
            graph_bg: c(0xFCFBF8),
            grid: c(0xE7E1D6),
            text: c(0x1F2933),
            text_muted: c(0x626E7A),
            text_faint: c(0x929CA5),
            accent: c(0x0F766E),
            accent_text: c(0xFFFFFF),
            accent_soft: c(0xD9EFEC),
            success: c(0x15803D),
            warning: c(0xB45309),
            danger: c(0xB91C1C),
            info: c(0x0F766E),
            cpu_color: c(0x0F766E),
            mem_color: c(0x7C5CBF),
            disk_color: c(0x2563EB),
            net_rx_color: c(0xC2761B),
            net_tx_color: c(0xC2410C),
            gpu_color: c(0xBE3A7A),
            radius: 16,
            card_margin: 18,
            gap: 12.0,
            pad: 18.0,
            font_body: 14.0,
            font_small: 12.0,
            font_title: 18.0,
            font_page: 30.0,
            font_metric: 28.0,
            row_height: 36.0,
            header_height: 38.0,
            button_pad_x: 14.0,
            button_pad_y: 7.0,
            sidebar_width: 0.0,
            tile_height: 102.0,
        }
    }

    pub fn apply(&self, ctx: &Context) {
        ctx.set_theme(if self.dark {
            egui::ThemePreference::Dark
        } else {
            egui::ThemePreference::Light
        });
        let mut visuals = if self.dark {
            Visuals::dark()
        } else {
            Visuals::light()
        };
        visuals.dark_mode = self.dark;
        visuals.override_text_color = Some(self.text);
        visuals.panel_fill = self.bg;
        visuals.window_fill = self.panel;
        visuals.window_stroke = Stroke::new(1.0, self.border);
        visuals.window_corner_radius = CornerRadius::same(self.radius.min(16));
        visuals.menu_corner_radius = CornerRadius::same(self.radius.min(12));
        visuals.window_shadow = Shadow {
            offset: [0, 6],
            blur: 20,
            spread: 0,
            color: Color32::from_black_alpha(if self.dark { 90 } else { 45 }),
        };
        visuals.popup_shadow = Shadow {
            offset: [0, 4],
            blur: 14,
            spread: 0,
            color: Color32::from_black_alpha(if self.dark { 90 } else { 45 }),
        };
        visuals.extreme_bg_color = self.elevated;
        visuals.faint_bg_color = self.card_alt;
        visuals.hyperlink_color = self.accent;
        visuals.warn_fg_color = self.warning;
        visuals.error_fg_color = self.danger;
        visuals.selection.bg_fill = self.accent_soft;
        visuals.selection.stroke = Stroke::new(1.0, self.accent);

        visuals.widgets.noninteractive.bg_fill = self.card;
        visuals.widgets.noninteractive.weak_bg_fill = self.card;
        visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0, self.border);
        visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0, self.text);
        visuals.widgets.noninteractive.corner_radius = CornerRadius::same(self.radius.min(10));

        visuals.widgets.inactive.bg_fill = self.elevated;
        visuals.widgets.inactive.weak_bg_fill = self.elevated;
        visuals.widgets.inactive.bg_stroke = Stroke::new(1.0, self.border);
        visuals.widgets.inactive.fg_stroke = Stroke::new(1.0, self.text);
        visuals.widgets.inactive.corner_radius = CornerRadius::same(self.radius.min(10));

        visuals.widgets.hovered.bg_fill = self.hover;
        visuals.widgets.hovered.weak_bg_fill = self.hover;
        visuals.widgets.hovered.bg_stroke = Stroke::new(1.0, self.border_strong);
        visuals.widgets.hovered.fg_stroke = Stroke::new(1.0, self.text);
        visuals.widgets.hovered.corner_radius = CornerRadius::same(self.radius.min(10));

        visuals.widgets.active.bg_fill = self.accent_soft;
        visuals.widgets.active.weak_bg_fill = self.accent_soft;
        visuals.widgets.active.bg_stroke = Stroke::new(1.0, self.accent);
        visuals.widgets.active.fg_stroke = Stroke::new(1.5, self.text);
        visuals.widgets.active.corner_radius = CornerRadius::same(self.radius.min(10));

        visuals.widgets.open.bg_fill = self.elevated;
        visuals.widgets.open.weak_bg_fill = self.elevated;
        visuals.widgets.open.bg_stroke = Stroke::new(1.0, self.border_strong);
        visuals.widgets.open.fg_stroke = Stroke::new(1.0, self.text);
        visuals.widgets.open.corner_radius = CornerRadius::same(self.radius.min(10));

        let mut style: Style = (*ctx.style()).clone();
        style.visuals = visuals;
        style.spacing.item_spacing = egui::vec2(self.gap, self.gap * 0.7);
        style.spacing.button_padding = egui::vec2(self.button_pad_x, self.button_pad_y);
        style.spacing.interact_size = egui::vec2(36.0, (self.row_height - 2.0).max(22.0));
        style.spacing.scroll.bar_width = if self.variant == UiVariant::Compact { 8.0 } else { 10.0 };
        style.spacing.scroll.floating = false;
        style.text_styles.insert(
            TextStyle::Body,
            FontId::new(self.font_body, FontFamily::Proportional),
        );
        style.text_styles.insert(
            TextStyle::Button,
            FontId::new(self.font_body, FontFamily::Proportional),
        );
        style.text_styles.insert(
            TextStyle::Small,
            FontId::new(self.font_small, FontFamily::Proportional),
        );
        style.text_styles.insert(
            TextStyle::Heading,
            FontId::new(self.font_page, FontFamily::Proportional),
        );
        style.text_styles.insert(
            TextStyle::Monospace,
            FontId::new(self.font_small, FontFamily::Monospace),
        );
        ctx.set_style(style);
    }

    pub fn accent_button(&self) -> egui::Button<'static> {
        egui::Button::new(
            egui::RichText::new("")
                .color(self.accent_text)
                .size(self.font_body),
        )
        .fill(self.accent)
        .stroke(Stroke::NONE)
    }

    pub fn card_frame(&self) -> egui::Frame {
        egui::Frame::new()
            .fill(self.card)
            .stroke(Stroke::new(1.0, self.border))
            .corner_radius(CornerRadius::same(self.radius.min(18)))
            .inner_margin(Margin::same(self.card_margin))
    }

    pub fn flat_frame(&self) -> egui::Frame {
        egui::Frame::new()
            .fill(self.card)
            .stroke(Stroke::new(1.0, self.border))
            .corner_radius(CornerRadius::same(self.radius.min(18)))
            .inner_margin(Margin::same(0))
    }
}
