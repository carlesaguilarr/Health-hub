//! Mobile-first Japanese Wabi-Sabi UI for Health Hub (Fitbit Air + Xiaomi S400 Scale).
//! Sumi (warm obsidian dark) & Washi (handmade paper light) grayscale hierarchy,
//! deliberate Shu-iro vermilion focal points, hairline-divided surfaces, word-only bottom nav,
//! and bespoke custom-painted charts tuned for tall high-DPI screens (e.g. Galaxy S25 Ultra).

use std::time::{Duration as StdDuration, Instant, SystemTime};

use chrono::{DateTime, Datelike, Duration, Local, NaiveDate};
use eframe::egui::{
    self, Align, Color32, FontId, Frame, Layout, Margin, RichText, Rounding, Sense, Stroke, Ui,
    Vec2,
};

use crate::bodycomp::{self, Rating};
use crate::mibeacon::{self, S400Assembler};
use crate::model::{
    BodyComposition, DayMetrics, MeasurementSource, ScaleMeasurement, Sex, SleepBreakdown,
    SleepSession, UserProfile,
};
use crate::platform::{self, ClipboardTarget, PlatformBridge, PlatformEvent, UpdateCheckOutcome};
use crate::reports::{self, Period, Report, Severity};
use crate::store::Store;

// ---------------------------------------------------------------------------
// Palette, Button Styles & Wabi-Sabi Design System (Sumi / Washi / Shu-iro)
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StatusLevel {
    Info,
    Success,
    Warn,
    Error,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum BtnStyle {
    PrimaryRed,
    InkSolid,
    Subtle,
    Danger,
}

#[derive(Clone, Copy)]
struct Palette {
    bg: Color32,
    surface: Color32,
    surface_alt: Color32,
    border: Color32,
    border_subtle: Color32,
    text: Color32,
    ink_mid: Color32,
    muted: Color32,
    track: Color32,
    red: Color32,
    warn: Color32,
    sleep_deep: Color32,
    sleep_rem: Color32,
    sleep_light: Color32,
    sleep_awake: Color32,
}

impl Palette {
    /// Sumi Dark Theme: Volcanic charcoal & ink blacks, rice-paper white, and Shu-iro vermilion.
    fn dark() -> Self {
        let ink = Color32::from_rgb(242, 239, 233);
        let mid = Color32::from_rgb(181, 175, 166);
        let stone = Color32::from_rgb(132, 126, 118);
        let red = Color32::from_rgb(220, 62, 53);
        Self {
            bg: Color32::from_rgb(14, 13, 12),            // #0E0D0C Sumi OLED
            surface: Color32::from_rgb(23, 22, 20),       // #171614 Charcoal paper
            surface_alt: Color32::from_rgb(33, 31, 28),   // #211F1C Elevated slate
            border: Color32::from_rgb(45, 42, 38),        // #2D2A26 Ink hairline
            border_subtle: Color32::from_rgb(36, 33, 30), // #24211E Hairline divider
            text: ink,                                    // #F2EFE9 Rice paper
            ink_mid: mid,                                 // #B5AFA6 Warm ash
            muted: stone,                                 // #847E76 Stone grey
            track: Color32::from_rgb(64, 60, 55),         // #403C37 Pale charcoal
            red,                                          // #DC3E35 Shu-iro vermilion
            warn: Color32::from_rgb(209, 102, 88),        // #D16658 Muted clay vermilion
            sleep_deep: ink,
            sleep_rem: red,
            sleep_light: stone,
            sleep_awake: Color32::from_rgb(56, 52, 48),
        }
    }

    /// Washi Light Theme: Warm handmade paper, sumi ink hierarchy, and Hanko vermilion accents.
    fn light() -> Self {
        let ink = Color32::from_rgb(26, 25, 23);
        let mid = Color32::from_rgb(76, 72, 66);
        let stone = Color32::from_rgb(116, 110, 102);
        let red = Color32::from_rgb(198, 48, 40);
        Self {
            bg: Color32::from_rgb(242, 239, 233),            // #F2EFE9 Washi paper
            surface: Color32::from_rgb(250, 248, 243),       // #FAF8F3 Warm ivory card
            surface_alt: Color32::from_rgb(234, 229, 220),   // #EAE5DC Pressed paper
            border: Color32::from_rgb(216, 210, 199),        // #D8D2C7 Paper hairline
            border_subtle: Color32::from_rgb(227, 221, 211), // #E3DDD3 Soft fold
            text: ink,                                       // #1A1917 Sumi ink
            ink_mid: mid,                                    // #4C4842 Diluted ink
            muted: stone,                                    // #746E66 Warm stone
            track: Color32::from_rgb(214, 208, 197),         // #D6D0C5 Pale track
            red,                                             // #C63028 Hanko vermilion
            warn: Color32::from_rgb(176, 72, 62),            // #B0483E Clay red
            sleep_deep: ink,
            sleep_rem: red,
            sleep_light: Color32::from_rgb(150, 143, 133),
            sleep_awake: Color32::from_rgb(221, 215, 204),
        }
    }

    fn rating_color(self, r: Rating) -> Color32 {
        match r {
            Rating::Healthy => self.text,
            Rating::Low | Rating::High => self.warn,
            Rating::VeryHigh => self.red,
        }
    }

    fn card_frame(self) -> Frame {
        Frame::default()
            .fill(self.surface)
            .stroke(Stroke::new(1.0_f32, self.border))
            .rounding(Rounding::same(14.0))
            .inner_margin(Margin::same(15.0))
    }

    fn card(self, ui: &mut Ui, add_contents: impl FnOnce(&mut Ui)) {
        let inner_w = (ui.available_width() - 32.0).max(160.0);
        self.card_frame().show(ui, |ui| {
            ui.set_width(inner_w);
            ui.set_max_width(inner_w);
            add_contents(ui);
        });
    }

    fn accent_card(self, ui: &mut Ui, accent: Color32, add_contents: impl FnOnce(&mut Ui)) {
        let inner_w = (ui.available_width() - 32.4).max(160.0);
        Frame::default()
            .fill(self.surface)
            .stroke(Stroke::new(1.1_f32, accent.gamma_multiply(0.55)))
            .rounding(Rounding::same(14.0))
            .inner_margin(Margin::same(15.0))
            .show(ui, |ui| {
                ui.set_width(inner_w);
                ui.set_max_width(inner_w);
                add_contents(ui);
            });
    }

    fn section_header(self, ui: &mut Ui, title: &str, subtitle: Option<&str>) {
        ui.add_space(6.0);
        ui.horizontal_wrapped(|ui| {
            ui.label(
                RichText::new(title)
                    .font(FontId::proportional(17.5))
                    .strong()
                    .color(self.text),
            );
            if let Some(sub) = subtitle {
                if !sub.is_empty() {
                    ui.label(RichText::new(sub).size(12.0).color(self.muted));
                }
            }
        });
    }

    fn eyebrow(self, ui: &mut Ui, text: &str) {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            let (dot_r, _) = ui.allocate_exact_size(Vec2::new(6.0, 12.0), Sense::hover());
            ui.painter().circle_filled(dot_r.center(), 2.4, self.red);
            ui.label(RichText::new(text).size(11.0).strong().color(self.muted));
        });
    }

    /// Hanko seal-style badge.
    fn hanko_badge(self, ui: &mut Ui, text: &str, color: Color32) {
        let is_neutral = color == self.muted || color == self.ink_mid;
        let fill = if is_neutral {
            self.surface_alt
        } else {
            color.gamma_multiply(0.14)
        };
        let border_col = if is_neutral {
            self.border
        } else {
            color.gamma_multiply(0.45)
        };
        let fg = if color == self.muted {
            self.ink_mid
        } else {
            color
        };
        Frame::default()
            .fill(fill)
            .stroke(Stroke::new(1.0_f32, border_col))
            .rounding(Rounding::same(5.0))
            .inner_margin(Margin::symmetric(7.0, 2.5))
            .show(ui, |ui| {
                ui.label(RichText::new(text).size(11.0).strong().color(fg));
            });
    }

    /// Clean typographic button without clunky iconography.
    fn wabi_button(self, ui: &mut Ui, label: &str, style: BtnStyle) -> egui::Response {
        let (fg, base_bg, hover_bg, border_col) = match style {
            BtnStyle::PrimaryRed => (
                Color32::from_rgb(250, 248, 244),
                self.red,
                self.red.gamma_multiply(0.86),
                self.red,
            ),
            BtnStyle::InkSolid => (
                self.bg,
                self.text,
                self.text.gamma_multiply(0.86),
                self.text,
            ),
            BtnStyle::Subtle => (
                self.text,
                self.surface_alt,
                self.text.gamma_multiply(0.10),
                self.border,
            ),
            BtnStyle::Danger => (
                self.red,
                self.red.gamma_multiply(0.10),
                self.red.gamma_multiply(0.22),
                self.red.gamma_multiply(0.55),
            ),
        };
        let galley =
            ui.painter()
                .layout_no_wrap(label.to_string(), FontId::proportional(13.0), fg);
        let size = Vec2::new(galley.size().x + 24.0, 34.0);
        let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
        let bg = if resp.is_pointer_button_down_on() || resp.hovered() {
            hover_bg
        } else {
            base_bg
        };
        ui.painter().rect_filled(rect, Rounding::same(8.0), bg);
        ui.painter()
            .rect_stroke(rect, Rounding::same(8.0), Stroke::new(1.0_f32, border_col));
        let text_pos = egui::pos2(
            rect.center().x - galley.size().x * 0.5,
            rect.center().y - galley.size().y * 0.5,
        );
        ui.painter().galley(text_pos, galley, fg);
        resp
    }

    fn paint_arrow_right(painter: &egui::Painter, center: egui::Pos2, color: Color32) {
        let stroke = Stroke::new(1.6_f32, color);
        painter.line_segment(
            [
                egui::pos2(center.x - 5.0, center.y),
                egui::pos2(center.x + 4.5, center.y),
            ],
            stroke,
        );
        painter.line_segment(
            [
                egui::pos2(center.x + 1.5, center.y - 3.2),
                egui::pos2(center.x + 5.0, center.y),
            ],
            stroke,
        );
        painter.line_segment(
            [
                egui::pos2(center.x + 1.5, center.y + 3.2),
                egui::pos2(center.x + 5.0, center.y),
            ],
            stroke,
        );
    }

    fn paint_x_mark(painter: &egui::Painter, center: egui::Pos2, radius: f32, color: Color32) {
        let stroke = Stroke::new(1.5_f32, color);
        painter.line_segment(
            [
                egui::pos2(center.x - radius, center.y - radius),
                egui::pos2(center.x + radius, center.y + radius),
            ],
            stroke,
        );
        painter.line_segment(
            [
                egui::pos2(center.x - radius, center.y + radius),
                egui::pos2(center.x + radius, center.y - radius),
            ],
            stroke,
        );
    }

    fn delete_x_button(self, ui: &mut Ui) -> egui::Response {
        let (rect, resp) = ui.allocate_exact_size(Vec2::new(28.0, 28.0), Sense::click());
        let bg = if resp.is_pointer_button_down_on() || resp.hovered() {
            self.red.gamma_multiply(0.18)
        } else {
            self.surface_alt
        };
        let fg = if resp.hovered() { self.red } else { self.muted };
        ui.painter().rect_filled(rect, Rounding::same(7.0), bg);
        ui.painter()
            .rect_stroke(rect, Rounding::same(7.0), Stroke::new(1.0_f32, self.border));
        Self::paint_x_mark(ui.painter(), rect.center(), 4.2, fg);
        resp
    }

    fn wabi_link_button(self, ui: &mut Ui, label: &str) -> egui::Response {
        let galley =
            ui.painter()
                .layout_no_wrap(label.to_string(), FontId::proportional(12.5), self.text);
        let size = Vec2::new(galley.size().x + 34.0, 31.0);
        let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
        let bg = if resp.is_pointer_button_down_on() || resp.hovered() {
            self.text.gamma_multiply(0.08)
        } else {
            self.surface_alt
        };
        ui.painter().rect_filled(rect, Rounding::same(8.0), bg);
        ui.painter()
            .rect_stroke(rect, Rounding::same(8.0), Stroke::new(1.0_f32, self.border));
        let text_pos = egui::pos2(
            rect.min.x + 11.0,
            rect.center().y - galley.size().y * 0.5,
        );
        let arrow_center = egui::pos2(rect.max.x - 13.0, rect.center().y);
        ui.painter().galley(text_pos, galley, self.text);
        Self::paint_arrow_right(ui.painter(), arrow_center, self.red);
        resp
    }

    /// Strict 2-column top-aligned row without vertical stagger.
    fn two_col_row(ui: &mut Ui, left: impl FnOnce(&mut Ui), right: impl FnOnce(&mut Ui)) {
        let gap = 10.0;
        let full_w = ui.available_width();
        let col_w = ((full_w - gap) * 0.5).floor().max(80.0);
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            ui.allocate_ui_with_layout(
                Vec2::new(col_w, 0.0),
                Layout::top_down(Align::Min),
                |ui| {
                    ui.set_width(col_w);
                    ui.set_max_width(col_w);
                    left(ui);
                },
            );
            ui.allocate_ui_with_layout(
                Vec2::new(col_w, 0.0),
                Layout::top_down(Align::Min),
                |ui| {
                    ui.set_width(col_w);
                    ui.set_max_width(col_w);
                    right(ui);
                },
            );
        });
    }

    /// Calm de-boxed 2-column split with a crisp 1px vertical hairline divider down the center.
    fn hairline_v_split(self, ui: &mut Ui, left: impl FnOnce(&mut Ui), right: impl FnOnce(&mut Ui)) {
        let gap = 18.0;
        let full_w = ui.available_width();
        let col_w = ((full_w - gap) * 0.5).floor().max(76.0);
        let resp = ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            ui.allocate_ui_with_layout(
                Vec2::new(col_w, 0.0),
                Layout::top_down(Align::Min),
                |ui| {
                    ui.set_width(col_w);
                    ui.set_max_width(col_w);
                    left(ui);
                },
            );
            ui.allocate_ui_with_layout(
                Vec2::new(col_w, 0.0),
                Layout::top_down(Align::Min),
                |ui| {
                    ui.set_width(col_w);
                    ui.set_max_width(col_w);
                    right(ui);
                },
            );
        });
        let div_x = resp.response.rect.min.x + col_w + gap * 0.5;
        let top_y = resp.response.rect.min.y + 2.0;
        let bot_y = resp.response.rect.max.y - 2.0;
        if bot_y > top_y + 4.0 {
            ui.painter().line_segment(
                [egui::pos2(div_x, top_y), egui::pos2(div_x, bot_y)],
                Stroke::new(1.0_f32, self.border_subtle),
            );
        }
    }

    /// Minimalist 3-column hairline-divided row for secondary metrics (Water | BMR | Metabolic Age).
    fn hairline_three_col(self, ui: &mut Ui, items: [(&str, &str, &str, Color32); 3]) {
        let full_w = ui.available_width().max(160.0);
        let gap = 10.0;
        let col_w = ((full_w - gap * 2.0) / 3.0).floor().max(48.0);
        let resp = ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            for (lbl, val, sub, val_col) in items {
                ui.allocate_ui_with_layout(
                    Vec2::new(col_w, 0.0),
                    Layout::top_down(Align::Center),
                    |ui| {
                        ui.set_width(col_w);
                        ui.set_max_width(col_w);
                        ui.label(RichText::new(lbl).size(11.0).color(self.muted));
                        ui.label(
                            RichText::new(val)
                                .font(FontId::proportional(15.5))
                                .strong()
                                .color(val_col),
                        );
                        if !sub.is_empty() {
                            ui.label(RichText::new(sub).size(10.5).color(self.muted));
                        }
                    },
                );
            }
        });
        let r = resp.response.rect;
        for idx in 1..=2 {
            let dx = r.min.x + (idx as f32) * col_w + (idx as f32 - 0.5) * gap;
            ui.painter().line_segment(
                [egui::pos2(dx, r.min.y + 3.0), egui::pos2(dx, r.max.y - 3.0)],
                Stroke::new(1.0_f32, self.border_subtle),
            );
        }
    }

    /// Clean inline metric block inside `hairline_v_split` (zero inner box borders).
    fn inline_stat(self, ui: &mut Ui, label: &str, value: &str, sub: Option<(&str, Color32)>) {
        ui.label(RichText::new(label).size(11.5).color(self.muted));
        ui.add_space(1.0);
        ui.label(
            RichText::new(value)
                .font(FontId::proportional(19.0))
                .strong()
                .color(self.text),
        );
        if let Some((s, col)) = sub {
            ui.add(egui::Label::new(RichText::new(s).size(11.0).color(col)).wrap());
        }
    }

    /// Monochrome high-contrast segmented selector: strong ink pill on active state.
    fn segmented_control<T: Copy + PartialEq>(
        self,
        ui: &mut Ui,
        options: &[(T, &str)],
        current: &mut T,
    ) -> bool {
        let mut changed = false;
        Frame::default()
            .fill(self.surface_alt)
            .stroke(Stroke::new(1.0_f32, self.border))
            .rounding(Rounding::same(9.0))
            .inner_margin(Margin::same(3.0))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 3.0;
                    for (val, label) in options {
                        let selected = *current == *val;
                        let fg = if selected { self.bg } else { self.muted };
                        let galley = ui.painter().layout_no_wrap(
                            (*label).to_string(),
                            FontId::proportional(12.5),
                            fg,
                        );
                        let size = Vec2::new(galley.size().x + 20.0, 27.0);
                        let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
                        if selected {
                            ui.painter()
                                .rect_filled(rect, Rounding::same(6.5), self.text);
                        } else if resp.hovered() {
                            ui.painter().rect_filled(
                                rect,
                                Rounding::same(6.5),
                                self.text.gamma_multiply(0.10),
                            );
                        }
                        let text_pos = egui::pos2(
                            rect.center().x - galley.size().x * 0.5,
                            rect.center().y - galley.size().y * 0.5,
                        );
                        ui.painter().galley(text_pos, galley, fg);
                        if resp.clicked() && !selected {
                            *current = *val;
                            changed = true;
                        }
                    }
                });
            });
        changed
    }

    fn legend_dots(self, ui: &mut Ui, items: &[(&str, Color32)]) {
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = Vec2::new(12.0, 4.0);
            for (label, col) in items {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 5.0;
                    let (dot_rect, _) =
                        ui.allocate_exact_size(Vec2::new(9.0, 14.0), Sense::hover());
                    ui.painter().rect_filled(
                        egui::Rect::from_center_size(dot_rect.center(), Vec2::splat(7.0)),
                        Rounding::same(2.0),
                        *col,
                    );
                    ui.label(RichText::new(*label).size(11.5).color(self.ink_mid));
                });
            }
        });
    }

    fn sleep_stage_bar(self, ui: &mut Ui, b: &SleepBreakdown) {
        let total = (b.deep_min + b.rem_min + b.light_min + b.awake_min).max(1.0);
        let desired = Vec2::new(ui.available_width().max(80.0), 10.0);
        let (rect, _) = ui.allocate_exact_size(desired, Sense::hover());
        let painter = ui.painter();
        painter.rect_filled(rect, Rounding::same(3.5), self.track);

        let segments = [
            (b.deep_min, self.sleep_deep, false),
            (b.rem_min, self.sleep_rem, false),
            (b.light_min, self.sleep_light, false),
            (b.awake_min, self.sleep_awake, true),
        ];
        let gap = 2.0_f32;
        let mut x = rect.min.x;
        for (mins, col, stroke_border) in segments {
            let raw_w = (mins / total) as f32 * rect.width();
            let draw_w = (raw_w - gap).max(0.0);
            if draw_w > 1.5 && x < rect.max.x {
                let x_end = (x + draw_w).min(rect.max.x);
                let seg_rect = egui::Rect::from_min_max(
                    egui::pos2(x, rect.min.y),
                    egui::pos2(x_end, rect.max.y),
                );
                painter.rect_filled(seg_rect, Rounding::same(2.5), col);
                if stroke_border {
                    painter.rect_stroke(
                        seg_rect,
                        Rounding::same(2.5),
                        Stroke::new(0.8_f32, self.border),
                    );
                }
                x += raw_w;
            }
        }

        ui.add_space(6.0);
        let deep_lbl = format!("Deep {:.0}m", b.deep_min);
        let rem_lbl = format!("REM {:.0}m", b.rem_min);
        let light_lbl = format!("Light {:.0}m", b.light_min);
        let awake_lbl = format!("Awake {:.0}m", b.awake_min);
        self.legend_dots(
            ui,
            &[
                (&deep_lbl, self.sleep_deep),
                (&rem_lbl, self.sleep_rem),
                (&light_lbl, self.sleep_light),
                (&awake_lbl, self.sleep_awake),
            ],
        );
    }

    fn draw_polyline(painter: &egui::Painter, pts: &[egui::Pos2], stroke: Stroke) {
        for pair in pts.windows(2) {
            painter.line_segment([pair[0], pair[1]], stroke);
        }
    }

    fn draw_dashed_hline(
        painter: &egui::Painter,
        x0: f32,
        x1: f32,
        y: f32,
        stroke: Stroke,
        dash: f32,
        gap: f32,
    ) {
        let mut x = x0;
        while x < x1 {
            let seg_end = (x + dash).min(x1);
            painter.line_segment([egui::pos2(x, y), egui::pos2(seg_end, y)], stroke);
            x += dash + gap;
        }
    }

    /// Wabi-Sabi brand emblem: minimal rounded seal with an open Ensō brush arc + Shu-iro dot.
    fn paint_enso_brand_mark(painter: &egui::Painter, rect: egui::Rect, pal: Palette) {
        painter.rect_filled(rect, Rounding::same(6.0), pal.surface_alt);
        painter.rect_stroke(rect, Rounding::same(6.0), Stroke::new(1.0_f32, pal.border));
        let center = rect.center();
        let r = rect.width().min(rect.height()) * 0.31;
        let start = 78.0_f32.to_radians();
        let span = 294.0_f32.to_radians();
        let pts: Vec<egui::Pos2> = (0..=24)
            .map(|i| {
                let a = start + span * (i as f32 / 24.0);
                egui::pos2(center.x + a.cos() * r, center.y + a.sin() * r)
            })
            .collect();
        Self::draw_polyline(painter, &pts, Stroke::new(2.2_f32, pal.text));
        let dot_ang = 45.0_f32.to_radians();
        painter.circle_filled(
            egui::pos2(center.x + dot_ang.cos() * r, center.y + dot_ang.sin() * r),
            2.2_f32,
            pal.red,
        );
    }

    /// Open 290-degree Ensō progress ring with outer dotted ring and Shu-iro active seal dot.
    fn enso_progress_ring(
        self,
        ui: &mut Ui,
        ratio: f32,
        diameter: f32,
        center_val: &str,
        center_sub: &str,
    ) {
        let (rect, _) = ui.allocate_exact_size(Vec2::splat(diameter), Sense::hover());
        let painter = ui.painter();
        let center = rect.center();

        let r_outer = diameter * 0.5 - 2.5;
        for k in 0..32 {
            let a = (k as f32 / 32.0) * std::f32::consts::TAU;
            painter.circle_filled(
                egui::pos2(center.x + a.cos() * r_outer, center.y + a.sin() * r_outer),
                0.85_f32,
                self.border,
            );
        }

        let r_arc = diameter * 0.5 - 9.0;
        let stroke_w = 6.2_f32;
        let start_deg = 125.0_f32;
        let total_deg = 290.0_f32;

        let track_pts: Vec<egui::Pos2> = (0..=44)
            .map(|i| {
                let a = (start_deg + total_deg * (i as f32 / 44.0)).to_radians();
                egui::pos2(center.x + a.cos() * r_arc, center.y + a.sin() * r_arc)
            })
            .collect();
        if let (Some(&first), Some(&last)) = (track_pts.first(), track_pts.last()) {
            painter.circle_filled(first, stroke_w * 0.5, self.track);
            painter.circle_filled(last, stroke_w * 0.5, self.track);
        }
        Self::draw_polyline(painter, &track_pts, Stroke::new(stroke_w, self.track));

        let clamped = ratio.clamp(0.0, 1.0);
        if clamped > 0.005 {
            let span = total_deg * clamped.max(0.025);
            let steps = ((span / total_deg) * 44.0).ceil().max(4.0) as usize;
            let fill_pts: Vec<egui::Pos2> = (0..=steps)
                .map(|i| {
                    let a = (start_deg + span * (i as f32 / steps as f32)).to_radians();
                    egui::pos2(center.x + a.cos() * r_arc, center.y + a.sin() * r_arc)
                })
                .collect();
            if let Some(&first) = fill_pts.first() {
                painter.circle_filled(first, stroke_w * 0.5, self.text);
            }
            Self::draw_polyline(painter, &fill_pts, Stroke::new(stroke_w, self.text));
            if let Some(&tip) = fill_pts.last() {
                painter.circle_filled(tip, 5.2_f32, self.surface);
                painter.circle_filled(tip, 3.8_f32, self.red);
            }
        }

        let val_galley = painter.layout_no_wrap(
            center_val.to_string(),
            FontId::proportional(18.0),
            self.text,
        );
        let sub_galley = painter.layout_no_wrap(
            center_sub.to_string(),
            FontId::proportional(11.0),
            self.muted,
        );
        let total_h = val_galley.size().y + sub_galley.size().y + 1.0;
        let val_pos = egui::pos2(
            center.x - val_galley.size().x * 0.5,
            center.y - total_h * 0.5,
        );
        let sub_pos = egui::pos2(
            center.x - sub_galley.size().x * 0.5,
            val_pos.y + val_galley.size().y + 1.0,
        );
        painter.galley(val_pos, val_galley, self.text);
        painter.galley(sub_pos, sub_galley, self.muted);
    }

    /// Minimalist sumi-ink sparkline with baseline hairline and vermilion active point.
    fn sparkline(self, ui: &mut Ui, values: &[f64], height: f32, highlight_red: bool) {
        let w = ui.available_width().max(40.0);
        let (rect, _) = ui.allocate_exact_size(Vec2::new(w, height), Sense::hover());
        let painter = ui.painter();
        let inner = rect.shrink2(Vec2::new(4.0, 5.0));

        painter.line_segment(
            [
                egui::pos2(rect.min.x, rect.max.y - 1.5),
                egui::pos2(rect.max.x, rect.max.y - 1.5),
            ],
            Stroke::new(1.0_f32, self.border_subtle),
        );

        if values.is_empty() {
            return;
        }
        if values.len() == 1 {
            let pt = inner.center();
            let col = if highlight_red { self.red } else { self.text };
            painter.circle_filled(pt, 3.2_f32, col);
            return;
        }

        let mut vmin = f64::INFINITY;
        let mut vmax = f64::NEG_INFINITY;
        for &v in values {
            vmin = vmin.min(v);
            vmax = vmax.max(v);
        }
        let span = (vmax - vmin).max(1e-3);
        let pts: Vec<egui::Pos2> = values
            .iter()
            .enumerate()
            .map(|(i, &v)| {
                let tx = i as f32 / (values.len() - 1) as f32;
                let ty = if (vmax - vmin).abs() < 1e-6 {
                    0.5
                } else {
                    ((v - vmin) / span) as f32
                };
                egui::pos2(
                    inner.min.x + tx * inner.width(),
                    inner.max.y - ty * inner.height(),
                )
            })
            .collect();

        Self::draw_polyline(painter, &pts, Stroke::new(1.8_f32, self.ink_mid));
        if let Some(&last) = pts.last() {
            let col = if highlight_red { self.red } else { self.text };
            painter.circle_filled(last, 4.5_f32, self.surface);
            painter.circle_filled(last, 3.0_f32, col);
        }
    }

    fn piecewise_4zone_norm(
        val: f32,
        b1: f32,
        b2: f32,
        b3: f32,
        lo_floor: f32,
        hi_ceil: f32,
    ) -> f32 {
        if val < b1 {
            let denom = (b1 - lo_floor).max(0.1);
            ((val - lo_floor) / denom).clamp(0.05, 0.98) * 0.25
        } else if val < b2 {
            let denom = (b2 - b1).max(0.1);
            0.25 + ((val - b1) / denom).clamp(0.02, 0.98) * 0.25
        } else if val < b3 {
            let denom = (b3 - b2).max(0.1);
            0.50 + ((val - b2) / denom).clamp(0.02, 0.98) * 0.25
        } else {
            let denom = (hi_ceil - b3).max(0.1);
            0.75 + ((val - b3) / denom).clamp(0.02, 0.95) * 0.25
        }
    }

    /// Japanese precision ruler scale: 4 grayscale segments + hairline ticks + Shu-iro needle.
    fn wabi_range_ruler(
        self,
        ui: &mut Ui,
        norm_pos: Option<f32>,
        labels: [&str; 4],
        optimal_idx: usize,
    ) {
        let w = ui.available_width().max(120.0);
        let (rect, _) = ui.allocate_exact_size(Vec2::new(w, 34.0), Sense::hover());
        let painter = ui.painter();

        let gap = 4.0_f32;
        let seg_w = ((rect.width() - gap * 3.0) / 4.0).max(8.0);
        let bar_top = rect.min.y + 6.0;
        let bar_h = 4.5_f32;
        let bar_cy = bar_top + bar_h * 0.5;

        for i in 0..4 {
            let x0 = rect.min.x + i as f32 * (seg_w + gap);
            let x1 = (x0 + seg_w).min(rect.max.x);
            let seg_rect = egui::Rect::from_min_max(
                egui::pos2(x0, bar_top),
                egui::pos2(x1, bar_top + bar_h),
            );
            let col = if i == optimal_idx {
                self.text
            } else {
                self.track
            };
            painter.rect_filled(seg_rect, Rounding::same(2.0), col);
        }

        for i in 0..=4 {
            let tx = (rect.min.x + (i as f32 / 4.0) * rect.width())
                .clamp(rect.min.x + 0.5, rect.max.x - 0.5);
            painter.line_segment(
                [egui::pos2(tx, bar_cy - 5.0), egui::pos2(tx, bar_cy + 5.0)],
                Stroke::new(1.0_f32, self.border),
            );
        }

        if let Some(t) = norm_pos {
            let cx = rect.min.x + t.clamp(0.03, 0.97) * rect.width();
            painter.circle_filled(egui::pos2(cx, bar_cy), 5.4_f32, self.surface);
            painter.circle_filled(egui::pos2(cx, bar_cy), 3.6_f32, self.red);
        }

        let lbl_y = rect.min.y + 17.0;
        for (i, lbl) in labels.iter().enumerate() {
            let col = if i == optimal_idx {
                self.text
            } else {
                self.muted
            };
            let galley =
                painter.layout_no_wrap((*lbl).to_string(), FontId::proportional(10.5), col);
            let seg_center = rect.min.x + i as f32 * (seg_w + gap) + seg_w * 0.5;
            let raw_x = match i {
                0 => rect.min.x,
                3 => rect.max.x - galley.size().x,
                _ => seg_center - galley.size().x * 0.5,
            };
            let x = raw_x.clamp(rect.min.x, (rect.max.x - galley.size().x).max(rect.min.x));
            painter.galley(egui::pos2(x, lbl_y), galley, col);
        }
    }

    /// Proportional body composition donut in sumi ink (muscle), vermilion (fat), and stone (bone).
    fn body_composition_donut(
        self,
        ui: &mut Ui,
        muscle_kg: f32,
        fat_kg: f32,
        bone_kg: f32,
        weight_kg: f32,
        diameter: f32,
    ) {
        let (rect, _) = ui.allocate_exact_size(Vec2::splat(diameter), Sense::hover());
        let painter = ui.painter();
        let center = rect.center();
        let r = diameter * 0.5 - 9.0;
        let stroke_w = 8.5_f32;

        painter.circle_stroke(center, r, Stroke::new(stroke_w, self.track));

        let total = (muscle_kg + fat_kg + bone_kg).max(0.1);
        let segs = [
            (muscle_kg / total, self.text),
            (fat_kg / total, self.red),
            (bone_kg / total, self.muted),
        ];

        let mut ang = -std::f32::consts::FRAC_PI_2;
        let gap_rad = 0.08_f32;
        for (frac, col) in segs {
            let full_span = frac * std::f32::consts::TAU;
            let draw_span = (full_span - gap_rad).max(0.0);
            if draw_span > 0.06 {
                let steps = ((draw_span / std::f32::consts::TAU) * 48.0)
                    .ceil()
                    .max(4.0) as usize;
                let pts: Vec<egui::Pos2> = (0..=steps)
                    .map(|i| {
                        let a = ang + draw_span * (i as f32 / steps as f32);
                        egui::pos2(center.x + a.cos() * r, center.y + a.sin() * r)
                    })
                    .collect();
                Self::draw_polyline(painter, &pts, Stroke::new(stroke_w, col));
            }
            ang += full_span;
        }

        let val_galley = painter.layout_no_wrap(
            format!("{weight_kg:.1}"),
            FontId::proportional(17.5),
            self.text,
        );
        let sub_galley =
            painter.layout_no_wrap("kg".to_string(), FontId::proportional(11.0), self.muted);
        let total_h = val_galley.size().y + sub_galley.size().y;
        let val_pos = egui::pos2(
            center.x - val_galley.size().x * 0.5,
            center.y - total_h * 0.5,
        );
        let sub_pos = egui::pos2(
            center.x - sub_galley.size().x * 0.5,
            val_pos.y + val_galley.size().y,
        );
        painter.galley(val_pos, val_galley, self.text);
        painter.galley(sub_pos, sub_galley, self.muted);
    }

    fn update_rect_touch_index(
        ui: &Ui,
        rect: egui::Rect,
        resp: &egui::Response,
        x_min: f32,
        x_max: f32,
        len: usize,
        selected: &mut Option<usize>,
    ) -> usize {
        if len == 0 {
            return 0;
        }
        let span = (x_max - x_min).max(1.0);
        let active = resp.clicked()
            || resp.dragged()
            || (ui.ctx().input(|i| i.pointer.any_down())
                && ui
                    .ctx()
                    .pointer_latest_pos()
                    .is_some_and(|p| rect.contains(p)));
        if active {
            if let Some(pos) = resp.interact_pointer_pos().or_else(|| ui.ctx().pointer_latest_pos()) {
                let t = ((pos.x - x_min) / span).clamp(0.0, 0.9999);
                let idx = (t * len as f32).floor() as usize;
                let idx = idx.min(len - 1);
                if *selected != Some(idx) {
                    *selected = Some(idx);
                    ui.ctx().request_repaint();
                }
            }
        }
        selected.map(|i| i.min(len - 1)).unwrap_or(len - 1)
    }

    /// Bespoke Wabi-Sabi Sleep Architecture stacked column chart (Deep / REM / Light) with Shu-iro selection outline.
    fn wabi_sleep_stacked_chart(
        self,
        ui: &mut Ui,
        nights: &[SleepSession],
        selected: &mut Option<usize>,
    ) -> usize {
        if nights.is_empty() {
            return 0;
        }
        let w = ui.available_width().max(120.0);
        let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, 154.0), Sense::click_and_drag());
        let painter = ui.painter();

        let pad_x = 8.0_f32;
        let pad_right = 26.0_f32;
        let pad_top = 14.0_f32;
        let pad_bot = 24.0_f32;
        let chart_l = rect.min.x + pad_x;
        let chart_r = (rect.max.x - pad_right).max(chart_l + 40.0);
        let chart_t = rect.min.y + pad_top;
        let chart_b = rect.max.y - pad_bot;
        let chart_h = (chart_b - chart_t).max(40.0);

        let active_idx = Self::update_rect_touch_index(
            ui,
            rect,
            &resp,
            chart_l,
            chart_r,
            nights.len(),
            selected,
        );

        // Find max scale (at least 9.5h)
        let max_hrs = nights
            .iter()
            .map(|s| s.breakdown().asleep_min / 60.0)
            .fold(9.2_f64, f64::max)
            .ceil()
            .max(9.5);

        // Baseline hairline & 7h dashed target hairline
        painter.line_segment(
            [egui::pos2(chart_l, chart_b), egui::pos2(chart_r, chart_b)],
            Stroke::new(1.0_f32, self.border),
        );
        let target_y = chart_b - ((7.0 / max_hrs) as f32) * chart_h;
        Self::draw_dashed_hline(
            painter,
            chart_l,
            chart_r,
            target_y,
            Stroke::new(1.0_f32, self.red.gamma_multiply(0.35)),
            4.0,
            4.0,
        );
        let tgt_galley = painter.layout_no_wrap(
            "7h".to_string(),
            FontId::proportional(10.0),
            self.muted,
        );
        painter.galley(
            egui::pos2(
                chart_r + 4.0,
                (target_y - tgt_galley.size().y * 0.5)
                    .clamp(rect.min.y, (chart_b - tgt_galley.size().y).max(rect.min.y)),
            ),
            tgt_galley,
            self.muted,
        );

        let n = nights.len();
        let slot_w = (chart_r - chart_l) / n as f32;
        let col_w = (slot_w * 0.58).clamp(8.0, 24.0);

        for (i, s) in nights.iter().enumerate() {
            let b = s.breakdown();
            let asleep_h = b.asleep_min / 60.0;
            let total_px = ((asleep_h / max_hrs) as f32 * chart_h).clamp(2.0, chart_h);
            let is_sel = i == active_idx;
            let cx = chart_l + (i as f32 + 0.5) * slot_w;
            let x0 = cx - col_w * 0.5;
            let x1 = cx + col_w * 0.5;
            let col_top = chart_b - total_px;

            let stage_sum = (b.deep_min + b.rem_min + b.light_min).max(1.0);
            let deep_px = (b.deep_min / stage_sum) as f32 * total_px;
            let rem_px = (b.rem_min / stage_sum) as f32 * total_px;
            let light_px = (total_px - deep_px - rem_px).max(0.0);

            let alpha = if is_sel { 1.0_f32 } else { 0.72_f32 };
            let mut cur_b = chart_b;
            for (seg_h, base_col) in [
                (deep_px, self.sleep_deep),
                (rem_px, self.sleep_rem),
                (light_px, self.sleep_light),
            ] {
                if seg_h >= 1.0 {
                    let seg_t = (cur_b - seg_h).max(col_top);
                    painter.rect_filled(
                        egui::Rect::from_min_max(egui::pos2(x0, seg_t), egui::pos2(x1, cur_b)),
                        Rounding::same(1.5),
                        base_col.gamma_multiply(alpha),
                    );
                    cur_b = seg_t;
                }
            }

            if is_sel {
                let outline = egui::Rect::from_min_max(
                    egui::pos2(x0 - 2.0, col_top - 2.0),
                    egui::pos2(x1 + 2.0, chart_b + 1.0),
                );
                painter.rect_stroke(
                    outline,
                    Rounding::same(3.0),
                    Stroke::new(1.5_f32, self.red),
                );
            }

            let wd = Self::weekday_initial(s.date);
            let lbl_col = if is_sel { self.red } else { self.muted };
            let lbl = painter.layout_no_wrap(wd.to_string(), FontId::proportional(11.0), lbl_col);
            let lx = (cx - lbl.size().x * 0.5)
                .clamp(rect.min.x, (rect.max.x - lbl.size().x).max(rect.min.x));
            painter.galley(egui::pos2(lx, chart_b + 5.0), lbl, lbl_col);
        }

        active_idx
    }

    /// Bespoke Wabi-Sabi Daily Steps column chart with 10k target hairline & Shu-iro selection cap.
    fn wabi_steps_column_chart(
        self,
        ui: &mut Ui,
        days: &[DayMetrics],
        selected: &mut Option<usize>,
    ) -> usize {
        if days.is_empty() {
            return 0;
        }
        let w = ui.available_width().max(120.0);
        let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, 152.0), Sense::click_and_drag());
        let painter = ui.painter();

        let pad_x = 8.0_f32;
        let pad_right = 28.0_f32;
        let pad_top = 14.0_f32;
        let pad_bot = 24.0_f32;
        let chart_l = rect.min.x + pad_x;
        let chart_r = (rect.max.x - pad_right).max(chart_l + 40.0);
        let chart_t = rect.min.y + pad_top;
        let chart_b = rect.max.y - pad_bot;
        let chart_h = (chart_b - chart_t).max(40.0);

        let active_idx = Self::update_rect_touch_index(
            ui,
            rect,
            &resp,
            chart_l,
            chart_r,
            days.len(),
            selected,
        );

        let max_steps = days
            .iter()
            .filter_map(|d| d.steps)
            .map(|s| s as f64)
            .fold(11_500.0_f64, f64::max)
            .max(10_500.0);

        painter.line_segment(
            [egui::pos2(chart_l, chart_b), egui::pos2(chart_r, chart_b)],
            Stroke::new(1.0_f32, self.border),
        );

        let goal_y = chart_b - ((10_000.0 / max_steps) as f32) * chart_h;
        Self::draw_dashed_hline(
            painter,
            chart_l,
            chart_r,
            goal_y,
            Stroke::new(1.0_f32, self.red.gamma_multiply(0.4)),
            4.0,
            4.0,
        );
        let g_galley = painter.layout_no_wrap(
            "10k".to_string(),
            FontId::proportional(10.0),
            self.muted,
        );
        painter.galley(
            egui::pos2(
                chart_r + 4.0,
                (goal_y - g_galley.size().y * 0.5)
                    .clamp(rect.min.y, (chart_b - g_galley.size().y).max(rect.min.y)),
            ),
            g_galley,
            self.muted,
        );

        let n = days.len();
        let slot_w = (chart_r - chart_l) / n as f32;
        let col_w = (slot_w * 0.58).clamp(7.0, 20.0);

        for (i, d) in days.iter().enumerate() {
            let steps = d.steps.unwrap_or(0) as f64;
            let bar_h = ((steps / max_steps) as f32 * chart_h).clamp(2.0, chart_h);
            let is_sel = i == active_idx;
            let cx = chart_l + (i as f32 + 0.5) * slot_w;
            let x0 = cx - col_w * 0.5;
            let x1 = cx + col_w * 0.5;
            let bar_t = chart_b - bar_h;

            let base_col = if steps >= 10_000.0 {
                self.text
            } else if steps >= 7_500.0 {
                self.ink_mid
            } else {
                self.track
            };
            let fill = if is_sel {
                base_col
            } else {
                base_col.gamma_multiply(0.82)
            };
            painter.rect_filled(
                egui::Rect::from_min_max(egui::pos2(x0, bar_t), egui::pos2(x1, chart_b)),
                Rounding::same(2.5),
                fill,
            );
            if is_sel {
                let cap_b = (bar_t + 4.0).min(chart_b);
                painter.rect_filled(
                    egui::Rect::from_min_max(egui::pos2(x0, bar_t), egui::pos2(x1, cap_b)),
                    Rounding::same(2.0),
                    self.red,
                );
                let outline = egui::Rect::from_min_max(
                    egui::pos2(x0 - 2.0, bar_t - 2.0),
                    egui::pos2(x1 + 2.0, chart_b + 1.0),
                );
                painter.rect_stroke(outline, Rounding::same(3.0), Stroke::new(1.3_f32, self.red));
            }

            let wd = Self::weekday_initial(d.date);
            let lbl_col = if is_sel { self.red } else { self.muted };
            let lbl = painter.layout_no_wrap(wd.to_string(), FontId::proportional(10.5), lbl_col);
            let lx = (cx - lbl.size().x * 0.5)
                .clamp(rect.min.x, (rect.max.x - lbl.size().x).max(rect.min.x));
            painter.galley(egui::pos2(lx, chart_b + 5.0), lbl, lbl_col);
        }

        active_idx
    }

    /// Bespoke Wabi-Sabi touch-scrubbable trend line chart (used for Resting HR, HRV, Weight, Body Fat).
    fn wabi_trend_line_chart(
        self,
        ui: &mut Ui,
        points: &[(String, f64)],
        decimals: usize,
        selected: &mut Option<usize>,
    ) -> usize {
        if points.is_empty() {
            return 0;
        }
        let w = ui.available_width().max(120.0);
        let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, 154.0), Sense::click_and_drag());
        let painter = ui.painter();

        let chart_l = rect.min.x + 8.0;
        let chart_r = (rect.max.x - 42.0).max(chart_l + 60.0);
        let chart_t = rect.min.y + 12.0;
        let chart_b = rect.max.y - 22.0;
        let chart_w = (chart_r - chart_l).max(20.0);
        let chart_h = (chart_b - chart_t).max(30.0);

        let active_idx = Self::update_rect_touch_index(
            ui,
            rect,
            &resp,
            chart_l,
            chart_r,
            points.len(),
            selected,
        );

        let mut vmin = f64::INFINITY;
        let mut vmax = f64::NEG_INFINITY;
        for (_, v) in points {
            vmin = vmin.min(*v);
            vmax = vmax.max(*v);
        }
        if (vmax - vmin).abs() < 0.2 {
            vmin -= 1.0;
            vmax += 1.0;
        } else {
            let pad = (vmax - vmin) * 0.12;
            vmin -= pad;
            vmax += pad;
        }
        let span = (vmax - vmin).max(1e-3);

        // 3 horizontal guide hairlines + right-aligned scale labels strictly inside rect
        for (k, val) in [
            (0.0_f32, vmax),
            (0.5_f32, (vmax + vmin) * 0.5),
            (1.0_f32, vmin),
        ] {
            let gy = chart_t + k * chart_h;
            painter.line_segment(
                [egui::pos2(chart_l, gy), egui::pos2(chart_r, gy)],
                Stroke::new(1.0_f32, self.border_subtle),
            );
            let txt = format!("{val:.decimals$}");
            let galley = painter.layout_no_wrap(txt, FontId::proportional(10.0), self.muted);
            let gx = (rect.max.x - galley.size().x - 2.0).max(chart_r + 3.0);
            let gy_txt = (gy - galley.size().y * 0.5)
                .clamp(rect.min.y, (rect.max.y - galley.size().y).max(rect.min.y));
            painter.galley(egui::pos2(gx, gy_txt), galley, self.muted);
        }

        let n = points.len();
        let coords: Vec<egui::Pos2> = points
            .iter()
            .enumerate()
            .map(|(i, (_, v))| {
                let tx = if n == 1 {
                    0.5
                } else {
                    i as f32 / (n - 1) as f32
                };
                let ty = ((v - vmin) / span) as f32;
                egui::pos2(chart_l + tx * chart_w, chart_b - ty * chart_h)
            })
            .collect();

        if coords.len() >= 2 {
            Self::draw_polyline(painter, &coords, Stroke::new(2.0_f32, self.text));
        }
        for (i, &pt) in coords.iter().enumerate() {
            if i != active_idx {
                painter.circle_filled(pt, 2.3_f32, self.ink_mid);
            }
        }

        if let Some(&sel_pt) = coords.get(active_idx) {
            painter.line_segment(
                [egui::pos2(sel_pt.x, chart_t), egui::pos2(sel_pt.x, chart_b)],
                Stroke::new(1.0_f32, self.red.gamma_multiply(0.45)),
            );
            painter.circle_filled(sel_pt, 5.6_f32, self.surface);
            painter.circle_filled(sel_pt, 3.8_f32, self.red);
        }

        // Start, mid, end date captions strictly inside [chart_l..chart_r]
        let lbl_y = chart_b + 5.0;
        let indices: Vec<usize> = if n <= 1 {
            vec![0]
        } else if n == 2 {
            vec![0, 1]
        } else {
            vec![0, n / 2, n - 1]
        };
        for idx in indices {
            let (lbl_txt, _) = &points[idx];
            let galley =
                painter.layout_no_wrap(lbl_txt.clone(), FontId::proportional(10.0), self.muted);
            let px = coords[idx].x;
            let raw_x = if idx == 0 {
                chart_l
            } else if idx == n - 1 {
                chart_r - galley.size().x
            } else {
                px - galley.size().x * 0.5
            };
            let x = raw_x.clamp(chart_l, (chart_r - galley.size().x).max(chart_l));
            painter.galley(egui::pos2(x, lbl_y), galley, self.muted);
        }

        active_idx
    }

    /// Minimalist readout strip below a custom chart.
    fn chart_readout_bar(self, ui: &mut Ui, date_label: &str, primary_val: &str, details: &str) {
        let inner_w = (ui.available_width() - 26.0).max(120.0);
        Frame::default()
            .fill(self.surface_alt)
            .stroke(Stroke::new(1.0_f32, self.border))
            .rounding(Rounding::same(9.0))
            .inner_margin(Margin::symmetric(12.0, 8.0))
            .show(ui, |ui| {
                ui.set_width(inner_w);
                ui.set_max_width(inner_w);
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    ui.label(
                        RichText::new(date_label)
                            .size(12.0)
                            .strong()
                            .color(self.ink_mid),
                    );
                    ui.label(RichText::new("•").size(11.5).color(self.muted));
                    ui.label(
                        RichText::new(primary_val)
                            .size(14.0)
                            .strong()
                            .color(self.red),
                    );
                });
                if !details.is_empty() {
                    ui.add_space(2.0);
                    ui.add(
                        egui::Label::new(RichText::new(details).size(11.5).color(self.text)).wrap(),
                    );
                }
            });
    }

    fn recommendation_card(self, ui: &mut Ui, r: &reports::Recommendation) {
        let accent = match r.severity {
            Severity::Alert => self.red,
            Severity::Warning => self.warn,
            Severity::Info => self.muted,
            Severity::Good => self.text,
        };
        let inner_w = (ui.available_width() - 32.6).max(160.0);
        let resp = Frame::default()
            .fill(self.surface)
            .stroke(Stroke::new(1.0_f32, self.border))
            .rounding(Rounding::same(12.0))
            .inner_margin(Margin {
                left: 16.0,
                right: 14.0,
                top: 12.0,
                bottom: 12.0,
            })
            .show(ui, |ui| {
                ui.set_width(inner_w);
                ui.set_max_width(inner_w);
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = Vec2::new(6.0, 4.0);
                    self.hanko_badge(
                        ui,
                        &format!(
                            "{} • {}",
                            r.severity.badge_label().to_uppercase(),
                            r.category.label()
                        ),
                        accent,
                    );
                    ui.add(
                        egui::Label::new(
                            RichText::new(&r.title)
                                .size(14.5)
                                .strong()
                                .color(self.text),
                        )
                        .wrap(),
                    );
                });
                ui.add_space(5.0);
                ui.add(
                    egui::Label::new(RichText::new(&r.detail).size(12.5).color(self.ink_mid))
                        .wrap(),
                );
            })
            .response;

        let stripe = egui::Rect::from_min_max(
            egui::pos2(resp.rect.min.x + 1.0, resp.rect.min.y + 8.0),
            egui::pos2(resp.rect.min.x + 4.0, resp.rect.max.y - 8.0),
        );
        if stripe.height() > 2.0 {
            ui.painter().rect_filled(stripe, Rounding::same(1.5), accent);
        }
    }

    fn weekday_initial(date: NaiveDate) -> &'static str {
        match date.weekday() {
            chrono::Weekday::Mon => "M",
            chrono::Weekday::Tue => "T",
            chrono::Weekday::Wed => "W",
            chrono::Weekday::Thu => "T",
            chrono::Weekday::Fri => "F",
            chrono::Weekday::Sat => "S",
            chrono::Weekday::Sun => "S",
        }
    }
}

// ---------------------------------------------------------------------------
// App State
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tab {
    Today,
    Body,
    Sleep,
    Reports,
    Settings,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BodySubTab {
    Scale,
    Activity,
}

pub struct HealthHubApp {
    pub store: Store,
    pub bridge: PlatformBridge,
    pub assembler: S400Assembler,
    pub tab: Tab,
    pub body_sub_tab: BodySubTab,
    pub dark_mode: bool,
    pub status_msg: String,
    pub status_level: StatusLevel,
    pub health_granted: bool,
    pub ble_granted: bool,
    pub hc_available: bool,
    pub sync_days_back: i64,
    pub last_ble_poll: Instant,
    pub last_seen_mac: Option<(String, i32)>,
    last_store_mtime: Option<SystemTime>,

    /// Top & bottom safe-area insets in logical points (for camera cutout & gesture bar).
    pub safe_top: f32,
    pub safe_bottom: f32,

    // Manual weigh-in inputs
    pub manual_weight: String,
    pub manual_impedance: String,
    pub manual_body_fat: String,

    // Settings form inputs
    pub form_height_cm: String,
    pub form_birth_year: String,
    pub form_sex: Sex,
    pub form_bindkey: String,
    pub form_profile_slot: String,
    pub form_scale_mac: String,

    // Reports state
    pub report_period: Period,
    pub cached_report: Option<(Period, NaiveDate, Report)>,

    // Interactive chart selection state (readout shown below each chart)
    pub selected_steps_idx: Option<usize>,
    pub selected_heart_idx: Option<usize>,
    pub selected_sleep_idx: Option<usize>,
    pub selected_body_idx: Option<usize>,
    pub sleep_days_window: usize,
    pub heart_show_hrv: bool,
    pub body_show_bf: bool,

    // Destructive-action confirmation state
    confirm_delete_scale_ts: Option<i64>,
    confirm_clear_data: bool,
    did_initial_sync: bool,

    // App update check state
    pub update_checking: bool,
    pub update_result: Option<Result<UpdateCheckOutcome, String>>,
}

impl HealthHubApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let path = PlatformBridge::storage_path();
        let last_store_mtime = Store::file_mtime(&path);
        let store = Store::load(&path);
        let profile = store.profile();

        let bridge = PlatformBridge::new();
        bridge.check_permissions();
        bridge.query_safe_insets();

        let (default_top, default_bottom) = if cfg!(target_os = "android") {
            (42.0, 18.0)
        } else {
            (10.0, 6.0)
        };

        let saved_dark = store.settings.dark_mode;
        let saved_days = match store.settings.sync_days_back {
            30 | 90 | 365 => store.settings.sync_days_back,
            _ => 30,
        };

        let app = Self {
            form_height_cm: format!("{:.0}", profile.height_cm),
            form_birth_year: profile.birth_year.to_string(),
            form_sex: profile.sex,
            form_bindkey: store.settings.bindkey.clone(),
            form_profile_slot: store
                .settings
                .scale_profile_id
                .map(|v| v.to_string())
                .unwrap_or_default(),
            form_scale_mac: store.settings.scale_mac.clone().unwrap_or_default(),
            store,
            bridge,
            assembler: S400Assembler::default(),
            tab: Tab::Today,
            body_sub_tab: BodySubTab::Scale,
            dark_mode: saved_dark,
            status_msg: String::new(),
            status_level: StatusLevel::Info,
            health_granted: false,
            ble_granted: false,
            hc_available: true,
            sync_days_back: saved_days,
            last_ble_poll: Instant::now(),
            last_seen_mac: None,
            last_store_mtime,
            safe_top: default_top,
            safe_bottom: default_bottom,
            manual_weight: "75.0".into(),
            manual_impedance: String::new(),
            manual_body_fat: String::new(),
            report_period: Period::Week,
            cached_report: None,
            selected_steps_idx: None,
            selected_heart_idx: None,
            selected_sleep_idx: None,
            selected_body_idx: None,
            sleep_days_window: 7,
            heart_show_hrv: false,
            body_show_bf: false,
            confirm_delete_scale_ts: None,
            confirm_clear_data: false,
            did_initial_sync: false,
            update_checking: false,
            update_result: None,
        };
        app.apply_theme(&cc.egui_ctx);
        app
    }

    fn pal(&self) -> Palette {
        if self.dark_mode {
            Palette::dark()
        } else {
            Palette::light()
        }
    }

    fn set_status(&mut self, level: StatusLevel, msg: impl Into<String>) {
        self.status_level = level;
        self.status_msg = msg.into();
    }

    fn apply_theme(&self, ctx: &egui::Context) {
        let p = self.pal();
        let mut visuals = if self.dark_mode {
            egui::Visuals::dark()
        } else {
            egui::Visuals::light()
        };
        visuals.panel_fill = p.bg;
        visuals.window_fill = p.surface;
        visuals.extreme_bg_color = p.surface_alt;
        visuals.faint_bg_color = p.surface_alt;
        visuals.override_text_color = Some(p.text);
        visuals.widgets.noninteractive.bg_fill = p.surface;
        visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, p.border);
        visuals.widgets.noninteractive.rounding = Rounding::same(10.0);
        visuals.widgets.inactive.bg_fill = p.surface_alt;
        visuals.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, p.border);
        visuals.widgets.inactive.rounding = Rounding::same(8.0);
        visuals.widgets.hovered.bg_fill = p.red.gamma_multiply(0.18);
        visuals.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, p.red);
        visuals.widgets.hovered.rounding = Rounding::same(8.0);
        visuals.widgets.active.bg_fill = p.red.gamma_multiply(0.28);
        visuals.widgets.active.bg_stroke = Stroke::new(1.2_f32, p.red);
        visuals.widgets.active.rounding = Rounding::same(8.0);
        visuals.selection.bg_fill = p.red.gamma_multiply(0.24);
        visuals.selection.stroke = Stroke::new(1.2_f32, p.red);
        ctx.set_visuals(visuals);

        let mut style = (*ctx.style()).clone();
        style.spacing.item_spacing = egui::vec2(12.0, 12.0);
        style.spacing.button_padding = egui::vec2(14.0, 9.0);
        ctx.set_style(style);
    }

    fn invalidate_report(&mut self) {
        self.cached_report = None;
    }

    fn save_store(&mut self) {
        self.invalidate_report();
        if let Err(e) = self.store.save() {
            self.set_status(StatusLevel::Error, format!("Save error: {e}"));
        } else {
            self.last_store_mtime = Store::file_mtime(&PlatformBridge::storage_path());
            self.bridge.refresh_widgets();
        }
    }

    fn reload_store_if_externally_updated(&mut self) {
        let path = PlatformBridge::storage_path();
        let Some(disk_mtime) = Store::file_mtime(&path) else {
            return;
        };
        let is_newer = match self.last_store_mtime {
            Some(prev) => disk_mtime > prev,
            None => true,
        };
        if is_newer {
            let prev_len = self.store.scale.len();
            self.store = Store::load(&path);
            self.last_store_mtime = Some(disk_mtime);
            self.invalidate_report();
            self.selected_body_idx = None;
            if self.store.scale.len() > prev_len {
                if let Some(m) = self.store.latest_measurement() {
                    self.set_status(
                        StatusLevel::Success,
                        format!("Synced widget weigh-in: {:.1} kg", m.weight_kg),
                    );
                }
            }
        }
    }

    fn process_events(&mut self) {
        let now_ms = Local::now().timestamp_millis();
        if self.bridge.scanning && self.last_ble_poll.elapsed() >= StdDuration::from_millis(750) {
            self.last_ble_poll = Instant::now();
            self.bridge.poll_ble_packets();
            if let Some(m) = self.assembler.flush_if_stale(now_ms) {
                self.commit_s400_measurement(m);
            }
        }

        for ev in self.bridge.poll() {
            match ev {
                PlatformEvent::Status(msg) => {
                    let level = if msg.to_ascii_lowercase().contains("error")
                        || msg.to_ascii_lowercase().contains("fail")
                    {
                        StatusLevel::Error
                    } else {
                        StatusLevel::Info
                    };
                    self.set_status(level, msg);
                }
                PlatformEvent::PermissionsStatus {
                    health_granted,
                    ble_granted,
                    hc_available,
                } => {
                    self.health_granted = health_granted;
                    self.ble_granted = ble_granted;
                    self.hc_available = hc_available;
                    if cfg!(target_os = "android") && health_granted && !self.did_initial_sync {
                        self.did_initial_sync = true;
                        self.bridge.sync_health_connect(self.sync_days_back);
                    }
                }
                PlatformEvent::SafeInsets { top, bottom } => {
                    self.safe_top = top.max(42.0);
                    self.safe_bottom = bottom.max(18.0);
                }
                PlatformEvent::ClipboardPasted { target, text } => {
                    let cleaned = text.trim();
                    if cleaned.is_empty() {
                        self.set_status(StatusLevel::Warn, "Clipboard is empty.");
                    } else {
                        match target {
                            ClipboardTarget::Bindkey => {
                                let hex_only: String =
                                    cleaned.chars().filter(|c| c.is_ascii_hexdigit()).collect();
                                let final_key = if hex_only.len() == 32 {
                                    hex_only
                                } else {
                                    cleaned.to_string()
                                };
                                self.form_bindkey = final_key;
                                self.set_status(
                                    StatusLevel::Info,
                                    format!(
                                        "Pasted bindkey ({} chars). Tap 'Save Settings' below.",
                                        self.form_bindkey.len()
                                    ),
                                );
                            }
                            ClipboardTarget::ScaleMac => {
                                self.form_scale_mac = cleaned.to_string();
                                self.set_status(
                                    StatusLevel::Info,
                                    "Pasted scale MAC address. Tap 'Save Settings' below.",
                                );
                            }
                        }
                    }
                }
                PlatformEvent::HealthData(Ok(import)) => {
                    let summary = self.store.merge_health(import);
                    self.store.last_sync_ms = Some(now_ms);
                    self.save_store();
                    self.set_status(StatusLevel::Success, summary);
                }
                PlatformEvent::HealthData(Err(e)) => {
                    self.set_status(StatusLevel::Error, format!("Health Connect: {e}"));
                }
                PlatformEvent::BleAdvertisements(ads) => {
                    let key = mibeacon::parse_bindkey(&self.store.settings.bindkey);
                    let has_mac_filter = self
                        .store
                        .settings
                        .scale_mac
                        .as_ref()
                        .is_some_and(|s| !s.trim().is_empty());
                    for ad in ads {
                        if let Some(filter_mac) = &self.store.settings.scale_mac {
                            if !filter_mac.trim().is_empty()
                                && !filter_mac.eq_ignore_ascii_case(&ad.mac)
                            {
                                continue;
                            }
                        }
                        let Some(mac_bytes) = mibeacon::parse_mac(&ad.mac) else {
                            continue;
                        };
                        let Some(raw_bytes) = mibeacon::parse_hex(&ad.data_hex) else {
                            continue;
                        };
                        if !has_mac_filter && !mibeacon::is_s400_frame(&raw_bytes) {
                            continue;
                        }
                        self.last_seen_mac = Some((ad.mac.clone(), ad.rssi));
                        if let Some(m) =
                            self.assembler
                                .feed(mac_bytes, &raw_bytes, key.as_ref(), ad.time_ms)
                        {
                            if self.store.settings.scale_mac.is_none() {
                                self.store.settings.scale_mac = Some(ad.mac.clone());
                                self.form_scale_mac = ad.mac.clone();
                            }
                            self.commit_s400_measurement(m);
                        } else if self.assembler.has_pending() {
                            self.set_status(
                                StatusLevel::Info,
                                format!(
                                    "Weight locked ({}) — keep standing barefoot for impedance…",
                                    ad.mac
                                ),
                            );
                        } else if let Some(err) = &self.assembler.last_error {
                            if self.assembler.decrypt_failures > 0 {
                                self.set_status(
                                    StatusLevel::Warn,
                                    format!(
                                        "S400 decrypt failed ({err}) — check bindkey in Settings"
                                    ),
                                );
                            }
                        }
                    }
                }
                PlatformEvent::UpdateChecked(res) => {
                    self.update_checking = false;
                    match &res {
                        Ok(UpdateCheckOutcome::UpdateAvailable { release, .. }) => {
                            self.set_status(
                                StatusLevel::Success,
                                format!(
                                    "Update available: v{} (current v{}). Open Settings to download.",
                                    release.version,
                                    platform::APP_VERSION
                                ),
                            );
                        }
                        Ok(UpdateCheckOutcome::UpToDate { current, .. }) => {
                            self.set_status(
                                StatusLevel::Info,
                                format!("Health Hub v{current} is up to date."),
                            );
                        }
                        Ok(UpdateCheckOutcome::NoReleasesYet { current, .. }) => {
                            self.set_status(
                                StatusLevel::Info,
                                format!("No GitHub releases published yet (current v{current})."),
                            );
                        }
                        Err(e) => {
                            self.set_status(StatusLevel::Warn, format!("Update check failed: {e}"));
                        }
                    }
                    self.update_result = Some(res);
                }
            }
        }
    }

    fn commit_s400_measurement(&mut self, m: mibeacon::S400Measurement) {
        if let Some(slot) = self.store.settings.scale_profile_id {
            if slot != 0 && m.profile_id != slot {
                self.set_status(
                    StatusLevel::Warn,
                    format!(
                        "Ignored weigh-in for profile #{} (filtered to #{slot})",
                        m.profile_id
                    ),
                );
                return;
            }
        }
        let meas = ScaleMeasurement {
            time_ms: m.time_ms,
            weight_kg: m.weight_kg,
            impedance_low: m.impedance_low,
            impedance_high: m.impedance_high,
            heart_rate: m.heart_rate,
            profile_id: Some(m.profile_id),
            reported_body_fat: None,
            source: MeasurementSource::ScaleBle,
        };
        self.store.add_measurement(meas);
        self.save_store();
        self.bridge.stop_ble_scanning_quiet();
        self.set_status(
            StatusLevel::Success,
            format!(
                "Saved S400 weigh-in: {:.1} kg{}",
                m.weight_kg,
                m.heart_rate
                    .map(|hr| format!(" • {hr} bpm"))
                    .unwrap_or_default()
            ),
        );
    }

    // -----------------------------------------------------------------------
    // Minimalist Header, Status Banner & Word-Only Bottom Navigation
    // -----------------------------------------------------------------------

    fn ui_header(&mut self, ui: &mut Ui) {
        let p = self.pal();
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 10.0;
            let (mark_rect, _) = ui.allocate_exact_size(Vec2::splat(28.0), Sense::hover());
            Palette::paint_enso_brand_mark(ui.painter(), mark_rect, p);

            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 1.0;
                ui.label(
                    RichText::new("Health Hub")
                        .font(FontId::proportional(19.5))
                        .strong()
                        .color(p.text),
                );
                let sync_sub = match self.store.last_sync_ms {
                    Some(ms) => format!("Synced {}", Self::fmt_short_time(ms)),
                    None => format!("v{} • Local", platform::APP_VERSION),
                };
                ui.label(RichText::new(sync_sub).size(11.0).color(p.muted));
            });

            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                let settings_active = self.tab == Tab::Settings;
                let settings_style = if settings_active {
                    BtnStyle::InkSolid
                } else {
                    BtnStyle::Subtle
                };
                let settings_resp = p.wabi_button(ui, "Settings", settings_style);
                if matches!(
                    self.update_result,
                    Some(Ok(UpdateCheckOutcome::UpdateAvailable { .. }))
                ) {
                    let dot_center = egui::pos2(
                        settings_resp.rect.max.x - 6.0,
                        settings_resp.rect.min.y + 6.0,
                    );
                    ui.painter().circle_filled(dot_center, 3.5, p.red);
                }
                if settings_resp
                    .on_hover_text("Settings, Permissions & Updates")
                    .clicked()
                {
                    self.bridge.check_permissions();
                    self.tab = if settings_active {
                        Tab::Today
                    } else {
                        Tab::Settings
                    };
                }

                if p.wabi_button(ui, "Sync", BtnStyle::Subtle)
                    .on_hover_text("Sync Fitbit Air metrics from Health Connect")
                    .clicked()
                {
                    self.bridge.sync_health_connect(self.sync_days_back);
                }
            });
        });
    }

    fn ui_status_banner(&mut self, ui: &mut Ui) {
        if self.status_msg.is_empty() {
            return;
        }
        let p = self.pal();
        let accent = match self.status_level {
            StatusLevel::Success | StatusLevel::Info => p.text,
            StatusLevel::Warn => p.warn,
            StatusLevel::Error => p.red,
        };
        let mut dismiss = false;
        let inner_w = (ui.available_width() - 26.0).max(140.0);
        Frame::default()
            .fill(p.surface)
            .stroke(Stroke::new(1.0_f32, p.border))
            .rounding(Rounding::same(10.0))
            .inner_margin(Margin::symmetric(12.0, 8.0))
            .show(ui, |ui| {
                ui.set_width(inner_w);
                ui.set_max_width(inner_w);
                let msg_w = (inner_w - 42.0).max(80.0);
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    let (dot_r, _) = ui.allocate_exact_size(Vec2::new(8.0, 14.0), Sense::hover());
                    ui.painter().circle_filled(dot_r.center(), 3.0, accent);
                    ui.allocate_ui_with_layout(
                        Vec2::new(msg_w, 0.0),
                        Layout::top_down(Align::Min),
                        |ui| {
                            ui.set_width(msg_w);
                            ui.set_max_width(msg_w);
                            ui.add(
                                egui::Label::new(
                                    RichText::new(&self.status_msg).size(12.0).color(p.text),
                                )
                                .wrap(),
                            );
                        },
                    );
                    let (x_rect, x_resp) =
                        ui.allocate_exact_size(Vec2::new(20.0, 20.0), Sense::click());
                    Palette::paint_x_mark(ui.painter(), x_rect.center(), 4.0, p.muted);
                    if x_resp.clicked() {
                        dismiss = true;
                    }
                });
            });
        if dismiss {
            self.status_msg.clear();
        }
    }

    /// Word-only 4-tab bottom bar matching `wabi_sabi_concept.html`.
    fn ui_bottom_nav(&mut self, ui: &mut Ui) {
        let p = self.pal();
        let items = [
            (Tab::Today, "Today"),
            (Tab::Body, "Body"),
            (Tab::Sleep, "Sleep"),
            (Tab::Reports, "Reports"),
        ];
        let cols = items.len();
        let avail_w = ui.available_width();
        let col_w = (avail_w / cols as f32).floor().max(64.0);

        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            for (t, label) in items {
                let selected = self.tab == t;
                let fg = if selected { p.text } else { p.muted };
                let (rect, resp) =
                    ui.allocate_exact_size(Vec2::new(col_w, 46.0), Sense::click());
                if resp.hovered() && !selected {
                    ui.painter().rect_filled(
                        rect.shrink2(Vec2::new(6.0, 6.0)),
                        Rounding::same(8.0),
                        p.text.gamma_multiply(0.05),
                    );
                }

                let label_galley = ui.painter().layout_no_wrap(
                    label.to_string(),
                    FontId::proportional(if selected { 13.5 } else { 13.0 }),
                    fg,
                );
                let label_pos = egui::pos2(
                    rect.center().x - label_galley.size().x * 0.5,
                    rect.center().y - label_galley.size().y * 0.5 - 2.0,
                );
                ui.painter().galley(label_pos, label_galley, fg);

                if selected {
                    let underline = egui::Rect::from_center_size(
                        egui::pos2(rect.center().x, rect.max.y - 6.0),
                        Vec2::new(20.0, 2.5),
                    );
                    ui.painter()
                        .rect_filled(underline, Rounding::same(1.25), p.red);
                }

                if resp.clicked() {
                    self.tab = t;
                }
            }
        });
    }

    // -----------------------------------------------------------------------
    // Today Tab (Serene Wabi-Sabi Daily Overview)
    // -----------------------------------------------------------------------

    fn ui_today(&mut self, ui: &mut Ui) {
        let p = self.pal();
        let today = Local::now().date_naive();
        let yesterday = today - Duration::days(1);

        // Quick permissions reminder on Android when something isn't granted
        if cfg!(target_os = "android")
            && (!self.hc_available || !self.health_granted || !self.ble_granted)
        {
            p.accent_card(ui, p.warn, |ui| {
                ui.horizontal_wrapped(|ui| {
                    p.hanko_badge(ui, "SETUP NEEDED", p.warn);
                    ui.label(
                        RichText::new(if !self.health_granted && !self.ble_granted {
                            "Grant Health Connect & Bluetooth access"
                        } else if !self.health_granted {
                            "Health Connect permission missing"
                        } else {
                            "Bluetooth scan permission missing"
                        })
                        .size(13.0)
                        .strong(),
                    );
                });
                ui.add_space(6.0);
                if p.wabi_button(ui, "Grant Permissions", BtnStyle::PrimaryRed)
                    .clicked()
                {
                    self.bridge.request_permissions();
                }
            });
        }

        // Onboarding card when store is empty
        if self.store.days.is_empty() && self.store.scale.is_empty() {
            p.accent_card(ui, p.red, |ui| {
                p.eyebrow(ui, "GET STARTED");
                ui.label(
                    RichText::new("Welcome to Health Hub")
                        .size(19.0)
                        .strong()
                        .color(p.text),
                );
                ui.add_space(2.0);
                ui.label(
                    RichText::new(
                        "Connect Google Fitbit Air (via Health Connect) and your Xiaomi Scale S400, or explore with sample data.",
                    )
                    .size(13.0)
                    .color(p.muted),
                );
                ui.add_space(8.0);
                ui.horizontal_wrapped(|ui| {
                    if p.wabi_button(ui, "Permissions", BtnStyle::PrimaryRed)
                        .clicked()
                    {
                        self.bridge.request_permissions();
                    }
                    if p.wabi_button(ui, "Sync Fitbit", BtnStyle::Subtle)
                        .clicked()
                    {
                        self.bridge.sync_health_connect(self.sync_days_back);
                    }
                    if p.wabi_button(ui, "Load Demo Data", BtnStyle::Subtle)
                        .clicked()
                    {
                        platform::populate_demo_data(&mut self.store);
                        self.save_store();
                        self.set_status(StatusLevel::Success, "Loaded 35 days of demo data.");
                    }
                });
            });
        }

        // 1. Activity Hero Card (Ensō Ring + Hairline Detail Stack)
        let today_day = self.store.days.get(&today).cloned();
        let showing_yesterday_act = today_day.is_none() && self.store.days.contains_key(&yesterday);
        let day = today_day
            .or_else(|| self.store.days.get(&yesterday).cloned())
            .unwrap_or_else(|| DayMetrics::new(today));

        let steps_val = day.steps.unwrap_or(0);
        let steps_ratio = steps_val as f32 / 10_000.0;
        let goal_pct = (steps_ratio * 100.0).min(999.0);

        p.card(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                p.eyebrow(ui, "ACTIVITY • FITBIT AIR");
                let (lbl, col) = if showing_yesterday_act {
                    (format!("Yesterday • {}", day.date), p.warn)
                } else {
                    (Self::fmt_friendly_date(day.date, today), p.muted)
                };
                p.hanko_badge(ui, &lbl, col);
                p.hanko_badge(
                    ui,
                    &format!("{goal_pct:.0}% GOAL"),
                    if steps_val >= 10_000 { p.red } else { p.ink_mid },
                );
            });

            ui.add_space(10.0);
            let ring_d = 104.0_f32;
            let full_w = ui.available_width();
            let right_w = (full_w - ring_d - 14.0).max(90.0);
            let steps_lbl = day
                .steps
                .map(Self::fmt_thousands)
                .unwrap_or_else(|| "–".into());
            let dist_ex = format!(
                "{} / {}",
                day.distance_m
                    .map(|m| format!("{:.1} km", m / 1000.0))
                    .unwrap_or_else(|| "–".into()),
                day.exercise_min
                    .map(|m| format!("{m:.0} min"))
                    .unwrap_or_else(|| "–".into()),
            );
            let active_kcal = day
                .active_kcal
                .map(|v| format!("{v:.0} kcal"))
                .unwrap_or_else(|| "–".into());
            let total_kcal_sub = day
                .total_kcal
                .map(|v| format!("Total {v:.0} kcal"))
                .unwrap_or_else(|| "Target 10,000".into());

            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = 14.0;
                p.enso_progress_ring(ui, steps_ratio, ring_d, &steps_lbl, "steps");
                ui.allocate_ui_with_layout(
                    Vec2::new(right_w, ring_d),
                    Layout::top_down(Align::Min),
                    |ui| {
                        ui.set_width(right_w);
                        ui.set_max_width(right_w);
                        ui.label(
                            RichText::new("Distance & Exercise")
                                .size(11.0)
                                .color(p.muted),
                        );
                        ui.add(
                            egui::Label::new(
                                RichText::new(&dist_ex)
                                    .size(14.5)
                                    .strong()
                                    .color(p.text),
                            )
                            .wrap(),
                        );
                        ui.add_space(4.0);
                        ui.separator();
                        ui.add_space(2.0);
                        ui.label(RichText::new("Active Burn").size(11.0).color(p.muted));
                        ui.horizontal_wrapped(|ui| {
                            ui.spacing_mut().item_spacing.x = 6.0;
                            ui.label(
                                RichText::new(&active_kcal)
                                    .size(14.5)
                                    .strong()
                                    .color(p.text),
                            );
                            ui.label(RichText::new(&total_kcal_sub).size(11.0).color(p.muted));
                        });
                    },
                );
            });

            if !self.store.days.is_empty() {
                ui.add_space(10.0);
                if p.wabi_link_button(ui, "Activity & Heart details")
                    .clicked()
                {
                    self.tab = Tab::Body;
                    self.body_sub_tab = BodySubTab::Activity;
                }
            }
        });

        // 2. Heart & Recovery (7d) — De-boxed hairline split + sparklines
        let recent_days: Vec<_> = self
            .store
            .days
            .values()
            .rev()
            .take(7)
            .cloned()
            .collect::<Vec<_>>()
            .into_iter()
            .rev()
            .collect();
        let rhr_series: Vec<f64> = recent_days.iter().filter_map(|d| d.resting_hr).collect();
        let hrv_series: Vec<f64> = recent_days.iter().filter_map(|d| d.hrv_rmssd).collect();
        let rhr_latest = day.resting_hr.or_else(|| rhr_series.last().copied());
        let hrv_latest = day.hrv_rmssd.or_else(|| hrv_series.last().copied());
        let rhr_delta = (rhr_series.len() >= 2)
            .then(|| rhr_series.last().unwrap() - rhr_series.first().unwrap());
        let hrv_delta = (hrv_series.len() >= 2)
            .then(|| hrv_series.last().unwrap() - hrv_series.first().unwrap());

        p.card(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                p.eyebrow(ui, "PULSE & RECOVERY");
                p.hanko_badge(ui, "7d", p.muted);
            });
            ui.add_space(8.0);
            p.hairline_v_split(
                ui,
                |ui| {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("Resting HR").size(11.5).color(p.muted));
                        if let Some(d) = rhr_delta {
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                let col = if d >= 1.5 { p.red } else { p.ink_mid };
                                ui.label(
                                    RichText::new(format!("{d:+.0} bpm"))
                                        .size(11.0)
                                        .strong()
                                        .color(col),
                                );
                            });
                        }
                    });
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 4.0;
                        ui.label(
                            RichText::new(
                                rhr_latest
                                    .map(|v| format!("{v:.0}"))
                                    .unwrap_or_else(|| "–".into()),
                            )
                            .font(FontId::proportional(22.0))
                            .strong()
                            .color(p.text),
                        );
                        ui.label(RichText::new("bpm").size(11.5).color(p.muted));
                    });
                    ui.add_space(4.0);
                    p.sparkline(ui, &rhr_series, 24.0, true);
                },
                |ui| {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("HRV RMSSD").size(11.5).color(p.muted));
                        if let Some(d) = hrv_delta {
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                let col = if d <= -5.0 { p.red } else { p.ink_mid };
                                ui.label(
                                    RichText::new(format!("{d:+.0} ms"))
                                        .size(11.0)
                                        .strong()
                                        .color(col),
                                );
                            });
                        }
                    });
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 4.0;
                        ui.label(
                            RichText::new(
                                hrv_latest
                                    .map(|v| format!("{v:.0}"))
                                    .unwrap_or_else(|| "–".into()),
                            )
                            .font(FontId::proportional(22.0))
                            .strong()
                            .color(p.text),
                        );
                        ui.label(RichText::new("ms").size(11.5).color(p.muted));
                    });
                    ui.add_space(4.0);
                    p.sparkline(ui, &hrv_series, 24.0, false);
                },
            );
        });

        // 3. Sleep Hero Card
        let sleep_session = self
            .store
            .sleep_for(today)
            .or_else(|| self.store.sleep_for(yesterday))
            .or_else(|| self.store.sleep.last())
            .cloned();
        p.card(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                p.eyebrow(ui, "LAST SLEEP • FITBIT AIR");
                if let Some(s) = &sleep_session {
                    let lbl = Self::fmt_friendly_date(s.date, today);
                    p.hanko_badge(ui, &lbl, p.muted);
                }
            });
            ui.add_space(4.0);
            if let Some(s) = sleep_session {
                let b = s.breakdown();
                let hrs = b.asleep_min / 60.0;
                let (goal_lbl, goal_col) = if (7.0..=9.0).contains(&hrs) {
                    ("7–9h target", p.text)
                } else if hrs >= 6.0 {
                    ("Slightly short", p.warn)
                } else {
                    ("Short sleep", p.red)
                };
                let eff = if b.in_bed_min > 1.0 {
                    (b.asleep_min / b.in_bed_min * 100.0).clamp(0.0, 100.0)
                } else {
                    100.0
                };
                ui.horizontal_wrapped(|ui| {
                    ui.label(
                        RichText::new(reports::fmt_hours(b.asleep_min))
                            .font(FontId::proportional(26.0))
                            .strong()
                            .color(p.text),
                    );
                    p.hanko_badge(ui, goal_lbl, goal_col);
                });
                ui.add(
                    egui::Label::new(
                        RichText::new(format!(
                            "Bedtime {} • In bed {} • {:.0}% efficiency",
                            reports::fmt_clock(s.bedtime_min as f64),
                            reports::fmt_hours(b.in_bed_min),
                            eff
                        ))
                        .size(12.0)
                        .color(p.muted),
                    )
                    .wrap(),
                );
                if let Some(sleep_day) = self.store.days.get(&s.date) {
                    if sleep_day.spo2_avg.is_some() || sleep_day.resp_rate.is_some() {
                        ui.add(
                            egui::Label::new(
                                RichText::new(format!(
                                    "Overnight SpO2: {} • Resp rate: {}",
                                    sleep_day
                                        .spo2_avg
                                        .map(|v| format!("{v:.1}%"))
                                        .unwrap_or_else(|| "–".into()),
                                    sleep_day
                                        .resp_rate
                                        .map(|v| format!("{v:.1}/min"))
                                        .unwrap_or_else(|| "–".into()),
                                ))
                                .size(11.5)
                                .color(p.ink_mid),
                            )
                            .wrap(),
                        );
                    }
                }
                ui.add_space(8.0);
                p.sleep_stage_bar(ui, &b);
                ui.add_space(8.0);
                if p.wabi_link_button(ui, "Sleep architecture").clicked() {
                    self.tab = Tab::Sleep;
                }
            } else {
                ui.label(
                    RichText::new("No sleep session recorded yet.")
                        .size(13.0)
                        .color(p.muted),
                );
            }
        });

        // 4. Xiaomi S400 Scale Hero Card
        let profile = self.store.profile();
        let age = profile.age_on(today);
        let latest_meas = self.store.latest_measurement().cloned();
        let prev_meas = if self.store.scale.len() >= 2 {
            self.store.scale.get(self.store.scale.len() - 2).cloned()
        } else {
            None
        };

        p.card(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                p.eyebrow(ui, "SCALE • XIAOMI S400");
                let resp = if self.bridge.scanning {
                    p.wabi_button(ui, "Stop Scan", BtnStyle::Danger)
                } else {
                    p.wabi_button(ui, "Scan Scale", BtnStyle::Subtle)
                };
                if resp.clicked() {
                    let next = !self.bridge.scanning;
                    self.bridge.set_ble_scanning(next);
                }
            });

            if self.bridge.scanning {
                ui.add_space(3.0);
                p.hanko_badge(ui, "LISTENING — STEP ON BAREFOOT", p.red);
            }

            if let Some(m) = latest_meas {
                let c = bodycomp::compute(&m, &profile, age);
                ui.add_space(6.0);
                ui.horizontal_wrapped(|ui| {
                    ui.label(
                        RichText::new(format!("{:.1} kg", c.weight_kg))
                            .font(FontId::proportional(27.0))
                            .strong()
                            .color(p.text),
                    );
                    if let Some(prev) = prev_meas {
                        let diff = c.weight_kg - prev.weight_kg;
                        let delta_col = if diff.abs() < 0.2 { p.muted } else { p.red };
                        p.hanko_badge(ui, &format!("{diff:+.1} kg vs prev"), delta_col);
                    }
                    ui.label(
                        RichText::new(Self::fmt_short_time(m.time_ms))
                            .size(11.5)
                            .color(p.muted),
                    );
                });

                ui.add_space(4.0);
                let summary_line = format!(
                    "Body Fat {} • Muscle {} • Visceral {} • BMI {:.1}",
                    c.body_fat_pct
                        .map(|v| format!("{v:.1}%"))
                        .unwrap_or_else(|| "–".into()),
                    c.muscle_mass_kg
                        .map(|v| format!("{v:.1} kg"))
                        .unwrap_or_else(|| "–".into()),
                    c.visceral_fat
                        .map(|v| format!("Lv {v:.0}"))
                        .unwrap_or_else(|| "–".into()),
                    c.bmi
                );
                ui.add(
                    egui::Label::new(RichText::new(summary_line).size(12.0).color(p.ink_mid))
                        .wrap(),
                );
                ui.add_space(8.0);

                if let Some(bf) = c.body_fat_pct {
                    let (lo, hi, obese) = bodycomp::body_fat_ranges(profile.sex, age);
                    let r = bodycomp::rate_body_fat(bf, profile.sex, age);
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("Body Fat Scale").size(11.5).color(p.muted));
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            ui.label(
                                RichText::new(format!("{bf:.1}% • {}", r.label()))
                                    .size(11.5)
                                    .strong()
                                    .color(p.rating_color(r)),
                            );
                        });
                    });
                    let norm = Palette::piecewise_4zone_norm(bf, lo, hi, obese, 4.0, obese + 12.0);
                    p.wabi_range_ruler(ui, Some(norm), ["Low", "Healthy", "High", "Obese"], 1);
                } else {
                    let bmi_r = bodycomp::rate_bmi(c.bmi);
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("BMI Scale").size(11.5).color(p.muted));
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            ui.label(
                                RichText::new(format!("{:.1} • {}", c.bmi, bmi_r.label()))
                                    .size(11.5)
                                    .strong()
                                    .color(p.rating_color(bmi_r)),
                            );
                        });
                    });
                    let norm = Palette::piecewise_4zone_norm(c.bmi, 18.5, 25.0, 30.0, 14.0, 40.0);
                    p.wabi_range_ruler(
                        ui,
                        Some(norm),
                        ["<18.5", "18.5-25", "25-30", ">30"],
                        1,
                    );
                }

                ui.add_space(8.0);
                if p.wabi_link_button(ui, "Body & Scale details").clicked() {
                    self.tab = Tab::Body;
                    self.body_sub_tab = BodySubTab::Scale;
                }
            } else {
                ui.add_space(4.0);
                ui.label(
                    RichText::new("No weigh-ins yet. Tap 'Scan Scale' above or log manually.")
                        .size(13.0)
                        .color(p.muted),
                );
                ui.add_space(6.0);
                if p.wabi_link_button(ui, "Open Body & Scale").clicked() {
                    self.tab = Tab::Body;
                    self.body_sub_tab = BodySubTab::Scale;
                }
            }
        });

        // 5. Top Insights
        let report = self.get_report(Period::Week);
        if !report.recommendations.is_empty() {
            p.section_header(ui, "Top Insights", Some("• Last 7 days"));
            for r in report.recommendations.iter().take(2) {
                p.recommendation_card(ui, r);
            }
            if p.wabi_link_button(
                ui,
                &format!(
                    "See all {} insights & report",
                    report.recommendations.len()
                ),
            )
            .clicked()
            {
                self.tab = Tab::Reports;
            }
        }
    }

    // -----------------------------------------------------------------------
    // Unified Body Tab (Scale S400 + Activity & Heart)
    // -----------------------------------------------------------------------

    fn ui_body(&mut self, ui: &mut Ui) {
        let p = self.pal();
        p.section_header(
            ui,
            "Body & Activity",
            Some(match self.body_sub_tab {
                BodySubTab::Scale => "• Xiaomi S400",
                BodySubTab::Activity => "• Google Fitbit Air",
            }),
        );

        p.segmented_control(
            ui,
            &[
                (BodySubTab::Scale, "Scale S400"),
                (BodySubTab::Activity, "Activity & Heart"),
            ],
            &mut self.body_sub_tab,
        );

        match self.body_sub_tab {
            BodySubTab::Scale => self.ui_body_scale(ui),
            BodySubTab::Activity => self.ui_body_activity(ui),
        }
    }

    fn ui_body_scale(&mut self, ui: &mut Ui) {
        let p = self.pal();
        let today = Local::now().date_naive();
        let profile = self.store.profile();
        let age = profile.age_on(today);

        // Live BLE card + Manual Weigh-in
        p.card(ui, |ui| {
            p.eyebrow(ui, "LIVE WEIGH-IN • BLE 0XFE95");
            ui.add_space(6.0);
            ui.horizontal_wrapped(|ui| {
                let scan_resp = if self.bridge.scanning {
                    p.wabi_button(ui, "Stop Scale Scan", BtnStyle::Danger)
                } else {
                    p.wabi_button(ui, "Start Scale Scan", BtnStyle::PrimaryRed)
                };
                if scan_resp.clicked() {
                    let next = !self.bridge.scanning;
                    self.bridge.set_ble_scanning(next);
                }

                if self.store.settings.bindkey.trim().len() != 32
                    && p.wabi_button(ui, "Set Bindkey", BtnStyle::Subtle)
                        .clicked()
                {
                    self.tab = Tab::Settings;
                }
            });

            if self.bridge.scanning {
                ui.add_space(4.0);
                p.hanko_badge(ui, "LISTENING — STEP ON BAREFOOT", p.red);
            }

            if self.store.settings.bindkey.trim().len() != 32 {
                ui.add_space(4.0);
                ui.add(
                    egui::Label::new(
                        RichText::new(
                            "Paste your 32-character BLE bindkey in Settings to decrypt live S400 broadcasts.",
                        )
                        .size(12.0)
                        .color(p.warn),
                    )
                    .wrap(),
                );
            } else if let Some((mac, rssi)) = &self.last_seen_mac {
                ui.add_space(4.0);
                ui.add(
                    egui::Label::new(
                        RichText::new(format!(
                            "Last S400 signal: {mac} ({rssi} dBm) • Decoded packets: {}",
                            self.assembler.packets_seen
                        ))
                        .size(12.0)
                        .color(p.muted),
                    )
                    .wrap(),
                );
            }

            ui.add_space(6.0);
            ui.collapsing("+ Log Manual Weigh-in", |ui| {
                ui.add_space(4.0);
                Palette::two_col_row(
                    ui,
                    |ui| {
                        ui.label(RichText::new("Weight (kg):").size(13.0));
                    },
                    |ui| {
                        ui.add(
                            egui::TextEdit::singleline(&mut self.manual_weight)
                                .hint_text("e.g. 75.0")
                                .desired_width(ui.available_width().min(130.0)),
                        );
                    },
                );
                ui.add_space(6.0);
                Palette::two_col_row(
                    ui,
                    |ui| {
                        ui.label(RichText::new("Impedance 50kHz (Ω):").size(13.0));
                    },
                    |ui| {
                        ui.add(
                            egui::TextEdit::singleline(&mut self.manual_impedance)
                                .hint_text("optional")
                                .desired_width(ui.available_width().min(130.0)),
                        );
                    },
                );
                ui.add_space(6.0);
                Palette::two_col_row(
                    ui,
                    |ui| {
                        ui.label(RichText::new("Body Fat (%):").size(13.0));
                    },
                    |ui| {
                        ui.add(
                            egui::TextEdit::singleline(&mut self.manual_body_fat)
                                .hint_text("optional")
                                .desired_width(ui.available_width().min(130.0)),
                        );
                    },
                );

                ui.add_space(6.0);
                ui.horizontal_wrapped(|ui| {
                    if p.wabi_button(ui, "Save Weigh-in", BtnStyle::PrimaryRed)
                        .clicked()
                    {
                        match self.manual_weight.trim().parse::<f32>() {
                            Ok(w) if (20.0..=250.0).contains(&w) => {
                                let imp = self.manual_impedance.trim().parse::<f32>().ok();
                                let bf = self.manual_body_fat.trim().parse::<f32>().ok();
                                self.store.add_measurement(ScaleMeasurement {
                                    time_ms: Local::now().timestamp_millis(),
                                    weight_kg: w,
                                    impedance_low: imp,
                                    impedance_high: None,
                                    heart_rate: None,
                                    profile_id: None,
                                    reported_body_fat: bf,
                                    source: MeasurementSource::Manual,
                                });
                                self.save_store();
                                self.set_status(
                                    StatusLevel::Success,
                                    format!("Saved manual weigh-in: {w:.1} kg."),
                                );
                            }
                            _ => {
                                self.set_status(
                                    StatusLevel::Warn,
                                    "Enter a valid weight between 20 and 250 kg.",
                                );
                            }
                        }
                    }

                    if p.wabi_button(ui, "Simulate S400", BtnStyle::Subtle)
                        .clicked()
                    {
                        let (mac, key) = self.bridge.simulate_s400_broadcast();
                        if self.store.settings.bindkey.trim().is_empty() {
                            self.store.settings.bindkey = key.to_string();
                            self.form_bindkey = key.to_string();
                        }
                        self.set_status(
                            StatusLevel::Info,
                            format!(
                                "Simulated S400 weigh-in from {mac} (69.9 kg, 543.2 Ω / 497.6 Ω)."
                            ),
                        );
                    }
                });
            });
        });

        if let Some(m) = self.store.latest_measurement().cloned() {
            let c = bodycomp::compute(&m, &profile, age);
            let prev = if self.store.scale.len() >= 2 {
                self.store.scale.get(self.store.scale.len() - 2)
            } else {
                None
            };
            p.section_header(ui, "Latest Composition", None);
            Self::ui_body_detail_card(p, ui, &m, prev, &c, &profile, age);
        }

        if !self.store.scale.is_empty() {
            let scale_copy: Vec<_> = self
                .store
                .scale
                .iter()
                .rev()
                .take(21)
                .cloned()
                .collect::<Vec<_>>()
                .into_iter()
                .rev()
                .collect();

            let plot_items: Vec<(ScaleMeasurement, BodyComposition)> = scale_copy
                .iter()
                .filter_map(|m| {
                    let c = bodycomp::compute(m, &profile, age);
                    if self.body_show_bf && c.body_fat_pct.is_none() {
                        None
                    } else {
                        Some((m.clone(), c))
                    }
                })
                .collect();

            p.card(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = Vec2::new(8.0, 4.0);
                    p.eyebrow(ui, "SCALE TREND");
                    if p.segmented_control(
                        ui,
                        &[(false, "Weight (kg)"), (true, "Body Fat (%)")],
                        &mut self.body_show_bf,
                    ) {
                        self.selected_body_idx = None;
                        ui.ctx().request_repaint();
                    }
                });

                if plot_items.is_empty() {
                    ui.add_space(4.0);
                    ui.add(
                        egui::Label::new(
                            RichText::new("No weigh-ins with body fat / impedance data yet.")
                                .size(13.0)
                                .color(p.muted),
                        )
                        .wrap(),
                    );
                } else {
                    ui.add_space(6.0);
                    let pts: Vec<(String, f64)> = plot_items
                        .iter()
                        .filter_map(|(m, c)| {
                            let y = if self.body_show_bf {
                                c.body_fat_pct? as f64
                            } else {
                                m.weight_kg as f64
                            };
                            Some((Self::fmt_compact_date(m.time_ms), y))
                        })
                        .collect();
                    let active_idx = p.wabi_trend_line_chart(
                        ui,
                        &pts,
                        1,
                        &mut self.selected_body_idx,
                    );
                    if let Some((m, c)) = plot_items.get(active_idx) {
                        let primary = format!(
                            "{:.1} kg{}",
                            m.weight_kg,
                            c.body_fat_pct
                                .map(|bf| format!(" • {bf:.1}% fat"))
                                .unwrap_or_default()
                        );
                        let details = format!(
                            "BMI {:.1} • Muscle {} • Visceral {} • Water {}",
                            c.bmi,
                            c.muscle_mass_kg
                                .map(|v| format!("{v:.1} kg"))
                                .unwrap_or_else(|| "–".into()),
                            c.visceral_fat
                                .map(|v| format!("Lv {v:.0}"))
                                .unwrap_or_else(|| "–".into()),
                            c.water_pct
                                .map(|v| format!("{v:.1}%"))
                                .unwrap_or_else(|| "–".into()),
                        );
                        ui.add_space(6.0);
                        p.chart_readout_bar(
                            ui,
                            &Self::fmt_short_time(m.time_ms),
                            &primary,
                            &details,
                        );
                    }
                }
            });

            p.section_header(ui, "Weigh-in Ledger", Some("• Last 20"));
            let mut to_delete = None;
            p.card(ui, |ui| {
                let entries: Vec<_> = self.store.scale.iter().rev().take(20).collect();
                for (idx, m) in entries.iter().enumerate() {
                    if idx > 0 {
                        ui.add_space(4.0);
                        ui.separator();
                        ui.add_space(4.0);
                    }
                    let c = bodycomp::compute(m, &profile, age);
                    let dt = Self::fmt_short_time(m.time_ms);
                    let (src_lbl, src_col) = match m.source {
                        MeasurementSource::ScaleBle => ("S400", p.red),
                        MeasurementSource::Manual => ("Manual", p.ink_mid),
                        MeasurementSource::HealthConnect => ("HC", p.muted),
                    };
                    let confirming = self.confirm_delete_scale_ts == Some(m.time_ms);
                    let row_w = ui.available_width();
                    let right_w = if confirming { 132.0 } else { 32.0 };
                    let left_w = (row_w - right_w - 6.0).max(120.0);

                    ui.horizontal_top(|ui| {
                        ui.spacing_mut().item_spacing.x = 6.0;
                        ui.allocate_ui_with_layout(
                            Vec2::new(left_w, 0.0),
                            Layout::top_down(Align::Min),
                            |ui| {
                                ui.set_max_width(left_w);
                                ui.horizontal_wrapped(|ui| {
                                    ui.spacing_mut().item_spacing = Vec2::new(6.0, 2.0);
                                    ui.label(
                                        RichText::new(format!("{:.1} kg", m.weight_kg))
                                            .size(16.5)
                                            .strong()
                                            .color(p.text),
                                    );
                                    if let Some(bf) = c.body_fat_pct {
                                        ui.label(
                                            RichText::new(format!("• {bf:.1}%"))
                                                .size(14.0)
                                                .strong()
                                                .color(p.red),
                                        );
                                    }
                                    p.hanko_badge(ui, src_lbl, src_col);
                                });
                                ui.label(RichText::new(dt).size(11.5).color(p.muted));
                                ui.add(
                                    egui::Label::new(
                                        RichText::new(format!(
                                            "BMI {:.1} • Muscle {} • Water {} • Visceral {} • HR {}",
                                            c.bmi,
                                            c.muscle_mass_kg
                                                .map(|v| format!("{v:.1} kg"))
                                                .unwrap_or_else(|| "–".into()),
                                            c.water_pct
                                                .map(|v| format!("{v:.1}%"))
                                                .unwrap_or_else(|| "–".into()),
                                            c.visceral_fat
                                                .map(|v| format!("Lv {v:.0}"))
                                                .unwrap_or_else(|| "–".into()),
                                            m.heart_rate
                                                .map(|v| format!("{v} bpm"))
                                                .unwrap_or_else(|| "–".into()),
                                        ))
                                        .size(11.5)
                                        .color(p.ink_mid),
                                    )
                                    .wrap(),
                                );
                            },
                        );
                        ui.allocate_ui_with_layout(
                            Vec2::new(right_w, 0.0),
                            Layout::right_to_left(Align::Center),
                            |ui| {
                                ui.set_max_width(right_w);
                                if confirming {
                                    if p.wabi_button(ui, "Delete", BtnStyle::Danger).clicked() {
                                        to_delete = Some(m.time_ms);
                                        self.confirm_delete_scale_ts = None;
                                    }
                                    if p.wabi_button(ui, "No", BtnStyle::Subtle).clicked() {
                                        self.confirm_delete_scale_ts = None;
                                    }
                                } else if p.delete_x_button(ui).clicked() {
                                    self.confirm_delete_scale_ts = Some(m.time_ms);
                                }
                            },
                        );
                    });
                }
            });
            if let Some(ts) = to_delete {
                self.store.remove_measurement(ts);
                self.save_store();
                self.set_status(StatusLevel::Info, "Deleted weigh-in.");
            }
        }
    }

    fn ui_body_detail_card(
        p: Palette,
        ui: &mut Ui,
        m: &ScaleMeasurement,
        prev: Option<&ScaleMeasurement>,
        c: &BodyComposition,
        profile: &UserProfile,
        age: u32,
    ) {
        let dt = Self::fmt_short_time(m.time_ms);
        let src_lbl = match m.source {
            MeasurementSource::ScaleBle => "Xiaomi S400 BLE",
            MeasurementSource::Manual => "Manual entry",
            MeasurementSource::HealthConnect => "Health Connect",
        };

        p.card(ui, |ui| {
            // Hero strip: Composition Donut (when BIA available) or clean Weight Hero
            if let (Some(muscle), Some(fat_mass), Some(bone)) =
                (c.muscle_mass_kg, c.fat_mass_kg, c.bone_mass_kg)
            {
                let donut_d = 104.0_f32;
                let full_w = ui.available_width();
                let right_w = (full_w - donut_d - 12.0).max(100.0);
                ui.horizontal_top(|ui| {
                    ui.spacing_mut().item_spacing.x = 12.0;
                    p.body_composition_donut(ui, muscle, fat_mass, bone, c.weight_kg, donut_d);
                    ui.allocate_ui_with_layout(
                        Vec2::new(right_w, 0.0),
                        Layout::top_down(Align::Min),
                        |ui| {
                            ui.set_width(right_w);
                            ui.set_max_width(right_w);
                            ui.horizontal_wrapped(|ui| {
                                ui.spacing_mut().item_spacing = Vec2::new(5.0, 4.0);
                                p.hanko_badge(ui, &dt, p.muted);
                                if let Some(pm) = prev {
                                    let diff = c.weight_kg - pm.weight_kg;
                                    let col = if diff.abs() < 0.2 { p.muted } else { p.red };
                                    p.hanko_badge(ui, &format!("{diff:+.1} kg"), col);
                                }
                            });
                            ui.add_space(4.0);
                            for (dot_col, lbl, val) in [
                                (p.text, "Muscle", format!("{muscle:.1} kg")),
                                (
                                    p.red,
                                    "Fat",
                                    format!(
                                        "{fat_mass:.1} kg ({:.1}%)",
                                        c.body_fat_pct.unwrap_or(0.0)
                                    ),
                                ),
                                (p.muted, "Bone", format!("{bone:.2} kg")),
                            ] {
                                ui.horizontal(|ui| {
                                    ui.spacing_mut().item_spacing.x = 5.0;
                                    let (dr, _) = ui.allocate_exact_size(
                                        Vec2::new(8.0, 14.0),
                                        Sense::hover(),
                                    );
                                    ui.painter().rect_filled(
                                        egui::Rect::from_center_size(
                                            dr.center(),
                                            Vec2::splat(7.0),
                                        ),
                                        Rounding::same(2.0),
                                        dot_col,
                                    );
                                    ui.label(RichText::new(lbl).size(11.5).color(p.muted));
                                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                        ui.label(
                                            RichText::new(val)
                                                .size(12.0)
                                                .strong()
                                                .color(p.text),
                                        );
                                    });
                                });
                            }
                            ui.add_space(2.0);
                            ui.add(
                                egui::Label::new(
                                    RichText::new(format!(
                                        "Ideal ~{:.1} kg • {src_lbl}",
                                        c.ideal_weight_kg
                                    ))
                                    .size(11.0)
                                    .color(p.muted),
                                )
                                .wrap(),
                            );
                        },
                    );
                });
            } else {
                Palette::two_col_row(
                    ui,
                    |ui| {
                        ui.label(
                            RichText::new(format!("{:.1} kg", c.weight_kg))
                                .font(FontId::proportional(28.0))
                                .strong()
                                .color(p.text),
                        );
                        ui.add(
                            egui::Label::new(
                                RichText::new(format!(
                                    "Ideal ~{:.1} kg • {src_lbl}",
                                    c.ideal_weight_kg
                                ))
                                .size(12.0)
                                .color(p.muted),
                            )
                            .wrap(),
                        );
                    },
                    |ui| {
                        ui.with_layout(Layout::top_down(Align::Max), |ui| {
                            p.hanko_badge(ui, &dt, p.muted);
                            if let Some(pm) = prev {
                                let diff = c.weight_kg - pm.weight_kg;
                                let col = if diff.abs() < 0.2 { p.muted } else { p.red };
                                ui.add_space(4.0);
                                p.hanko_badge(ui, &format!("{diff:+.1} kg vs prev"), col);
                            }
                        });
                    },
                );
            }

            ui.add_space(10.0);
            ui.separator();
            ui.add_space(6.0);

            // Precision Wabi-Sabi range rulers
            if let Some(bf) = c.body_fat_pct {
                let (lo, hi, obese) = bodycomp::body_fat_ranges(profile.sex, age);
                let r = bodycomp::rate_body_fat(bf, profile.sex, age);
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Body Fat").size(12.0).color(p.ink_mid));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.label(
                            RichText::new(format!("{bf:.1}% • {}", r.label()))
                                .size(12.0)
                                .strong()
                                .color(p.rating_color(r)),
                        );
                    });
                });
                let norm = Palette::piecewise_4zone_norm(bf, lo, hi, obese, 4.0, obese + 12.0);
                p.wabi_range_ruler(ui, Some(norm), ["Low", "Healthy", "High", "Obese"], 1);
                ui.add_space(6.0);
            }

            let bmi_r = bodycomp::rate_bmi(c.bmi);
            ui.horizontal(|ui| {
                ui.label(RichText::new("BMI").size(12.0).color(p.ink_mid));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.label(
                        RichText::new(format!("{:.1} • {}", c.bmi, bmi_r.label()))
                            .size(12.0)
                            .strong()
                            .color(p.rating_color(bmi_r)),
                    );
                });
            });
            let bmi_norm = Palette::piecewise_4zone_norm(c.bmi, 18.5, 25.0, 30.0, 14.0, 40.0);
            p.wabi_range_ruler(ui, Some(bmi_norm), ["<18.5", "18.5-25", "25-30", ">30"], 1);

            if let Some(vf) = c.visceral_fat {
                ui.add_space(6.0);
                let vr = bodycomp::rate_visceral(vf);
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Visceral Fat").size(12.0).color(p.ink_mid));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.label(
                            RichText::new(format!("Lv {vf:.0} • {}", vr.label()))
                                .size(12.0)
                                .strong()
                                .color(p.rating_color(vr)),
                        );
                    });
                });
                let vf_norm = Palette::piecewise_4zone_norm(vf, 5.0, 10.0, 15.0, 1.0, 25.0);
                p.wabi_range_ruler(ui, Some(vf_norm), ["1-4", "5-9", "10-14", "15+"], 1);
            }

            ui.add_space(8.0);
            ui.separator();
            ui.add_space(6.0);

            let water_val = c
                .water_pct
                .map(|v| format!("{v:.1}%"))
                .unwrap_or_else(|| "–".into());
            let bmr_val = c
                .bmr_kcal
                .map(|v| format!("{v:.0}"))
                .unwrap_or_else(|| "–".into());
            let meta_val = c
                .metabolic_age
                .map(|a| format!("{a:.0} yrs"))
                .unwrap_or_else(|| "–".into());
            p.hairline_three_col(
                ui,
                [
                    ("Water", &water_val, "hydration", p.text),
                    ("BMR", &bmr_val, "kcal/day", p.text),
                    ("Metab. Age", &meta_val, "estimate", p.red),
                ],
            );

            ui.add_space(8.0);
            let mut footer = format!(
                "Lean {} • Protein {} • Scale HR {}",
                c.lean_mass_kg
                    .map(|v| format!("{v:.1} kg"))
                    .unwrap_or_else(|| "–".into()),
                c.protein_pct
                    .map(|v| format!("{v:.1}%"))
                    .unwrap_or_else(|| "–".into()),
                m.heart_rate
                    .map(|h| format!("{h} bpm"))
                    .unwrap_or_else(|| "–".into()),
            );
            if let (Some(z1), Some(z2)) = (m.impedance_low, m.impedance_high) {
                footer.push_str(&format!(" • {z1:.0}/{z2:.0} Ω"));
            } else if let Some(z1) = m.impedance_low {
                footer.push_str(&format!(" • {z1:.0} Ω"));
            }
            ui.add(egui::Label::new(RichText::new(footer).size(11.5).color(p.muted)).wrap());
        });
    }

    fn ui_body_activity(&mut self, ui: &mut Ui) {
        let p = self.pal();

        if self.store.days.is_empty() {
            p.card(ui, |ui| {
                ui.label(
                    RichText::new("No daily Fitbit Air data synced yet. Tap Sync in the header.")
                        .color(p.muted),
                );
            });
            return;
        }

        let days: Vec<_> = self.store.days.values().cloned().collect();
        let steps_slice: Vec<_> = days
            .iter()
            .rev()
            .take(14)
            .cloned()
            .collect::<Vec<_>>()
            .into_iter()
            .rev()
            .collect();

        // 14-day KPI overview in calm hairline split (zero nested boxes)
        let step_vals: Vec<f64> = steps_slice
            .iter()
            .filter_map(|d| d.steps.filter(|&s| s > 0).map(|s| s as f64))
            .collect();
        let avg_steps = (!step_vals.is_empty())
            .then(|| step_vals.iter().sum::<f64>() / step_vals.len() as f64);
        let goal_days = step_vals.iter().filter(|&&s| s >= 10_000.0).count();
        let rhr_vals: Vec<f64> = steps_slice.iter().filter_map(|d| d.resting_hr).collect();
        let avg_rhr =
            (!rhr_vals.is_empty()).then(|| rhr_vals.iter().sum::<f64>() / rhr_vals.len() as f64);
        let hrv_vals: Vec<f64> = steps_slice.iter().filter_map(|d| d.hrv_rmssd).collect();
        let avg_hrv =
            (!hrv_vals.is_empty()).then(|| hrv_vals.iter().sum::<f64>() / hrv_vals.len() as f64);

        p.card(ui, |ui| {
            p.eyebrow(ui, "LAST 14 DAYS SUMMARY");
            ui.add_space(8.0);
            let s_val = avg_steps
                .map(|v| Self::fmt_thousands(v.round() as u64))
                .unwrap_or_else(|| "–".into());
            let g_val = format!("{goal_days} / {}", steps_slice.len());
            let r_val = avg_rhr
                .map(|v| format!("{v:.0} bpm"))
                .unwrap_or_else(|| "–".into());
            let h_val = avg_hrv
                .map(|v| format!("{v:.0} ms"))
                .unwrap_or_else(|| "–".into());

            p.hairline_v_split(
                ui,
                |ui| p.inline_stat(ui, "Avg Steps / Day", &s_val, None),
                |ui| p.inline_stat(ui, "10k Goal Days", &g_val, None),
            );
            ui.add_space(8.0);
            ui.separator();
            ui.add_space(8.0);
            p.hairline_v_split(
                ui,
                |ui| p.inline_stat(ui, "Avg Resting HR", &r_val, None),
                |ui| p.inline_stat(ui, "Avg HRV (RMSSD)", &h_val, None),
            );
        });

        // Custom Wabi-Sabi Daily Steps Chart (14d)
        p.card(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                p.eyebrow(ui, "DAILY STEPS • 14D");
                ui.label(
                    RichText::new("Touch or slide to inspect")
                        .size(11.0)
                        .color(p.muted),
                );
            });
            ui.add_space(4.0);
            p.legend_dots(
                ui,
                &[
                    (">=10k goal", p.text),
                    ("7.5k–10k", p.ink_mid),
                    ("<7.5k", p.track),
                ],
            );
            ui.add_space(4.0);

            let active_idx =
                p.wabi_steps_column_chart(ui, &steps_slice, &mut self.selected_steps_idx);
            if let Some(d) = steps_slice.get(active_idx) {
                let steps_str = format!(
                    "{} steps",
                    d.steps
                        .map(Self::fmt_thousands)
                        .unwrap_or_else(|| "0".into())
                );
                let details = format!(
                    "Distance {} • Active {} • Exercise {}{}",
                    d.distance_m
                        .map(|m| format!("{:.2} km", m / 1000.0))
                        .unwrap_or_else(|| "–".into()),
                    d.active_kcal
                        .map(|k| format!("{k:.0} kcal"))
                        .unwrap_or_else(|| "–".into()),
                    d.exercise_min
                        .map(|m| format!("{m:.0} min"))
                        .unwrap_or_else(|| "–".into()),
                    d.total_kcal
                        .map(|k| format!(" • Total {k:.0} kcal"))
                        .unwrap_or_default(),
                );
                ui.add_space(6.0);
                p.chart_readout_bar(ui, &Self::fmt_weekday_date(d.date), &steps_str, &details);
            }
        });

        // Custom Wabi-Sabi Heart & Recovery Chart (21d)
        let heart_slice: Vec<_> = days
            .iter()
            .filter(|d| {
                if self.heart_show_hrv {
                    d.hrv_rmssd.is_some()
                } else {
                    d.resting_hr.is_some()
                }
            })
            .rev()
            .take(21)
            .cloned()
            .collect::<Vec<_>>()
            .into_iter()
            .rev()
            .collect();

        p.card(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                p.eyebrow(ui, "HEART & RECOVERY • 21D");
                if p.segmented_control(
                    ui,
                    &[(false, "Resting HR"), (true, "HRV")],
                    &mut self.heart_show_hrv,
                ) {
                    self.selected_heart_idx = None;
                    ui.ctx().request_repaint();
                }
            });

            if heart_slice.is_empty() {
                ui.add_space(4.0);
                ui.label(
                    RichText::new(if self.heart_show_hrv {
                        "No HRV (RMSSD) records synced yet."
                    } else {
                        "No resting heart rate records synced yet."
                    })
                    .size(13.0)
                    .color(p.muted),
                );
            } else {
                ui.add_space(6.0);
                let pts: Vec<(String, f64)> = heart_slice
                    .iter()
                    .filter_map(|d| {
                        let v = if self.heart_show_hrv {
                            d.hrv_rmssd?
                        } else {
                            d.resting_hr?
                        };
                        Some((d.date.format("%d/%m").to_string(), v))
                    })
                    .collect();

                let active_idx =
                    p.wabi_trend_line_chart(ui, &pts, 0, &mut self.selected_heart_idx);
                if let Some(d) = heart_slice.get(active_idx) {
                    let primary = if self.heart_show_hrv {
                        d.hrv_rmssd
                            .map(|v| format!("HRV {v:.0} ms"))
                            .unwrap_or_else(|| "HRV –".into())
                    } else {
                        d.resting_hr
                            .map(|v| format!("RHR {v:.0} bpm"))
                            .unwrap_or_else(|| "RHR –".into())
                    };
                    let mut details = format!(
                        "RHR {} • HRV {}",
                        d.resting_hr
                            .map(|v| format!("{v:.0} bpm"))
                            .unwrap_or_else(|| "–".into()),
                        d.hrv_rmssd
                            .map(|v| format!("{v:.0} ms"))
                            .unwrap_or_else(|| "–".into()),
                    );
                    if let (Some(min_h), Some(max_h)) = (d.min_hr, d.max_hr) {
                        details.push_str(&format!(" • HR {min_h:.0}–{max_h:.0}"));
                    }
                    if let Some(spo2) = d.spo2_avg {
                        details.push_str(&format!(" • SpO2 {spo2:.1}%"));
                    }
                    ui.add_space(6.0);
                    p.chart_readout_bar(ui, &Self::fmt_weekday_date(d.date), &primary, &details);
                }
            }
        });

        p.section_header(ui, "Recent Days", Some("• Last 14 days"));
        p.card(ui, |ui| {
            let recent: Vec<_> = days.iter().rev().take(14).collect();
            for (idx, d) in recent.iter().enumerate() {
                if idx > 0 {
                    ui.add_space(4.0);
                    ui.separator();
                    ui.add_space(4.0);
                }
                let steps_col = match d.steps {
                    Some(s) if s >= 10_000 => p.red,
                    Some(s) if s >= 7_500 => p.text,
                    _ => p.muted,
                };
                ui.horizontal_wrapped(|ui| {
                    ui.label(
                        RichText::new(Self::fmt_weekday_date(d.date))
                            .size(14.5)
                            .strong()
                            .color(p.text),
                    );
                    p.hanko_badge(
                        ui,
                        &format!(
                            "{} steps",
                            d.steps
                                .map(Self::fmt_thousands)
                                .unwrap_or_else(|| "–".into())
                        ),
                        steps_col,
                    );
                });
                let mut line1 = format!(
                    "{} • Active {} • Ex {}",
                    d.distance_m
                        .map(|v| format!("{:.1} km", v / 1000.0))
                        .unwrap_or_else(|| "–".into()),
                    d.active_kcal
                        .map(|v| format!("{v:.0} kcal"))
                        .unwrap_or_else(|| "–".into()),
                    d.exercise_min
                        .map(|v| format!("{v:.0}m"))
                        .unwrap_or_else(|| "–".into()),
                );
                if let Some(tot) = d.total_kcal {
                    line1.push_str(&format!(" (Total {tot:.0})"));
                }
                ui.label(RichText::new(line1).size(12.0).color(p.muted));

                let mut line2 = format!(
                    "RHR {} • HRV {}",
                    d.resting_hr
                        .map(|v| format!("{v:.0} bpm"))
                        .unwrap_or_else(|| "–".into()),
                    d.hrv_rmssd
                        .map(|v| format!("{v:.0} ms"))
                        .unwrap_or_else(|| "–".into()),
                );
                if let Some(spo2) = d.spo2_avg {
                    line2.push_str(&format!(" • SpO2 {spo2:.1}%"));
                }
                if let Some(rr) = d.resp_rate {
                    line2.push_str(&format!(" • Resp {rr:.1}/m"));
                }
                ui.label(RichText::new(line2).size(12.0).color(p.ink_mid));
            }
        });
    }

    // -----------------------------------------------------------------------
    // Sleep Tab (Bespoke Stacked Architecture Chart + Summary)
    // -----------------------------------------------------------------------

    fn ui_sleep(&mut self, ui: &mut Ui) {
        let p = self.pal();
        p.section_header(ui, "Sleep & Recovery", Some("• Google Fitbit Air"));

        if self.store.sleep.is_empty() {
            p.card(ui, |ui| {
                ui.label(RichText::new("No sleep sessions synced yet.").color(p.muted));
            });
            return;
        }

        let window = self.sleep_days_window;
        let chart_nights: Vec<_> = self
            .store
            .sleep
            .iter()
            .rev()
            .take(window)
            .cloned()
            .collect::<Vec<_>>()
            .into_iter()
            .rev()
            .collect();

        // Bespoke Stacked Architecture Card
        p.card(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                p.eyebrow(ui, "SLEEP ARCHITECTURE");
                if p.segmented_control(
                    ui,
                    &[(7usize, "7 nights"), (14usize, "14 nights")],
                    &mut self.sleep_days_window,
                ) {
                    self.selected_sleep_idx = None;
                    ui.ctx().request_repaint();
                }
            });
            ui.add_space(4.0);
            p.legend_dots(
                ui,
                &[
                    ("Deep", p.sleep_deep),
                    ("REM", p.sleep_rem),
                    ("Light", p.sleep_light),
                ],
            );
            ui.add_space(4.0);

            let active_idx = p.wabi_sleep_stacked_chart(
                ui,
                &chart_nights,
                &mut self.selected_sleep_idx,
            );
            if let Some(s) = chart_nights.get(active_idx) {
                let b = s.breakdown();
                let eff = if b.in_bed_min > 1.0 {
                    (b.asleep_min / b.in_bed_min * 100.0).min(100.0)
                } else {
                    100.0
                };
                let primary = format!("{} asleep", reports::fmt_hours(b.asleep_min));
                let details = format!(
                    "Bed {} • Eff {:.0}% • Deep {:.0}m • REM {:.0}m • Light {:.0}m • Awake {:.0}m",
                    reports::fmt_clock(s.bedtime_min as f64),
                    eff,
                    b.deep_min,
                    b.rem_min,
                    b.light_min,
                    b.awake_min,
                );
                ui.add_space(6.0);
                p.chart_readout_bar(ui, &Self::fmt_weekday_date(s.date), &primary, &details);
            }
        });

        // 14-night hairline summary card
        let recent14: Vec<_> = self
            .store
            .sleep
            .iter()
            .rev()
            .take(14)
            .cloned()
            .collect();
        let asleep_mins: Vec<f64> = recent14.iter().map(|s| s.breakdown().asleep_min).collect();
        let avg_asleep = (!asleep_mins.is_empty())
            .then(|| asleep_mins.iter().sum::<f64>() / asleep_mins.len() as f64);
        let target_nights = asleep_mins
            .iter()
            .filter(|&&m| (420.0..=540.0).contains(&m))
            .count();
        let effs: Vec<f64> = recent14
            .iter()
            .filter_map(|s| {
                let b = s.breakdown();
                (b.in_bed_min > 1.0).then_some((b.asleep_min / b.in_bed_min * 100.0).min(100.0))
            })
            .collect();
        let avg_eff = (!effs.is_empty()).then(|| effs.iter().sum::<f64>() / effs.len() as f64);
        let bed_mins: Vec<f64> = recent14
            .iter()
            .map(|s| {
                let mut m = s.bedtime_min.rem_euclid(1440) as f64;
                if m < 720.0 {
                    m += 1440.0;
                }
                m
            })
            .collect();
        let avg_bed =
            (!bed_mins.is_empty()).then(|| bed_mins.iter().sum::<f64>() / bed_mins.len() as f64);

        p.card(ui, |ui| {
            p.eyebrow(ui, "LAST 14 NIGHTS SUMMARY");
            ui.add_space(8.0);
            let a_val = avg_asleep
                .map(reports::fmt_hours)
                .unwrap_or_else(|| "–".into());
            let t_val = format!("{target_nights} / {}", recent14.len());
            let b_val = avg_bed
                .map(reports::fmt_clock)
                .unwrap_or_else(|| "–".into());
            let e_val = avg_eff
                .map(|v| format!("{v:.0}%"))
                .unwrap_or_else(|| "–".into());

            p.hairline_v_split(
                ui,
                |ui| p.inline_stat(ui, "Avg Asleep", &a_val, None),
                |ui| p.inline_stat(ui, "7–9h Target Nights", &t_val, None),
            );
            ui.add_space(8.0);
            ui.separator();
            ui.add_space(8.0);
            p.hairline_v_split(
                ui,
                |ui| p.inline_stat(ui, "Avg Bedtime", &b_val, None),
                |ui| p.inline_stat(ui, "Avg Efficiency", &e_val, None),
            );
        });

        p.section_header(ui, "Recent Nights", Some("• Last 14 nights"));
        for s in self.store.sleep.iter().rev().take(14) {
            let b = s.breakdown();
            let eff = if b.in_bed_min > 1.0 {
                (b.asleep_min / b.in_bed_min * 100.0).min(100.0)
            } else {
                100.0
            };
            let hrs = b.asleep_min / 60.0;
            let dur_col = if (7.0..=9.0).contains(&hrs) {
                p.text
            } else if hrs >= 6.0 {
                p.warn
            } else {
                p.red
            };

            p.card(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.label(
                        RichText::new(Self::fmt_weekday_date(s.date))
                            .size(14.5)
                            .strong(),
                    );
                    p.hanko_badge(ui, &reports::fmt_hours(b.asleep_min), dur_col);
                    p.hanko_badge(ui, &format!("{eff:.0}% eff."), p.muted);
                });
                ui.label(
                    RichText::new(format!(
                        "Bedtime {} • Total in bed {}",
                        reports::fmt_clock(s.bedtime_min as f64),
                        reports::fmt_hours(b.in_bed_min)
                    ))
                    .size(12.0)
                    .color(p.muted),
                );
                ui.add_space(6.0);
                p.sleep_stage_bar(ui, &b);
            });
        }
    }

    // -----------------------------------------------------------------------
    // Reports Tab
    // -----------------------------------------------------------------------

    fn get_report(&mut self, period: Period) -> Report {
        let today = Local::now().date_naive();
        if let Some((p, d, r)) = &self.cached_report {
            if *p == period && *d == today {
                return r.clone();
            }
        }
        let r = reports::build_report(&self.store, period, today);
        self.cached_report = Some((period, today, r.clone()));
        r
    }

    fn ui_reports(&mut self, ui: &mut Ui) {
        let p = self.pal();
        p.section_header(ui, "Reports & Insights", None);

        let report = self.get_report(self.report_period);
        p.card(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(8.0, 6.0);
                p.segmented_control(
                    ui,
                    &[
                        (Period::Week, "7d"),
                        (Period::Month, "30d"),
                        (Period::Quarter, "90d"),
                    ],
                    &mut self.report_period,
                );
                if p.wabi_button(ui, "Copy", BtnStyle::Subtle).clicked() {
                    let txt = report.to_text();
                    ui.output_mut(|o| o.copied_text = txt.clone());
                    self.bridge.copy_to_system(txt);
                    self.set_status(StatusLevel::Success, "Copied report to clipboard.");
                }
            });
            ui.add_space(4.0);
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(6.0, 4.0);
                ui.label(
                    RichText::new(format!("Period: {}", report.start))
                        .size(12.0)
                        .color(p.muted),
                );
                let (arrow_rect, _) =
                    ui.allocate_exact_size(Vec2::new(14.0, 14.0), Sense::hover());
                Palette::paint_arrow_right(ui.painter(), arrow_rect.center(), p.red);
                ui.label(
                    RichText::new(report.end.to_string())
                        .size(12.0)
                        .color(p.muted),
                );
            });
        });

        let report = self.get_report(self.report_period);
        for n in &report.notes {
            p.accent_card(ui, p.warn, |ui| {
                ui.add(egui::Label::new(RichText::new(n).size(12.0).color(p.warn)).wrap());
            });
        }

        p.section_header(
            ui,
            "Recommendations",
            Some(&format!("• {} insights", report.recommendations.len())),
        );
        for r in &report.recommendations {
            p.recommendation_card(ui, r);
        }

        p.section_header(ui, "Summary Numbers", None);
        for sec in &report.sections {
            p.card(ui, |ui| {
                p.eyebrow(ui, &sec.title.to_uppercase());
                ui.add_space(4.0);
                for (idx, st) in sec.stats.iter().enumerate() {
                    if idx > 0 {
                        ui.separator();
                    }
                    let row_w = ui.available_width();
                    let left_w = (row_w * 0.46).floor().max(110.0);
                    let right_w = (row_w - left_w - 8.0).max(80.0);
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 8.0;
                        ui.allocate_ui_with_layout(
                            Vec2::new(left_w, 0.0),
                            Layout::top_down(Align::Min),
                            |ui| {
                                ui.set_max_width(left_w);
                                ui.add(
                                    egui::Label::new(
                                        RichText::new(&st.label).size(12.5).color(p.muted),
                                    )
                                    .wrap(),
                                );
                            },
                        );
                        ui.allocate_ui_with_layout(
                            Vec2::new(right_w, 0.0),
                            Layout::top_down(Align::Min),
                            |ui| {
                                ui.set_max_width(right_w);
                                ui.horizontal_wrapped(|ui| {
                                    ui.spacing_mut().item_spacing = Vec2::new(6.0, 2.0);
                                    ui.label(
                                        RichText::new(&st.value)
                                            .size(13.5)
                                            .strong()
                                            .color(p.text),
                                    );
                                    if let Some(chg) = &st.change {
                                        let chg_col = if chg.starts_with('+') {
                                            p.text
                                        } else if chg.starts_with('-') {
                                            p.red
                                        } else {
                                            p.muted
                                        };
                                        p.hanko_badge(ui, chg, chg_col);
                                    }
                                });
                            },
                        );
                    });
                }
            });
        }

        ui.add_space(4.0);
        ui.add(
            egui::Label::new(RichText::new(reports::DISCLAIMER).size(11.5).color(p.muted)).wrap(),
        );
    }

    // -----------------------------------------------------------------------
    // Settings Tab
    // -----------------------------------------------------------------------

    fn ui_settings(&mut self, ctx: &egui::Context, ui: &mut Ui) {
        let p = self.pal();
        p.section_header(ui, "Settings & Connections", None);

        // 1. Connections & Sync Range
        p.card(ui, |ui| {
            p.eyebrow(ui, "PERMISSIONS & SYNC");
            ui.add_space(6.0);

            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(8.0, 4.0);
                ui.label(RichText::new("Health Connect (Fitbit Air)").size(13.0));
                let (lbl, col) = if !self.hc_available {
                    ("Unavailable", p.red)
                } else if self.health_granted {
                    ("Granted", p.text)
                } else {
                    ("Not Granted", p.warn)
                };
                p.hanko_badge(ui, lbl, col);
            });

            ui.add_space(4.0);
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(8.0, 4.0);
                ui.label(RichText::new("Bluetooth LE (Xiaomi S400)").size(13.0));
                let (lbl, col) = if self.ble_granted {
                    ("Granted", p.text)
                } else {
                    ("Not Granted", p.warn)
                };
                p.hanko_badge(ui, lbl, col);
            });

            ui.add_space(6.0);
            ui.horizontal_wrapped(|ui| {
                if p.wabi_button(ui, "Manage Permissions", BtnStyle::PrimaryRed)
                    .clicked()
                {
                    self.bridge.request_permissions();
                    self.bridge.check_permissions();
                }
                if p.wabi_button(ui, "Refresh", BtnStyle::Subtle).clicked() {
                    self.bridge.check_permissions();
                }
            });

            ui.add_space(6.0);
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(8.0, 4.0);
                ui.label(RichText::new("Sync window:").size(13.0).color(p.muted));
                if p.segmented_control(
                    ui,
                    &[(30, "30d"), (90, "90d"), (365, "365d")],
                    &mut self.sync_days_back,
                ) {
                    self.store.settings.sync_days_back = self.sync_days_back;
                    self.save_store();
                }
            });
        });

        // 2. Personal Profile
        p.card(ui, |ui| {
            p.eyebrow(ui, "PERSONAL PROFILE • FOR BIA FORMULAS");
            ui.add_space(6.0);
            Palette::two_col_row(
                ui,
                |ui| {
                    ui.label("Height (cm):");
                },
                |ui| {
                    ui.add(
                        egui::TextEdit::singleline(&mut self.form_height_cm)
                            .desired_width(ui.available_width().min(120.0)),
                    );
                },
            );
            ui.add_space(8.0);
            Palette::two_col_row(
                ui,
                |ui| {
                    ui.label("Birth Year:");
                },
                |ui| {
                    ui.add(
                        egui::TextEdit::singleline(&mut self.form_birth_year)
                            .desired_width(ui.available_width().min(120.0)),
                    );
                },
            );
            ui.add_space(8.0);
            Palette::two_col_row(
                ui,
                |ui| {
                    ui.label("Biological Sex:");
                },
                |ui| {
                    p.segmented_control(
                        ui,
                        &[(Sex::Male, "Male"), (Sex::Female, "Female")],
                        &mut self.form_sex,
                    );
                },
            );
            ui.add_space(8.0);
            Palette::two_col_row(
                ui,
                |ui| {
                    ui.add(egui::Label::new("Scale Slot (optional):").wrap());
                },
                |ui| {
                    ui.add(
                        egui::TextEdit::singleline(&mut self.form_profile_slot)
                            .hint_text("1–8 or empty")
                            .desired_width(ui.available_width().min(120.0)),
                    );
                },
            );
        });

        // 3. Xiaomi S400 Scale Key
        p.card(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(8.0, 4.0);
                p.eyebrow(ui, "XIAOMI S400 BLE BINDKEY");
                let trimmed = self.form_bindkey.trim();
                let len = trimmed.len();
                let valid_hex = len == 32 && trimmed.chars().all(|c| c.is_ascii_hexdigit());
                let (lbl, col) = if valid_hex {
                    ("32/32 valid".to_string(), p.text)
                } else {
                    (format!("{len}/32 hex"), p.warn)
                };
                p.hanko_badge(ui, &lbl, col);
            });
            ui.add(
                egui::Label::new(
                    RichText::new(
                        "Copy your 32-character S400 BLE bindkey onto your clipboard, then tap 'Paste Key':",
                    )
                    .size(12.0)
                    .color(p.muted),
                )
                .wrap(),
            );
            ui.add_space(4.0);

            ui.horizontal_wrapped(|ui| {
                if p.wabi_button(ui, "Paste Key", BtnStyle::PrimaryRed)
                    .clicked()
                {
                    self.bridge.paste_from_system(ClipboardTarget::Bindkey);
                }
                if p.wabi_button(ui, "Clear", BtnStyle::Subtle).clicked() {
                    self.form_bindkey.clear();
                }
            });
            let key_w = ui.available_width().max(120.0);
            ui.add(
                egui::TextEdit::singleline(&mut self.form_bindkey)
                    .hint_text("e.g. 0728974d657a4b60964c1b1677f35f7c")
                    .desired_width(key_w),
            );

            ui.add_space(6.0);
            ui.add(
                egui::Label::new(
                    RichText::new(
                        "Scale MAC Address (optional — auto-detected on first weigh-in):",
                    )
                    .size(12.0)
                    .color(p.muted),
                )
                .wrap(),
            );
            ui.horizontal_wrapped(|ui| {
                if p.wabi_button(ui, "Paste MAC", BtnStyle::Subtle).clicked() {
                    self.bridge.paste_from_system(ClipboardTarget::ScaleMac);
                }
                if p.wabi_button(ui, "Clear", BtnStyle::Subtle).clicked() {
                    self.form_scale_mac.clear();
                }
            });
            let mac_w = ui.available_width().max(120.0);
            ui.add(
                egui::TextEdit::singleline(&mut self.form_scale_mac)
                    .hint_text("AA:BB:CC:DD:EE:FF")
                    .desired_width(mac_w),
            );

            ui.add_space(10.0);
            if p.wabi_button(ui, "Save Profile & Scale Settings", BtnStyle::InkSolid)
                .clicked()
            {
                let height = self
                    .form_height_cm
                    .trim()
                    .parse::<f32>()
                    .unwrap_or(175.0)
                    .clamp(100.0, 240.0);
                let birth_year = self
                    .form_birth_year
                    .trim()
                    .parse::<i32>()
                    .unwrap_or(1990)
                    .clamp(1910, 2025);
                self.store.profile = Some(UserProfile {
                    height_cm: height,
                    birth_year,
                    sex: self.form_sex,
                });
                self.store.settings.bindkey = self.form_bindkey.trim().to_string();
                self.store.settings.scale_mac = if self.form_scale_mac.trim().is_empty() {
                    None
                } else {
                    Some(self.form_scale_mac.trim().to_string())
                };
                self.store.settings.scale_profile_id =
                    self.form_profile_slot.trim().parse::<u8>().ok();
                self.save_store();
                self.set_status(StatusLevel::Success, "Profile & scale settings saved.");
            }
        });

        // 4. Appearance & Data
        p.card(ui, |ui| {
            p.eyebrow(ui, "APPEARANCE & LOCAL DATA");
            ui.add_space(6.0);

            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new("Theme:").size(13.0).color(p.muted));
                if p.segmented_control(
                    ui,
                    &[(true, "Sumi (Dark)"), (false, "Washi (Light)")],
                    &mut self.dark_mode,
                ) {
                    self.store.settings.dark_mode = self.dark_mode;
                    self.apply_theme(ctx);
                    self.save_store();
                }
            });

            ui.add_space(6.0);
            ui.horizontal_wrapped(|ui| {
                if p.wabi_button(ui, "Export JSON", BtnStyle::InkSolid)
                    .clicked()
                {
                    let now = Local::now();
                    let filename = format!("health_hub_export_{}.json", now.format("%Y-%m-%d"));
                    match self
                        .store
                        .export_sanitized_json(platform::APP_VERSION, now.timestamp_millis())
                    {
                        Ok(json) => self.bridge.export_json(filename, json),
                        Err(e) => self.set_status(StatusLevel::Error, format!("Export failed: {e}")),
                    }
                }

                if p.wabi_button(ui, "Load Demo Data", BtnStyle::Subtle)
                    .clicked()
                {
                    platform::populate_demo_data(&mut self.store);
                    self.save_store();
                    self.set_status(StatusLevel::Success, "Loaded 35 days of demo data.");
                }

                if self.confirm_clear_data {
                    if p.wabi_button(ui, "Confirm Clear All", BtnStyle::Danger)
                        .clicked()
                    {
                        self.store.days.clear();
                        self.store.sleep.clear();
                        self.store.scale.clear();
                        self.store.last_sync_ms = None;
                        self.confirm_clear_data = false;
                        self.save_store();
                        self.set_status(StatusLevel::Warn, "Cleared all stored health data.");
                    }
                    if p.wabi_button(ui, "Cancel", BtnStyle::Subtle).clicked() {
                        self.confirm_clear_data = false;
                    }
                } else if p.wabi_button(ui, "Clear All Data", BtnStyle::Danger)
                    .clicked()
                {
                    self.confirm_clear_data = true;
                }
            });

            ui.add_space(4.0);
            ui.add(
                egui::Label::new(
                    RichText::new(
                        "100% local health storage (health_hub_store.json) • JSON exports exclude your Xiaomi BLE bindkey and scale MAC address • Network access occurs only when you manually tap Check for Updates.",
                    )
                    .size(11.5)
                    .color(p.muted),
                )
                .wrap(),
            );
        });

        // 5. App & GitHub Releases Update Checker
        p.card(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(8.0, 4.0);
                p.eyebrow(ui, "APP & UPDATES");
                let (badge_txt, badge_col) = if self.update_checking {
                    ("Checking…".to_string(), p.ink_mid)
                } else {
                    match &self.update_result {
                        Some(Ok(UpdateCheckOutcome::UpdateAvailable { release, .. })) => {
                            (format!("v{} available", release.version), p.red)
                        }
                        Some(Ok(UpdateCheckOutcome::UpToDate { .. })) => {
                            ("Up to date".to_string(), p.text)
                        }
                        Some(Ok(UpdateCheckOutcome::NoReleasesYet { .. })) => {
                            ("No releases yet".to_string(), p.muted)
                        }
                        Some(Err(_)) => ("Check failed".to_string(), p.warn),
                        None => ("GitHub Releases".to_string(), p.muted),
                    }
                };
                p.hanko_badge(ui, &badge_txt, badge_col);
            });

            ui.add_space(4.0);
            ui.label(
                RichText::new(format!("Health Hub v{}", platform::APP_VERSION))
                    .size(15.0)
                    .strong()
                    .color(p.text),
            );
            ui.add(
                egui::Label::new(
                    RichText::new("Checks GitHub Releases (carlesaguilarr/Health-hub) on demand.")
                        .size(11.5)
                        .color(p.muted),
                )
                .wrap(),
            );

            ui.add_space(6.0);
            ui.horizontal_wrapped(|ui| {
                let check_lbl = if self.update_checking {
                    "Checking…"
                } else {
                    "Check for Updates"
                };
                if p.wabi_button(ui, check_lbl, BtnStyle::Subtle).clicked()
                    && !self.update_checking
                {
                    self.update_checking = true;
                    self.set_status(StatusLevel::Info, "Checking GitHub for updates…");
                    self.bridge.check_for_updates();
                }

                if p.wabi_button(ui, "Releases", BtnStyle::Subtle).clicked() {
                    self.bridge
                        .open_url(platform::GITHUB_RELEASES_URL.to_string());
                }
            });

            match &self.update_result {
                Some(Ok(UpdateCheckOutcome::UpdateAvailable { release, .. })) => {
                    ui.add_space(6.0);
                    ui.separator();
                    ui.add_space(4.0);
                    let title = if release.name.trim().is_empty() {
                        format!("Release {}", release.tag_name)
                    } else {
                        release.name.clone()
                    };
                    ui.add(
                        egui::Label::new(RichText::new(title).size(13.5).strong().color(p.text))
                            .wrap(),
                    );
                    if !release.body.trim().is_empty() {
                        let preview: String = release
                            .body
                            .lines()
                            .take(3)
                            .collect::<Vec<_>>()
                            .join(" ");
                        let truncated: String = preview.chars().take(200).collect();
                        ui.add(
                            egui::Label::new(
                                RichText::new(truncated).size(12.0).color(p.ink_mid),
                            )
                            .wrap(),
                        );
                    }
                    ui.add_space(6.0);
                    ui.horizontal_wrapped(|ui| {
                        if let Some(apk_url) = &release.apk_download_url {
                            if p.wabi_button(ui, "Download APK", BtnStyle::PrimaryRed)
                                .clicked()
                            {
                                self.bridge.open_url(apk_url.clone());
                            }
                        }
                        if p.wabi_button(ui, "View Release", BtnStyle::Subtle)
                            .clicked()
                        {
                            self.bridge.open_url(release.html_url.clone());
                        }
                    });
                }
                Some(Ok(UpdateCheckOutcome::UpToDate { latest, .. })) => {
                    ui.add_space(4.0);
                    ui.add(
                        egui::Label::new(
                            RichText::new(format!("Latest published release is v{latest}."))
                                .size(12.0)
                                .color(p.ink_mid),
                        )
                        .wrap(),
                    );
                }
                Some(Ok(UpdateCheckOutcome::NoReleasesYet { .. })) => {
                    ui.add_space(4.0);
                    ui.add(
                        egui::Label::new(
                            RichText::new("No published releases found on GitHub yet.")
                                .size(12.0)
                                .color(p.muted),
                        )
                        .wrap(),
                    );
                }
                Some(Err(err)) => {
                    ui.add_space(4.0);
                    ui.add(
                        egui::Label::new(
                            RichText::new(format!("Last check error: {err}"))
                                .size(12.0)
                                .color(p.warn),
                        )
                        .wrap(),
                    );
                }
                None => {}
            }
        });
    }

    // -----------------------------------------------------------------------
    // Formatting Helpers
    // -----------------------------------------------------------------------

    fn fmt_thousands(n: u64) -> String {
        let s = n.to_string();
        let mut out = String::new();
        for (i, ch) in s.chars().rev().enumerate() {
            if i > 0 && i % 3 == 0 {
                out.push(',');
            }
            out.push(ch);
        }
        out.chars().rev().collect()
    }

    fn fmt_friendly_date(date: NaiveDate, today: NaiveDate) -> String {
        if date == today {
            format!("Today • {date}")
        } else if date == today - Duration::days(1) {
            format!("Yesterday • {date}")
        } else {
            Self::fmt_weekday_date(date)
        }
    }

    fn fmt_weekday_date(date: NaiveDate) -> String {
        let wd = match date.weekday() {
            chrono::Weekday::Mon => "Mon",
            chrono::Weekday::Tue => "Tue",
            chrono::Weekday::Wed => "Wed",
            chrono::Weekday::Thu => "Thu",
            chrono::Weekday::Fri => "Fri",
            chrono::Weekday::Sat => "Sat",
            chrono::Weekday::Sun => "Sun",
        };
        format!("{wd}, {date}")
    }

    fn fmt_compact_date(time_ms: i64) -> String {
        DateTime::from_timestamp_millis(time_ms)
            .map(|d| d.with_timezone(&Local).format("%d/%m").to_string())
            .unwrap_or_else(|| "–".into())
    }

    fn fmt_short_time(time_ms: i64) -> String {
        let today = Local::now().date_naive();
        DateTime::from_timestamp_millis(time_ms)
            .map(|d| {
                let ld = d.with_timezone(&Local);
                let date = ld.date_naive();
                let hhmm = ld.format("%H:%M");
                if date == today {
                    format!("Today {hhmm}")
                } else if date == today - Duration::days(1) {
                    format!("Yesterday {hhmm}")
                } else {
                    ld.format("%Y-%m-%d %H:%M").to_string()
                }
            })
            .unwrap_or_else(|| "–".into())
    }
}

impl HealthHubApp {
    fn render_frame(&mut self, ctx: &egui::Context) {
        if ctx.input(|i| {
            i.events
                .iter()
                .any(|e| matches!(e, egui::Event::WindowFocused(true)))
        }) {
            self.bridge.check_permissions();
            self.reload_store_if_externally_updated();
        }
        self.process_events();
        if self.bridge.scanning || self.update_checking {
            ctx.request_repaint_after(StdDuration::from_millis(400));
        }

        let p = self.pal();

        egui::TopBottomPanel::top("top_header")
            .frame(
                Frame::default()
                    .fill(p.surface)
                    .stroke(Stroke::NONE)
                    .inner_margin(Margin {
                        left: 16.0,
                        right: 16.0,
                        top: self.safe_top,
                        bottom: 10.0,
                    }),
            )
            .show(ctx, |ui| {
                self.ui_header(ui);
            });

        egui::TopBottomPanel::bottom("bottom_nav")
            .frame(
                Frame::default()
                    .fill(p.surface)
                    .stroke(Stroke::NONE)
                    .inner_margin(Margin {
                        left: 8.0,
                        right: 8.0,
                        top: 4.0,
                        bottom: self.safe_bottom,
                    }),
            )
            .show(ctx, |ui| {
                self.ui_bottom_nav(ui);
            });

        egui::CentralPanel::default()
            .frame(
                Frame::default()
                    .fill(p.bg)
                    .inner_margin(Margin::symmetric(12.0, 10.0)),
            )
            .show(ctx, |ui| {
                egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        let content_w = ui.available_width();
                        ui.allocate_ui_with_layout(
                            Vec2::new(content_w, 0.0),
                            Layout::top_down(Align::Min),
                            |ui| {
                                ui.set_width(content_w);
                                ui.set_max_width(content_w);
                                self.ui_status_banner(ui);
                                match self.tab {
                                    Tab::Today => self.ui_today(ui),
                                    Tab::Body => self.ui_body(ui),
                                    Tab::Sleep => self.ui_sleep(ui),
                                    Tab::Reports => self.ui_reports(ui),
                                    Tab::Settings => self.ui_settings(ctx, ui),
                                }
                                ui.add_space(16.0);
                            },
                        );
                    });
            });
    }
}

impl eframe::App for HealthHubApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.render_frame(ctx);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn assert_views_fit_s25_ultra(
        ctx: &egui::Context,
        raw: &egui::RawInput,
        app: &mut HealthHubApp,
        label: &str,
    ) {
        let views = [
            (Tab::Today, BodySubTab::Scale, "Today"),
            (Tab::Body, BodySubTab::Scale, "BodyScale"),
            (Tab::Body, BodySubTab::Activity, "BodyActivity"),
            (Tab::Sleep, BodySubTab::Scale, "Sleep"),
            (Tab::Reports, BodySubTab::Scale, "Reports"),
            (Tab::Settings, BodySubTab::Scale, "Settings"),
        ];
        let mut failed_views = Vec::new();
        for (tab, sub, name) in views {
            app.tab = tab;
            app.body_sub_tab = sub;
            let _ = ctx.run(raw.clone(), |c| app.render_frame(c));
            let out = ctx.run(raw.clone(), |c| app.render_frame(c));
            let mut max_content_x = 0.0_f32;
            let mut min_content_x = 411.4_f32;
            let mut overflows = 0usize;
            for cs in &out.shapes {
                let bb = cs.shape.visual_bounding_rect();
                let is_panel_seam =
                    bb.height() <= 1.2 && bb.min.x >= -0.6 && bb.max.x <= 412.0;
                if is_panel_seam {
                    continue;
                }
                if bb.max.x > max_content_x {
                    max_content_x = bb.max.x;
                }
                if bb.min.x < min_content_x {
                    min_content_x = bb.min.x;
                }
                if bb.max.x > 411.4 || bb.min.x < 0.0 {
                    overflows += 1;
                    if overflows <= 10 {
                        println!(
                            "  [{label} {name}] OVERFLOW bb=({:.1}..{:.1}, {:.1}..{:.1}) clip=({:.1}..{:.1})",
                            bb.min.x, bb.max.x, bb.min.y, bb.max.y, cs.clip_rect.min.x, cs.clip_rect.max.x
                        );
                    }
                }
            }
            println!(
                "[{label}] VIEW {name}: shapes={}, min_x={min_content_x:.1}, max_x={max_content_x:.1}, overflows={overflows}",
                out.shapes.len()
            );
            if overflows > 0 || max_content_x > 411.4 {
                failed_views.push(format!("{name}(max_x={max_content_x:.1}, overflows={overflows})"));
            }
        }
        assert!(
            failed_views.is_empty(),
            "[{label}] Overflowed S25 Ultra screen (411.4dp): {}",
            failed_views.join(", ")
        );
    }

    #[test]
    fn diagnose_s25_ultra_layout_and_glyphs() {
        assert!(
            !include_str!("app.rs").contains('\u{2713}'),
            "app.rs must not contain U+2713 checkmark glyph (missing in Ubuntu-Light)"
        );

        let ctx = egui::Context::default();
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(411.4, 891.4));
        let mut raw = egui::RawInput {
            screen_rect: Some(screen),
            ..Default::default()
        };
        raw.viewports
            .entry(egui::ViewportId::ROOT)
            .or_default()
            .native_pixels_per_point = Some(3.5);

        let _ = ctx.run(raw.clone(), |_| {});

        for c in ['≥', '•', '–', '—', '…', 'Ω', '±', '°'] {
            let has = ctx.fonts(|f| f.has_glyph(&FontId::proportional(14.0), c));
            assert!(has, "Bundled font missing glyph '{c}' (U+{:04X})", c as u32);
        }

        // 1. Populated store (demo data) + delete-confirm state + dark mode
        let mut store = Store::in_memory();
        platform::populate_demo_data(&mut store);
        let latest_scale_ts = store.latest_measurement().map(|m| m.time_ms);
        let bridge = PlatformBridge::new();
        let mut app = HealthHubApp {
            form_height_cm: "175".into(),
            form_birth_year: "1990".into(),
            form_sex: Sex::Male,
            form_bindkey: "0728974d657a4b60964c1b1677f35f7c".into(),
            form_profile_slot: String::new(),
            form_scale_mac: String::new(),
            store,
            bridge,
            assembler: S400Assembler::default(),
            tab: Tab::Today,
            body_sub_tab: BodySubTab::Scale,
            dark_mode: true,
            status_msg: "Synced 30 days, 29 sleep sessions".into(),
            status_level: StatusLevel::Success,
            health_granted: true,
            ble_granted: true,
            hc_available: true,
            sync_days_back: 30,
            last_ble_poll: Instant::now(),
            last_seen_mac: Some(("8C:D0:B2:F6:BE:EF".into(), -58)),
            last_store_mtime: None,
            safe_top: 42.0,
            safe_bottom: 18.0,
            manual_weight: "75.0".into(),
            manual_impedance: String::new(),
            manual_body_fat: String::new(),
            report_period: Period::Week,
            cached_report: None,
            selected_steps_idx: None,
            selected_heart_idx: None,
            selected_sleep_idx: None,
            selected_body_idx: None,
            sleep_days_window: 7,
            heart_show_hrv: false,
            body_show_bf: false,
            confirm_delete_scale_ts: latest_scale_ts,
            confirm_clear_data: false,
            did_initial_sync: false,
            update_checking: false,
            update_result: Some(Ok(UpdateCheckOutcome::UpdateAvailable {
                current: "0.4.0".into(),
                release: platform::ReleaseInfo {
                    tag_name: "v0.4.1".into(),
                    version: "0.4.1".into(),
                    name: "Health Hub v0.4.1".into(),
                    body: "Improved Wabi-Sabi graphics and BLE reliability.".into(),
                    html_url: platform::GITHUB_RELEASES_URL.into(),
                    apk_download_url: Some(
                        "https://github.com/carlesaguilarr/Health-hub/releases/download/v0.4.1/HealthHub.apk"
                            .into(),
                    ),
                    published_at: "2026-12-15T18:00:00Z".into(),
                },
            })),
        };
        app.apply_theme(&ctx);
        assert_views_fit_s25_ultra(&ctx, &raw, &mut app, "demo_dark");

        // 2. Populated store in light mode
        app.dark_mode = false;
        app.apply_theme(&ctx);
        assert_views_fit_s25_ultra(&ctx, &raw, &mut app, "demo_light");

        // 3. Empty store + ungranted permissions + missing bindkey
        app.dark_mode = true;
        app.apply_theme(&ctx);
        app.store = Store::in_memory();
        app.cached_report = None;
        app.health_granted = false;
        app.ble_granted = false;
        app.form_bindkey.clear();
        app.last_seen_mac = None;
        app.confirm_clear_data = true;
        assert_views_fit_s25_ultra(&ctx, &raw, &mut app, "empty");
    }
}
