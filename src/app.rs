//! Mobile-first Japanese Wabi-Sabi UI for Health Hub (Fitbit Air + Xiaomi S400 Scale).
//! Sumi (warm obsidian dark) & Washi (handmade paper light) grayscale hierarchy with
//! deliberate Shu-iro vermilion focal points, tuned for tall high-DPI screens like the Galaxy S25 Ultra.

use std::time::{Duration as StdDuration, Instant};

use chrono::{DateTime, Datelike, Duration, Local, NaiveDate};
use eframe::egui::{
    self, Align, Color32, FontId, Frame, Layout, Margin, RichText, Rounding, Sense, Stroke, Ui,
    Vec2,
};
use egui_plot::{Bar, BarChart, HLine, Line, Plot, PlotPoints, Points, VLine};

use crate::bodycomp::{self, Rating};
use crate::mibeacon::{self, S400Assembler};
use crate::model::{
    BodyComposition, DayMetrics, MeasurementSource, ScaleMeasurement, Sex, SleepBreakdown,
    UserProfile,
};
use crate::platform::{self, ClipboardTarget, PlatformBridge, PlatformEvent, UpdateCheckOutcome};
use crate::reports::{self, Period, Report, Severity};
use crate::store::Store;

// ---------------------------------------------------------------------------
// Icons, Status Levels & Wabi-Sabi Palette (Sumi / Washi / Shu-iro)
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Icon {
    Home,
    Activity,
    Moon,
    Scale,
    Chart,
    Settings,
    Sync,
    Radar,
    Stop,
    Clipboard,
    Clear,
    Trash,
    Key,
    Check,
    Sparkle,
    Sun,
    Calendar,
    Info,
    Warn,
    Alert,
    Plus,
    Download,
    ExternalLink,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StatusLevel {
    Info,
    Success,
    Warn,
    Error,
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
    primary: Color32,
    good: Color32,
    warn: Color32,
    alert: Color32,
    info: Color32,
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
            border_subtle: Color32::from_rgb(36, 33, 30), // #24211E Subtle divider
            text: ink,                                    // #F2EFE9 Rice paper
            ink_mid: mid,                                 // #B5AFA6 Warm ash
            muted: stone,                                 // #847E76 Stone grey
            track: Color32::from_rgb(69, 65, 60),         // #45413C Track fill
            red,                                          // #DC3E35 Shu-iro vermilion
            primary: red,
            good: ink,
            warn: Color32::from_rgb(209, 102, 88),        // #D16658 Muted clay vermilion
            alert: red,
            info: mid,
            sleep_deep: ink,
            sleep_rem: red,
            sleep_light: stone,
            sleep_awake: Color32::from_rgb(62, 58, 53),
        }
    }

    /// Washi Light Theme: Warm handmade paper, sumi ink hierarchy, and Hanko vermilion accents.
    fn light() -> Self {
        let ink = Color32::from_rgb(26, 25, 23);
        let mid = Color32::from_rgb(76, 72, 66);
        let stone = Color32::from_rgb(116, 110, 102);
        let red = Color32::from_rgb(198, 48, 40);
        Self {
            bg: Color32::from_rgb(242, 239, 233),         // #F2EFE9 Washi paper
            surface: Color32::from_rgb(250, 248, 243),    // #FAF8F3 Warm ivory card
            surface_alt: Color32::from_rgb(234, 229, 220),// #EAE5DC Pressed paper
            border: Color32::from_rgb(216, 210, 199),     // #D8D2C7 Paper hairline
            border_subtle: Color32::from_rgb(227, 221, 211), // #E3DDD3 Soft fold
            text: ink,                                    // #1A1917 Sumi ink
            ink_mid: mid,                                 // #4C4842 Diluted ink
            muted: stone,                                 // #746E66 Warm stone
            track: Color32::from_rgb(214, 208, 197),      // #D6D0C5 Pale track
            red,                                          // #C63028 Hanko vermilion
            primary: red,
            good: ink,
            warn: Color32::from_rgb(176, 72, 62),         // #B0483E Clay red
            alert: red,
            info: mid,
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
            .inner_margin(Margin::same(14.0))
    }

    fn card(self, ui: &mut Ui, add_contents: impl FnOnce(&mut Ui)) {
        let inner_w = (ui.available_width() - 30.0).max(160.0);
        self.card_frame().show(ui, |ui| {
            ui.set_width(inner_w);
            ui.set_max_width(inner_w);
            add_contents(ui);
        });
    }

    fn accent_card(self, ui: &mut Ui, accent: Color32, add_contents: impl FnOnce(&mut Ui)) {
        let inner_w = (ui.available_width() - 30.4).max(160.0);
        Frame::default()
            .fill(self.surface)
            .stroke(Stroke::new(1.1_f32, accent.gamma_multiply(0.5)))
            .rounding(Rounding::same(14.0))
            .inner_margin(Margin::same(14.0))
            .show(ui, |ui| {
                ui.set_width(inner_w);
                ui.set_max_width(inner_w);
                add_contents(ui);
            });
    }

    fn section_header(self, ui: &mut Ui, title: &str, subtitle: Option<&str>) {
        ui.add_space(8.0);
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
            ui.painter().circle_filled(dot_r.center(), 2.5, self.red);
            ui.label(
                RichText::new(text)
                    .size(11.0)
                    .strong()
                    .color(self.muted),
            );
        });
    }

    fn pill_badge(self, ui: &mut Ui, text: &str, color: Color32) {
        self.pill_badge_icon(ui, None, text, color);
    }

    fn pill_badge_icon(self, ui: &mut Ui, icon: Option<Icon>, text: &str, color: Color32) {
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
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 4.0;
                    if let Some(ic) = icon {
                        let (r, _) =
                            ui.allocate_exact_size(Vec2::new(13.0, 13.0), Sense::hover());
                        Self::paint_icon(ui.painter(), ic, r.center(), 0.78, fg);
                    }
                    ui.label(RichText::new(text).size(11.0).strong().color(fg));
                });
            });
    }

    /// Strict 2-column row that divides `ui.available_width()` evenly so neither side overflows.
    fn two_col_row(
        ui: &mut Ui,
        left: impl FnOnce(&mut Ui),
        right: impl FnOnce(&mut Ui),
    ) {
        let gap = 8.0;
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

    /// Subtle rounded inner metric tile sized strictly to its parent column.
    fn kpi_tile(
        self,
        ui: &mut Ui,
        label: &str,
        value: &str,
        badge: Option<(&str, Color32)>,
    ) {
        let inner_w = (ui.available_width() - 22.0).max(60.0);
        Frame::default()
            .fill(self.surface_alt)
            .stroke(Stroke::new(1.0_f32, self.border_subtle))
            .rounding(Rounding::same(10.0))
            .inner_margin(Margin::symmetric(10.0, 8.0))
            .show(ui, |ui| {
                ui.set_width(inner_w);
                ui.set_max_width(inner_w);
                ui.add(
                    egui::Label::new(RichText::new(label).size(11.0).color(self.muted)).wrap(),
                );
                ui.add_space(2.0);
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    ui.label(
                        RichText::new(value)
                            .font(FontId::proportional(16.5))
                            .strong()
                            .color(self.text),
                    );
                    if let Some((b_txt, b_col)) = badge {
                        ui.label(RichText::new(b_txt).size(11.0).strong().color(b_col));
                    }
                });
            });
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
            .rounding(Rounding::same(10.0))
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
                        let size = Vec2::new(galley.size().x + 20.0, 28.0);
                        let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
                        if selected {
                            ui.painter()
                                .rect_filled(rect, Rounding::same(7.0), self.text);
                        } else if resp.hovered() {
                            ui.painter().rect_filled(
                                rect,
                                Rounding::same(7.0),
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
                        ui.allocate_exact_size(Vec2::new(10.0, 14.0), Sense::hover());
                    ui.painter().rect_filled(
                        egui::Rect::from_center_size(dot_rect.center(), Vec2::splat(7.5)),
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
        let desired = Vec2::new(ui.available_width().max(80.0), 12.0);
        let (rect, _) = ui.allocate_exact_size(desired, Sense::hover());
        let painter = ui.painter();
        painter.rect_filled(rect, Rounding::same(4.0), self.track);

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
                painter.rect_filled(seg_rect, Rounding::same(3.0), col);
                if stroke_border {
                    painter.rect_stroke(
                        seg_rect,
                        Rounding::same(3.0),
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

    /// Wabi-Sabi brand emblem: minimal rounded seal with an open Ensō brush arc + Shu-iro dot.
    fn paint_enso_brand_mark(painter: &egui::Painter, rect: egui::Rect, pal: Palette) {
        painter.rect_filled(rect, Rounding::same(6.0), pal.surface_alt);
        painter.rect_stroke(
            rect,
            Rounding::same(6.0),
            Stroke::new(1.0_f32, pal.border),
        );
        let center = rect.center();
        let r = rect.width().min(rect.height()) * 0.31;
        // Open gap on bottom-right (around 45 deg = PI/4): sweep from 78 deg to 372 deg
        let start = 78.0_f32.to_radians();
        let span = 294.0_f32.to_radians();
        let pts: Vec<egui::Pos2> = (0..=24)
            .map(|i| {
                let a = start + span * (i as f32 / 24.0);
                egui::pos2(center.x + a.cos() * r, center.y + a.sin() * r)
            })
            .collect();
        Self::draw_polyline(painter, &pts, Stroke::new(2.2_f32, pal.text), false);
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

        // Outer hairline dotted guide strictly within rect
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
        Self::draw_polyline(painter, &track_pts, Stroke::new(stroke_w, self.track), false);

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
            Self::draw_polyline(painter, &fill_pts, Stroke::new(stroke_w, self.text), false);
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
        let inner = rect.shrink2(Vec2::new(3.0, 4.0));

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
            painter.circle_filled(pt, 3.0_f32, col);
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

        Self::draw_polyline(painter, &pts, Stroke::new(1.8_f32, self.ink_mid), false);
        if let Some(&last) = pts.last() {
            let col = if highlight_red { self.red } else { self.text };
            painter.circle_filled(last, 4.5_f32, self.surface_alt);
            painter.circle_filled(last, 3.0_f32, col);
        }
    }

    /// Maps a value across 4 clinical zones [lo..b1, b1..b2, b2..b3, b3..hi] onto [0.0..1.0].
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
            let col = if i == optimal_idx { self.text } else { self.track };
            painter.rect_filled(seg_rect, Rounding::same(2.0), col);
        }

        // 5 vertical hairline graduation ticks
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
                Self::draw_polyline(painter, &pts, Stroke::new(stroke_w, col), false);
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

    /// Interactive readout bar directly below a chart showing the selected data point.
    fn chart_readout_bar(self, ui: &mut Ui, date_label: &str, primary_val: &str, details: &str) {
        let inner_w = (ui.available_width() - 26.0).max(120.0);
        Frame::default()
            .fill(self.surface_alt)
            .stroke(Stroke::new(1.0_f32, self.border))
            .rounding(Rounding::same(10.0))
            .inner_margin(Margin::symmetric(12.0, 9.0))
            .show(ui, |ui| {
                ui.set_width(inner_w);
                ui.set_max_width(inner_w);
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    let (cal_rect, _) =
                        ui.allocate_exact_size(Vec2::new(16.0, 16.0), Sense::hover());
                    Self::paint_icon(ui.painter(), Icon::Calendar, cal_rect.center(), 0.9, self.muted);
                    ui.label(
                        RichText::new(date_label)
                            .size(12.5)
                            .strong()
                            .color(self.ink_mid),
                    );
                    ui.label(
                        RichText::new("•")
                            .size(12.0)
                            .color(self.muted),
                    );
                    ui.label(
                        RichText::new(primary_val)
                            .size(14.5)
                            .strong()
                            .color(self.red),
                    );
                });
                if !details.is_empty() {
                    ui.add_space(2.0);
                    ui.add(egui::Label::new(RichText::new(details).size(12.0).color(self.text)).wrap());
                }
            });
    }

    fn paint_arrow_right(painter: &egui::Painter, center: egui::Pos2, color: Color32) {
        let stroke = Stroke::new(1.7_f32, color);
        painter.line_segment(
            [
                egui::pos2(center.x - 5.5, center.y),
                egui::pos2(center.x + 5.0, center.y),
            ],
            stroke,
        );
        painter.line_segment(
            [
                egui::pos2(center.x + 1.5, center.y - 3.5),
                egui::pos2(center.x + 5.5, center.y),
            ],
            stroke,
        );
        painter.line_segment(
            [
                egui::pos2(center.x + 1.5, center.y + 3.5),
                egui::pos2(center.x + 5.5, center.y),
            ],
            stroke,
        );
    }

    fn arrow_link_button(self, ui: &mut Ui, label: &str) -> egui::Response {
        let galley = ui.painter().layout_no_wrap(
            label.to_string(),
            FontId::proportional(13.0),
            self.text,
        );
        let size = Vec2::new(galley.size().x + 36.0, 32.0);
        let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
        let bg = if resp.is_pointer_button_down_on() || resp.hovered() {
            self.text.gamma_multiply(0.10)
        } else {
            self.surface_alt
        };
        ui.painter().rect_filled(rect, Rounding::same(9.0), bg);
        ui.painter().rect_stroke(
            rect,
            Rounding::same(9.0),
            Stroke::new(1.0_f32, self.border),
        );
        let text_pos = egui::pos2(
            rect.min.x + 11.0,
            rect.center().y - galley.size().y * 0.5,
        );
        let arrow_center = egui::pos2(rect.max.x - 13.0, rect.center().y);
        ui.painter().galley(text_pos, galley, self.text);
        Self::paint_arrow_right(ui.painter(), arrow_center, self.red);
        resp
    }

    fn draw_polyline(painter: &egui::Painter, pts: &[egui::Pos2], stroke: Stroke, closed: bool) {
        for pair in pts.windows(2) {
            painter.line_segment([pair[0], pair[1]], stroke);
        }
        if closed && pts.len() >= 3 {
            painter.line_segment([pts[pts.len() - 1], pts[0]], stroke);
        }
    }

    /// Universal vector icon painter using reliable primitive segments/rects/circles.
    fn paint_icon(
        painter: &egui::Painter,
        icon: Icon,
        center: egui::Pos2,
        scale: f32,
        color: Color32,
    ) {
        let s = scale;
        let stroke = Stroke::new(1.8_f32 * s, color);
        let thin = Stroke::new(1.35_f32 * s, color);
        match icon {
            Icon::Home => {
                let roof = [
                    egui::pos2(center.x - 6.5 * s, center.y - 0.5 * s),
                    egui::pos2(center.x, center.y - 6.5 * s),
                    egui::pos2(center.x + 6.5 * s, center.y - 0.5 * s),
                ];
                Self::draw_polyline(painter, &roof, stroke, false);
                let body = egui::Rect::from_min_max(
                    egui::pos2(center.x - 4.5 * s, center.y - 1.2 * s),
                    egui::pos2(center.x + 4.5 * s, center.y + 6.0 * s),
                );
                painter.rect_stroke(body, Rounding::same(1.2 * s), stroke);
            }
            Icon::Activity => {
                let pts = [
                    egui::pos2(center.x - 7.0 * s, center.y),
                    egui::pos2(center.x - 3.6 * s, center.y),
                    egui::pos2(center.x - 1.6 * s, center.y - 5.5 * s),
                    egui::pos2(center.x + 1.4 * s, center.y + 5.5 * s),
                    egui::pos2(center.x + 3.6 * s, center.y),
                    egui::pos2(center.x + 7.0 * s, center.y),
                ];
                Self::draw_polyline(painter, &pts, stroke, false);
            }
            Icon::Moon => {
                // Exact circle-circle intersection crescent moon
                let r_out = 6.2_f32 * s;
                let dx = 3.0_f32 * s;
                let dy = -2.0_f32 * s;
                let r_in = 5.0_f32 * s;
                let d = dx.hypot(dy);
                let a = (r_out * r_out - r_in * r_in + d * d) / (2.0 * d);
                let h = (r_out * r_out - a * a).max(0.0).sqrt();
                let p2 = egui::pos2(center.x + a * dx / d, center.y + a * dy / d);
                let i1 = egui::pos2(p2.x + h * (-dy / d), p2.y + h * (dx / d));
                let i2 = egui::pos2(p2.x - h * (-dy / d), p2.y - h * (dx / d));

                let mut pts = Vec::with_capacity(28);
                // Outer arc from i1 to i2 on the side away from inner cutout center
                let ang1 = (i1.y - center.y).atan2(i1.x - center.x);
                let ang2 = (i2.y - center.y).atan2(i2.x - center.x);
                let mut diff_cw = ang2 - ang1;
                if diff_cw < 0.0 {
                    diff_cw += std::f32::consts::TAU;
                }
                let mid_cw = ang1 + diff_cw * 0.5;
                let test_cw = egui::pos2(
                    center.x + mid_cw.cos() * r_out,
                    center.y + mid_cw.sin() * r_out,
                );
                let inner_c = egui::pos2(center.x + dx, center.y + dy);
                let outer_delta = if test_cw.distance(inner_c) > r_in {
                    diff_cw
                } else {
                    diff_cw - std::f32::consts::TAU
                };
                for k in 0..=14 {
                    let ang = ang1 + outer_delta * (k as f32 / 14.0);
                    pts.push(egui::pos2(
                        center.x + ang.cos() * r_out,
                        center.y + ang.sin() * r_out,
                    ));
                }

                // Inner arc from i2 back to i1 on the side closer to `center`
                let b1 = (i2.y - inner_c.y).atan2(i2.x - inner_c.x);
                let b2 = (i1.y - inner_c.y).atan2(i1.x - inner_c.x);
                let mut b_cw = b2 - b1;
                if b_cw < 0.0 {
                    b_cw += std::f32::consts::TAU;
                }
                let b_mid_cw = b1 + b_cw * 0.5;
                let b_test_cw = egui::pos2(
                    inner_c.x + b_mid_cw.cos() * r_in,
                    inner_c.y + b_mid_cw.sin() * r_in,
                );
                let inner_delta = if b_test_cw.distance(center) < r_out {
                    b_cw
                } else {
                    b_cw - std::f32::consts::TAU
                };
                for k in 1..12 {
                    let ang = b1 + inner_delta * (k as f32 / 12.0);
                    pts.push(egui::pos2(
                        inner_c.x + ang.cos() * r_in,
                        inner_c.y + ang.sin() * r_in,
                    ));
                }
                Self::draw_polyline(painter, &pts, stroke, true);
            }
            Icon::Scale => {
                let outer = egui::Rect::from_min_max(
                    egui::pos2(center.x - 6.0 * s, center.y - 6.0 * s),
                    egui::pos2(center.x + 6.0 * s, center.y + 6.0 * s),
                );
                painter.rect_stroke(outer, Rounding::same(2.6 * s), stroke);
                let dial = egui::Rect::from_min_max(
                    egui::pos2(center.x - 3.3 * s, center.y - 3.8 * s),
                    egui::pos2(center.x + 3.3 * s, center.y - 0.5 * s),
                );
                painter.rect_stroke(dial, Rounding::same(1.0 * s), thin);
                painter.line_segment(
                    [
                        egui::pos2(center.x, center.y - 0.8 * s),
                        egui::pos2(center.x + 1.5 * s, center.y - 2.8 * s),
                    ],
                    thin,
                );
            }
            Icon::Chart => {
                let b1 = egui::Rect::from_min_max(
                    egui::pos2(center.x - 5.5 * s, center.y + 0.5 * s),
                    egui::pos2(center.x - 2.5 * s, center.y + 6.0 * s),
                );
                let b2 = egui::Rect::from_min_max(
                    egui::pos2(center.x - 1.5 * s, center.y - 2.5 * s),
                    egui::pos2(center.x + 1.5 * s, center.y + 6.0 * s),
                );
                let b3 = egui::Rect::from_min_max(
                    egui::pos2(center.x + 2.5 * s, center.y - 5.5 * s),
                    egui::pos2(center.x + 5.5 * s, center.y + 6.0 * s),
                );
                painter.rect_filled(b1, Rounding::same(1.0 * s), color);
                painter.rect_filled(b2, Rounding::same(1.0 * s), color);
                painter.rect_filled(b3, Rounding::same(1.0 * s), color);
            }
            Icon::Settings => {
                for (y_off, knob_x) in [(-4.2, -2.0), (0.0, 2.2), (4.2, -1.0)] {
                    let y = center.y + y_off * s;
                    painter.line_segment(
                        [
                            egui::pos2(center.x - 6.0 * s, y),
                            egui::pos2(center.x + 6.0 * s, y),
                        ],
                        thin,
                    );
                    painter.circle_filled(egui::pos2(center.x + knob_x * s, y), 2.1 * s, color);
                }
            }
            Icon::Sync => {
                let r = 5.4 * s;
                let arc1: Vec<egui::Pos2> = (0..=10)
                    .map(|i| {
                        let a = -0.85 * std::f32::consts::PI
                            + (i as f32 / 10.0) * 0.72 * std::f32::consts::PI;
                        egui::pos2(center.x + a.cos() * r, center.y + a.sin() * r)
                    })
                    .collect();
                let arc2: Vec<egui::Pos2> = (0..=10)
                    .map(|i| {
                        let a = 0.15 * std::f32::consts::PI
                            + (i as f32 / 10.0) * 0.72 * std::f32::consts::PI;
                        egui::pos2(center.x + a.cos() * r, center.y + a.sin() * r)
                    })
                    .collect();
                if let Some(&tip1) = arc1.last() {
                    Self::draw_polyline(painter, &arc1, stroke, false);
                    painter.line_segment(
                        [tip1, egui::pos2(tip1.x - 3.0 * s, tip1.y - 0.5 * s)],
                        stroke,
                    );
                    painter.line_segment(
                        [tip1, egui::pos2(tip1.x - 0.2 * s, tip1.y - 3.2 * s)],
                        stroke,
                    );
                }
                if let Some(&tip2) = arc2.last() {
                    Self::draw_polyline(painter, &arc2, stroke, false);
                    painter.line_segment(
                        [tip2, egui::pos2(tip2.x + 3.0 * s, tip2.y + 0.5 * s)],
                        stroke,
                    );
                    painter.line_segment(
                        [tip2, egui::pos2(tip2.x + 0.2 * s, tip2.y + 3.2 * s)],
                        stroke,
                    );
                }
            }
            Icon::Radar => {
                painter.circle_filled(center, 2.0 * s, color);
                painter.circle_stroke(center, 4.2 * s, thin);
                painter.circle_stroke(center, 6.5 * s, thin);
            }
            Icon::Stop => {
                let r = egui::Rect::from_center_size(center, Vec2::splat(9.0 * s));
                painter.rect_filled(r, Rounding::same(2.0 * s), color);
            }
            Icon::Clipboard => {
                let board = egui::Rect::from_min_max(
                    egui::pos2(center.x - 4.8 * s, center.y - 4.5 * s),
                    egui::pos2(center.x + 4.8 * s, center.y + 6.2 * s),
                );
                painter.rect_stroke(board, Rounding::same(1.5 * s), stroke);
                let clip = egui::Rect::from_min_max(
                    egui::pos2(center.x - 2.5 * s, center.y - 6.2 * s),
                    egui::pos2(center.x + 2.5 * s, center.y - 3.5 * s),
                );
                painter.rect_filled(clip, Rounding::same(1.0 * s), color);
            }
            Icon::Clear => Self::paint_clear_icon(painter, center, color),
            Icon::Trash => Self::paint_trash_icon(painter, center, color),
            Icon::Key => {
                let bow = egui::pos2(center.x - 2.8 * s, center.y);
                painter.circle_stroke(bow, 3.2 * s, stroke);
                painter.line_segment(
                    [
                        egui::pos2(center.x + 0.4 * s, center.y),
                        egui::pos2(center.x + 6.5 * s, center.y),
                    ],
                    stroke,
                );
                painter.line_segment(
                    [
                        egui::pos2(center.x + 3.8 * s, center.y),
                        egui::pos2(center.x + 3.8 * s, center.y + 2.8 * s),
                    ],
                    stroke,
                );
                painter.line_segment(
                    [
                        egui::pos2(center.x + 6.0 * s, center.y),
                        egui::pos2(center.x + 6.0 * s, center.y + 3.2 * s),
                    ],
                    stroke,
                );
            }
            Icon::Check => {
                painter.circle_stroke(center, 6.0 * s, thin);
                let pts = [
                    egui::pos2(center.x - 3.0 * s, center.y + 0.2 * s),
                    egui::pos2(center.x - 0.8 * s, center.y + 2.6 * s),
                    egui::pos2(center.x + 3.4 * s, center.y - 2.4 * s),
                ];
                Self::draw_polyline(painter, &pts, stroke, false);
            }
            Icon::Sparkle => {
                painter.line_segment(
                    [
                        egui::pos2(center.x, center.y - 6.0 * s),
                        egui::pos2(center.x, center.y + 6.0 * s),
                    ],
                    stroke,
                );
                painter.line_segment(
                    [
                        egui::pos2(center.x - 6.0 * s, center.y),
                        egui::pos2(center.x + 6.0 * s, center.y),
                    ],
                    stroke,
                );
                painter.line_segment(
                    [
                        egui::pos2(center.x - 3.5 * s, center.y - 3.5 * s),
                        egui::pos2(center.x + 3.5 * s, center.y + 3.5 * s),
                    ],
                    thin,
                );
                painter.line_segment(
                    [
                        egui::pos2(center.x - 3.5 * s, center.y + 3.5 * s),
                        egui::pos2(center.x + 3.5 * s, center.y - 3.5 * s),
                    ],
                    thin,
                );
            }
            Icon::Sun => {
                painter.circle_filled(center, 3.0 * s, color);
                for k in 0..8 {
                    let ang = k as f32 * std::f32::consts::FRAC_PI_4;
                    painter.line_segment(
                        [
                            egui::pos2(
                                center.x + ang.cos() * 4.5 * s,
                                center.y + ang.sin() * 4.5 * s,
                            ),
                            egui::pos2(
                                center.x + ang.cos() * 6.4 * s,
                                center.y + ang.sin() * 6.4 * s,
                            ),
                        ],
                        thin,
                    );
                }
            }
            Icon::Calendar => {
                let cal = egui::Rect::from_min_max(
                    egui::pos2(center.x - 5.5 * s, center.y - 4.5 * s),
                    egui::pos2(center.x + 5.5 * s, center.y + 5.5 * s),
                );
                painter.rect_stroke(cal, Rounding::same(1.5 * s), stroke);
                painter.line_segment(
                    [
                        egui::pos2(center.x - 5.5 * s, center.y - 1.5 * s),
                        egui::pos2(center.x + 5.5 * s, center.y - 1.5 * s),
                    ],
                    thin,
                );
                painter.line_segment(
                    [
                        egui::pos2(center.x - 2.8 * s, center.y - 6.2 * s),
                        egui::pos2(center.x - 2.8 * s, center.y - 3.5 * s),
                    ],
                    stroke,
                );
                painter.line_segment(
                    [
                        egui::pos2(center.x + 2.8 * s, center.y - 6.2 * s),
                        egui::pos2(center.x + 2.8 * s, center.y - 3.5 * s),
                    ],
                    stroke,
                );
            }
            Icon::Info => {
                painter.circle_stroke(center, 6.0 * s, thin);
                painter.circle_filled(egui::pos2(center.x, center.y - 2.8 * s), 1.1 * s, color);
                painter.line_segment(
                    [
                        egui::pos2(center.x, center.y - 0.5 * s),
                        egui::pos2(center.x, center.y + 3.6 * s),
                    ],
                    stroke,
                );
            }
            Icon::Warn | Icon::Alert => {
                let top = egui::pos2(center.x, center.y - 6.0 * s);
                let bl = egui::pos2(center.x - 6.0 * s, center.y + 5.2 * s);
                let br = egui::pos2(center.x + 6.0 * s, center.y + 5.2 * s);
                Self::draw_polyline(painter, &[top, br, bl], stroke, true);
                painter.line_segment(
                    [
                        egui::pos2(center.x, center.y - 2.0 * s),
                        egui::pos2(center.x, center.y + 1.5 * s),
                    ],
                    stroke,
                );
                painter.circle_filled(egui::pos2(center.x, center.y + 3.5 * s), 1.0 * s, color);
            }
            Icon::Plus => {
                painter.line_segment(
                    [
                        egui::pos2(center.x - 5.2 * s, center.y),
                        egui::pos2(center.x + 5.2 * s, center.y),
                    ],
                    stroke,
                );
                painter.line_segment(
                    [
                        egui::pos2(center.x, center.y - 5.2 * s),
                        egui::pos2(center.x, center.y + 5.2 * s),
                    ],
                    stroke,
                );
            }
            Icon::Download => {
                painter.line_segment(
                    [
                        egui::pos2(center.x, center.y - 5.5 * s),
                        egui::pos2(center.x, center.y + 2.2 * s),
                    ],
                    stroke,
                );
                painter.line_segment(
                    [
                        egui::pos2(center.x - 3.2 * s, center.y - 0.8 * s),
                        egui::pos2(center.x, center.y + 2.4 * s),
                    ],
                    stroke,
                );
                painter.line_segment(
                    [
                        egui::pos2(center.x + 3.2 * s, center.y - 0.8 * s),
                        egui::pos2(center.x, center.y + 2.4 * s),
                    ],
                    stroke,
                );
                let tray = [
                    egui::pos2(center.x - 5.5 * s, center.y + 2.8 * s),
                    egui::pos2(center.x - 5.5 * s, center.y + 5.5 * s),
                    egui::pos2(center.x + 5.5 * s, center.y + 5.5 * s),
                    egui::pos2(center.x + 5.5 * s, center.y + 2.8 * s),
                ];
                Self::draw_polyline(painter, &tray, stroke, false);
            }
            Icon::ExternalLink => {
                let box_pts = [
                    egui::pos2(center.x + 0.5 * s, center.y - 4.8 * s),
                    egui::pos2(center.x - 5.2 * s, center.y - 4.8 * s),
                    egui::pos2(center.x - 5.2 * s, center.y + 5.2 * s),
                    egui::pos2(center.x + 4.8 * s, center.y + 5.2 * s),
                    egui::pos2(center.x + 4.8 * s, center.y - 0.5 * s),
                ];
                Self::draw_polyline(painter, &box_pts, thin, false);
                let tip = egui::pos2(center.x + 5.5 * s, center.y - 5.5 * s);
                painter.line_segment(
                    [egui::pos2(center.x - 0.8 * s, center.y + 0.8 * s), tip],
                    stroke,
                );
                painter.line_segment(
                    [tip, egui::pos2(tip.x - 3.6 * s, tip.y)],
                    stroke,
                );
                painter.line_segment(
                    [tip, egui::pos2(tip.x, tip.y + 3.6 * s)],
                    stroke,
                );
            }
        }
    }

    fn icon_button(
        self,
        ui: &mut Ui,
        icon: Icon,
        label: &str,
        accent: Option<Color32>,
    ) -> egui::Response {
        let fg = accent.unwrap_or(self.text);
        let icon_col = accent.unwrap_or(self.ink_mid);
        let galley = ui.painter().layout_no_wrap(
            label.to_string(),
            FontId::proportional(13.5),
            fg,
        );
        let size = Vec2::new(galley.size().x + 38.0, 36.0);
        let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
        let bg = if resp.is_pointer_button_down_on() || resp.hovered() {
            icon_col.gamma_multiply(0.22)
        } else if accent.is_some() {
            icon_col.gamma_multiply(0.12)
        } else {
            self.surface_alt
        };
        let border_col = accent
            .map(|c| c.gamma_multiply(0.50))
            .unwrap_or(self.border);
        ui.painter().rect_filled(rect, Rounding::same(9.0), bg);
        ui.painter()
            .rect_stroke(rect, Rounding::same(9.0), Stroke::new(1.0_f32, border_col));
        let icon_center = egui::pos2(rect.min.x + 15.0, rect.center().y);
        Self::paint_icon(ui.painter(), icon, icon_center, 0.95, icon_col);
        let text_pos = egui::pos2(
            rect.min.x + 27.0,
            rect.center().y - galley.size().y * 0.5,
        );
        ui.painter().galley(text_pos, galley, fg);
        resp
    }

    fn icon_only_button(
        self,
        ui: &mut Ui,
        icon: Icon,
        active: bool,
        accent: Option<Color32>,
    ) -> egui::Response {
        let col = accent.unwrap_or(if active { self.red } else { self.text });
        let (rect, resp) = ui.allocate_exact_size(Vec2::new(36.0, 36.0), Sense::click());
        let bg = if active || resp.is_pointer_button_down_on() || resp.hovered() {
            col.gamma_multiply(0.18)
        } else {
            self.surface_alt
        };
        let border = if active {
            col.gamma_multiply(0.55)
        } else {
            self.border
        };
        ui.painter().rect_filled(rect, Rounding::same(9.0), bg);
        ui.painter()
            .rect_stroke(rect, Rounding::same(9.0), Stroke::new(1.0_f32, border));
        Self::paint_icon(ui.painter(), icon, rect.center(), 1.0, col);
        resp
    }

    fn paint_trash_icon(painter: &egui::Painter, center: egui::Pos2, color: Color32) {
        let stroke = Stroke::new(1.6_f32, color);
        painter.line_segment(
            [
                egui::pos2(center.x - 6.0, center.y - 4.5),
                egui::pos2(center.x + 6.0, center.y - 4.5),
            ],
            stroke,
        );
        painter.line_segment(
            [
                egui::pos2(center.x - 2.5, center.y - 6.5),
                egui::pos2(center.x + 2.5, center.y - 6.5),
            ],
            stroke,
        );
        let body = egui::Rect::from_min_max(
            egui::pos2(center.x - 4.5, center.y - 4.0),
            egui::pos2(center.x + 4.5, center.y + 6.0),
        );
        painter.rect_stroke(body, Rounding::same(1.5), stroke);
        let inner_stroke = Stroke::new(1.2_f32, color);
        painter.line_segment(
            [
                egui::pos2(center.x - 1.6, center.y - 1.5),
                egui::pos2(center.x - 1.6, center.y + 3.5),
            ],
            inner_stroke,
        );
        painter.line_segment(
            [
                egui::pos2(center.x + 1.6, center.y - 1.5),
                egui::pos2(center.x + 1.6, center.y + 3.5),
            ],
            inner_stroke,
        );
    }

    fn paint_clear_icon(painter: &egui::Painter, center: egui::Pos2, color: Color32) {
        painter.circle_stroke(center, 6.2, Stroke::new(1.4_f32, color));
        let d = 2.7_f32;
        let stroke = Stroke::new(1.6_f32, color);
        painter.line_segment(
            [
                egui::pos2(center.x - d, center.y - d),
                egui::pos2(center.x + d, center.y + d),
            ],
            stroke,
        );
        painter.line_segment(
            [
                egui::pos2(center.x - d, center.y + d),
                egui::pos2(center.x + d, center.y - d),
            ],
            stroke,
        );
    }

    fn delete_icon_button(self, ui: &mut Ui) -> egui::Response {
        let (rect, resp) = ui.allocate_exact_size(Vec2::new(34.0, 30.0), Sense::click());
        let bg = if resp.is_pointer_button_down_on() || resp.hovered() {
            self.alert.gamma_multiply(0.25)
        } else {
            self.surface_alt
        };
        let border_col = self.alert.gamma_multiply(0.55);
        ui.painter().rect_filled(rect, Rounding::same(8.0), bg);
        ui.painter()
            .rect_stroke(rect, Rounding::same(8.0), Stroke::new(1.0_f32, border_col));
        Self::paint_trash_icon(ui.painter(), rect.center(), self.alert);
        resp
    }

    fn clear_button(self, ui: &mut Ui, label: &str) -> egui::Response {
        let galley = ui.painter().layout_no_wrap(
            label.to_string(),
            FontId::proportional(13.5),
            self.text,
        );
        let size = Vec2::new(galley.size().x + 36.0, 36.0);
        let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
        let bg = if resp.is_pointer_button_down_on() || resp.hovered() {
            self.primary.gamma_multiply(0.22)
        } else {
            self.surface_alt
        };
        ui.painter().rect_filled(rect, Rounding::same(10.0), bg);
        ui.painter().rect_stroke(
            rect,
            Rounding::same(10.0),
            Stroke::new(1.0_f32, self.border),
        );
        let icon_center = egui::pos2(rect.min.x + 14.0, rect.center().y);
        Self::paint_clear_icon(ui.painter(), icon_center, self.muted);
        let text_pos = egui::pos2(
            rect.min.x + 25.0,
            rect.center().y - galley.size().y * 0.5,
        );
        ui.painter().galley(text_pos, galley, self.text);
        resp
    }

    fn trash_button(self, ui: &mut Ui, label: &str) -> egui::Response {
        let galley = ui.painter().layout_no_wrap(
            label.to_string(),
            FontId::proportional(13.5),
            self.alert,
        );
        let size = Vec2::new(galley.size().x + 36.0, 36.0);
        let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
        let bg = if resp.is_pointer_button_down_on() || resp.hovered() {
            self.alert.gamma_multiply(0.24)
        } else {
            self.alert.gamma_multiply(0.10)
        };
        ui.painter().rect_filled(rect, Rounding::same(10.0), bg);
        ui.painter().rect_stroke(
            rect,
            Rounding::same(10.0),
            Stroke::new(1.0_f32, self.alert.gamma_multiply(0.55)),
        );
        let icon_center = egui::pos2(rect.min.x + 14.0, rect.center().y);
        Self::paint_trash_icon(ui.painter(), icon_center, self.alert);
        let text_pos = egui::pos2(
            rect.min.x + 25.0,
            rect.center().y - galley.size().y * 0.5,
        );
        ui.painter().galley(text_pos, galley, self.alert);
        resp
    }

    fn recommendation_card(self, ui: &mut Ui, r: &reports::Recommendation) {
        let (accent, icon) = match r.severity {
            Severity::Alert => (self.red, Icon::Alert),
            Severity::Warning => (self.warn, Icon::Warn),
            Severity::Info => (self.muted, Icon::Info),
            Severity::Good => (self.text, Icon::Check),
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
                    self.pill_badge_icon(
                        ui,
                        Some(icon),
                        &format!("{} • {}", r.severity.badge_label(), r.category.label()),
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
                    egui::Label::new(RichText::new(&r.detail).size(12.5).color(self.ink_mid)).wrap(),
                );
            })
            .response;

        // Crisp 3px left stripe inside the card edge (Wabi-Sabi visual anchor)
        let stripe = egui::Rect::from_min_max(
            egui::pos2(resp.rect.min.x + 1.0, resp.rect.min.y + 8.0),
            egui::pos2(resp.rect.min.x + 4.0, resp.rect.max.y - 8.0),
        );
        if stripe.height() > 2.0 {
            ui.painter().rect_filled(stripe, Rounding::same(1.5), accent);
        }
    }
}

// ---------------------------------------------------------------------------
// App State
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tab {
    Today,
    Activity,
    Sleep,
    Body,
    Reports,
    Settings,
}

pub struct HealthHubApp {
    pub store: Store,
    pub bridge: PlatformBridge,
    pub assembler: S400Assembler,
    pub tab: Tab,
    pub dark_mode: bool,
    pub status_msg: String,
    pub status_level: StatusLevel,
    pub health_granted: bool,
    pub ble_granted: bool,
    pub hc_available: bool,
    pub sync_days_back: i64,
    pub last_ble_poll: Instant,
    pub last_seen_mac: Option<(String, i32)>,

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
            dark_mode: saved_dark,
            status_msg: String::new(),
            status_level: StatusLevel::Info,
            health_granted: false,
            ble_granted: false,
            hc_available: true,
            sync_days_back: saved_days,
            last_ble_poll: Instant::now(),
            last_seen_mac: None,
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
        visuals.widgets.noninteractive.rounding = Rounding::same(12.0);
        visuals.widgets.inactive.bg_fill = p.surface_alt;
        visuals.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, p.border);
        visuals.widgets.inactive.rounding = Rounding::same(10.0);
        visuals.widgets.hovered.bg_fill = p.primary.gamma_multiply(0.25);
        visuals.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, p.primary);
        visuals.widgets.hovered.rounding = Rounding::same(10.0);
        visuals.widgets.active.bg_fill = p.primary.gamma_multiply(0.35);
        visuals.widgets.active.bg_stroke = Stroke::new(1.5_f32, p.primary);
        visuals.widgets.active.rounding = Rounding::same(10.0);
        visuals.selection.bg_fill = p.primary.gamma_multiply(0.28);
        visuals.selection.stroke = Stroke::new(1.5_f32, p.primary);
        ctx.set_visuals(visuals);

        let mut style = (*ctx.style()).clone();
        style.spacing.item_spacing = egui::vec2(12.0, 12.0);
        style.spacing.button_padding = egui::vec2(14.0, 10.0);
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
            self.bridge.refresh_widgets();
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
    // Top Header, Status Banner & Bottom Navigation
    // -----------------------------------------------------------------------

    fn ui_header(&mut self, ui: &mut Ui) {
        let p = self.pal();
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 10.0;
            let (mark_rect, _) = ui.allocate_exact_size(Vec2::splat(30.0), Sense::hover());
            Palette::paint_enso_brand_mark(ui.painter(), mark_rect, p);

            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 1.0;
                ui.label(
                    RichText::new("Health Hub")
                        .font(FontId::proportional(20.0))
                        .strong()
                        .color(p.text),
                );
                let sync_sub = match self.store.last_sync_ms {
                    Some(ms) => format!("Synced {}", Self::fmt_short_time(ms)),
                    None => format!("v{} • Ready", platform::APP_VERSION),
                };
                ui.label(RichText::new(sync_sub).size(11.5).color(p.muted));
            });

            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let settings_active = self.tab == Tab::Settings;
                let settings_resp = p.icon_only_button(ui, Icon::Settings, settings_active, None);
                if matches!(
                    self.update_result,
                    Some(Ok(UpdateCheckOutcome::UpdateAvailable { .. }))
                ) {
                    let dot_center = egui::pos2(
                        settings_resp.rect.max.x - 5.5,
                        settings_resp.rect.min.y + 5.5,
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

                if p.icon_button(ui, Icon::Sync, "Sync", None)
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
        let (accent, icon) = match self.status_level {
            StatusLevel::Success => (p.good, Icon::Check),
            StatusLevel::Warn => (p.warn, Icon::Warn),
            StatusLevel::Error => (p.alert, Icon::Alert),
            StatusLevel::Info => (p.primary, Icon::Info),
        };
        let mut dismiss = false;
        let inner_w = (ui.available_width() - 26.0).max(140.0);
        Frame::default()
            .fill(accent.gamma_multiply(0.14))
            .stroke(Stroke::new(1.0_f32, accent.gamma_multiply(0.55)))
            .rounding(Rounding::same(12.0))
            .inner_margin(Margin::symmetric(12.0, 8.0))
            .show(ui, |ui| {
                ui.set_width(inner_w);
                ui.set_max_width(inner_w);
                let msg_w = (inner_w - 52.0).max(80.0);
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    let (icon_rect, _) =
                        ui.allocate_exact_size(Vec2::new(16.0, 16.0), Sense::hover());
                    Palette::paint_icon(ui.painter(), icon, icon_rect.center(), 0.9, accent);
                    ui.allocate_ui_with_layout(
                        Vec2::new(msg_w, 0.0),
                        Layout::top_down(Align::Min),
                        |ui| {
                            ui.set_width(msg_w);
                            ui.set_max_width(msg_w);
                            ui.add(
                                egui::Label::new(
                                    RichText::new(&self.status_msg).size(12.5).color(p.text),
                                )
                                .wrap(),
                            );
                        },
                    );
                    let (x_rect, x_resp) =
                        ui.allocate_exact_size(Vec2::new(20.0, 20.0), Sense::click());
                    Palette::paint_clear_icon(ui.painter(), x_rect.center(), p.muted);
                    if x_resp.clicked() {
                        dismiss = true;
                    }
                });
            });
        if dismiss {
            self.status_msg.clear();
        }
    }

    fn ui_bottom_nav(&mut self, ui: &mut Ui) {
        let p = self.pal();
        let items = [
            (Tab::Today, Icon::Home, "Today"),
            (Tab::Activity, Icon::Activity, "Activity"),
            (Tab::Sleep, Icon::Moon, "Sleep"),
            (Tab::Body, Icon::Scale, "Body"),
            (Tab::Reports, Icon::Chart, "Reports"),
        ];
        let cols = items.len();
        let avail_w = ui.available_width();
        let col_w = (avail_w / cols as f32).floor().max(56.0);

        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            for (t, icon, label) in items {
                let selected = self.tab == t;
                let fg = if selected { p.text } else { p.muted };
                let (rect, resp) =
                    ui.allocate_exact_size(Vec2::new(col_w, 56.0), Sense::click());
                if resp.hovered() && !selected {
                    let pill = rect.shrink2(Vec2::new(6.0, 5.0));
                    ui.painter().rect_filled(
                        pill,
                        Rounding::same(10.0),
                        p.text.gamma_multiply(0.06),
                    );
                }

                let icon_center = egui::pos2(rect.center().x, rect.min.y + 18.0);
                Palette::paint_icon(ui.painter(), icon, icon_center, 1.18, fg);

                let label_galley = ui.painter().layout_no_wrap(
                    label.to_string(),
                    FontId::proportional(11.5),
                    fg,
                );
                let label_pos = egui::pos2(
                    rect.center().x - label_galley.size().x * 0.5,
                    rect.min.y + 33.0,
                );
                ui.painter().galley(label_pos, label_galley, fg);

                if selected {
                    let underline = egui::Rect::from_center_size(
                        egui::pos2(rect.center().x, rect.max.y - 3.5),
                        Vec2::new(22.0, 2.5),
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
    // Today Tab (Glanceable Daily Overview)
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
                ui.horizontal(|ui| {
                    p.pill_badge(ui, "SETUP NEEDED", p.warn);
                    ui.label(
                        RichText::new(if !self.health_granted && !self.ble_granted {
                            "Grant Health Connect & Bluetooth access"
                        } else if !self.health_granted {
                            "Health Connect permission missing"
                        } else {
                            "Bluetooth scan permission missing"
                        })
                        .size(13.5)
                        .strong(),
                    );
                });
                ui.add_space(6.0);
                if p.icon_button(ui, Icon::Key, "Grant Permissions", Some(p.warn))
                    .clicked()
                {
                    self.bridge.request_permissions();
                }
            });
        }

        // Onboarding card when store is empty
        if self.store.days.is_empty() && self.store.scale.is_empty() {
            p.accent_card(ui, p.primary, |ui| {
                p.eyebrow(ui, "GET STARTED");
                ui.label(
                    RichText::new("Welcome to Health Hub")
                        .size(20.0)
                        .strong()
                        .color(p.text),
                );
                ui.add_space(2.0);
                ui.label(
                    RichText::new(
                        "Connect Google Fitbit Air (via Health Connect) and your Xiaomi Scale S400 in two quick steps, or explore with sample data.",
                    )
                    .size(13.5)
                    .color(p.muted),
                );
                ui.add_space(8.0);
                ui.horizontal_wrapped(|ui| {
                    if p.icon_button(ui, Icon::Key, "1. Permissions", Some(p.primary))
                        .clicked()
                    {
                        self.bridge.request_permissions();
                    }
                    if p.icon_button(ui, Icon::Sync, "2. Sync Fitbit Air", None)
                        .clicked()
                    {
                        self.bridge.sync_health_connect(self.sync_days_back);
                    }
                    if p.icon_button(ui, Icon::Sparkle, "Load Demo Data", None)
                        .clicked()
                    {
                        platform::populate_demo_data(&mut self.store);
                        self.save_store();
                        self.set_status(StatusLevel::Success, "Loaded 35 days of demo data.");
                    }
                });
            });
        }

        // 1. Activity & Heart Hero Card (Wabi-Sabi Ensō + 7d Sparklines)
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
                p.pill_badge(ui, &lbl, col);
                p.pill_badge(
                    ui,
                    &format!("{goal_pct:.0}% GOAL"),
                    if steps_val >= 10_000 { p.red } else { p.ink_mid },
                );
            });

            ui.add_space(10.0);
            let ring_d = 102.0_f32;
            let full_w = ui.available_width();
            let right_w = (full_w - ring_d - 12.0).max(90.0);
            let steps_lbl = day
                .steps
                .map(Self::fmt_thousands)
                .unwrap_or_else(|| "–".into());
            let dist_ex = format!(
                "{} • {}",
                day.distance_m
                    .map(|m| format!("{:.1} km", m / 1000.0))
                    .unwrap_or_else(|| "–".into()),
                day.exercise_min
                    .map(|m| format!("{m:.0}m"))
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
                ui.spacing_mut().item_spacing.x = 12.0;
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
                if p.arrow_link_button(ui, "Activity & Heart details").clicked() {
                    self.tab = Tab::Activity;
                }
            }
        });

        // 1b. Heart & Recovery 7-day Sparklines Card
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
        let rhr_delta = (rhr_series.len() >= 2).then(|| {
            rhr_series.last().unwrap() - rhr_series.first().unwrap()
        });
        let hrv_delta = (hrv_series.len() >= 2).then(|| {
            hrv_series.last().unwrap() - hrv_series.first().unwrap()
        });

        p.card(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                p.eyebrow(ui, "HEART & RECOVERY");
                p.pill_badge(ui, "7d trend", p.muted);
            });
            ui.add_space(8.0);
            Palette::two_col_row(
                ui,
                |ui| {
                    let inner_w = (ui.available_width() - 22.0).max(60.0);
                    Frame::default()
                        .fill(p.surface_alt)
                        .stroke(Stroke::new(1.0_f32, p.border_subtle))
                        .rounding(Rounding::same(10.0))
                        .inner_margin(Margin::symmetric(10.0, 8.0))
                        .show(ui, |ui| {
                            ui.set_width(inner_w);
                            ui.set_max_width(inner_w);
                            ui.horizontal_wrapped(|ui| {
                                ui.label(RichText::new("Resting HR").size(11.0).color(p.muted));
                                if let Some(d) = rhr_delta {
                                    let col = if d >= 2.0 { p.red } else { p.ink_mid };
                                    ui.label(
                                        RichText::new(format!("{d:+.0}"))
                                            .size(11.0)
                                            .strong()
                                            .color(col),
                                    );
                                }
                            });
                            ui.label(
                                RichText::new(
                                    rhr_latest
                                        .map(|v| format!("{v:.0} bpm"))
                                        .unwrap_or_else(|| "– bpm".into()),
                                )
                                .font(FontId::proportional(18.0))
                                .strong()
                                .color(p.text),
                            );
                            ui.add_space(4.0);
                            p.sparkline(ui, &rhr_series, 24.0, true);
                        });
                },
                |ui| {
                    let inner_w = (ui.available_width() - 22.0).max(60.0);
                    Frame::default()
                        .fill(p.surface_alt)
                        .stroke(Stroke::new(1.0_f32, p.border_subtle))
                        .rounding(Rounding::same(10.0))
                        .inner_margin(Margin::symmetric(10.0, 8.0))
                        .show(ui, |ui| {
                            ui.set_width(inner_w);
                            ui.set_max_width(inner_w);
                            ui.horizontal_wrapped(|ui| {
                                ui.label(RichText::new("HRV RMSSD").size(11.0).color(p.muted));
                                if let Some(d) = hrv_delta {
                                    let col = if d <= -5.0 { p.red } else { p.ink_mid };
                                    ui.label(
                                        RichText::new(format!("{d:+.0}"))
                                            .size(11.0)
                                            .strong()
                                            .color(col),
                                    );
                                }
                            });
                            ui.label(
                                RichText::new(
                                    hrv_latest
                                        .map(|v| format!("{v:.0} ms"))
                                        .unwrap_or_else(|| "– ms".into()),
                                )
                                .font(FontId::proportional(18.0))
                                .strong()
                                .color(p.text),
                            );
                            ui.add_space(4.0);
                            p.sparkline(ui, &hrv_series, 24.0, false);
                        });
                },
            );
        });

        // 2. Sleep Hero Card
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
                    p.pill_badge(ui, &lbl, p.muted);
                }
            });
            ui.add_space(4.0);
            if let Some(s) = sleep_session {
                let b = s.breakdown();
                let hrs = b.asleep_min / 60.0;
                let (goal_icon, goal_lbl, goal_col) = if (7.0..=9.0).contains(&hrs) {
                    (Some(Icon::Check), "7–9h target", p.text)
                } else if hrs >= 6.0 {
                    (None, "Slightly short", p.warn)
                } else {
                    (Some(Icon::Warn), "Short sleep", p.red)
                };
                let eff = if b.in_bed_min > 1.0 {
                    (b.asleep_min / b.in_bed_min * 100.0).clamp(0.0, 100.0)
                } else {
                    100.0
                };
                ui.horizontal_wrapped(|ui| {
                    ui.label(
                        RichText::new(reports::fmt_hours(b.asleep_min))
                            .font(FontId::proportional(28.0))
                            .strong()
                            .color(p.text),
                    );
                    p.pill_badge_icon(ui, goal_icon, goal_lbl, goal_col);
                });
                ui.add(
                    egui::Label::new(
                        RichText::new(format!(
                            "Bedtime {} • In bed {} • {:.0}% efficiency",
                            reports::fmt_clock(s.bedtime_min as f64),
                            reports::fmt_hours(b.in_bed_min),
                            eff
                        ))
                        .size(12.5)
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
                                .size(12.0)
                                .color(p.ink_mid),
                            )
                            .wrap(),
                        );
                    }
                }
                ui.add_space(8.0);
                p.sleep_stage_bar(ui, &b);
                ui.add_space(8.0);
                if p.arrow_link_button(ui, "Sleep history").clicked() {
                    self.tab = Tab::Sleep;
                }
            } else {
                ui.label(
                    RichText::new("No sleep session recorded yet.")
                        .size(13.5)
                        .color(p.muted),
                );
            }
        });

        // 3. Xiaomi S400 Scale Hero Card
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
                p.eyebrow(ui, "BODY COMPOSITION • XIAOMI S400");
                let resp = if self.bridge.scanning {
                    p.icon_button(ui, Icon::Stop, "Scanning…", Some(p.red))
                } else {
                    p.icon_button(ui, Icon::Radar, "Scan Scale", None)
                };
                if resp.clicked() {
                    let next = !self.bridge.scanning;
                    self.bridge.set_ble_scanning(next);
                }
            });

            if self.bridge.scanning {
                ui.add_space(2.0);
                p.pill_badge(
                    ui,
                    "BLE active — step on your S400 barefoot",
                    p.red,
                );
            }

            if let Some(m) = latest_meas {
                let c = bodycomp::compute(&m, &profile, age);
                ui.add_space(6.0);
                ui.horizontal_wrapped(|ui| {
                    ui.label(
                        RichText::new(format!("{:.1} kg", c.weight_kg))
                            .font(FontId::proportional(29.0))
                            .strong()
                            .color(p.text),
                    );
                    if let Some(prev) = prev_meas {
                        let diff = c.weight_kg - prev.weight_kg;
                        let delta_col = if diff.abs() < 0.2 {
                            p.muted
                        } else {
                            p.red
                        };
                        p.pill_badge(ui, &format!("{diff:+.1} kg vs prev"), delta_col);
                    }
                    ui.label(
                        RichText::new(Self::fmt_short_time(m.time_ms))
                            .size(12.0)
                            .color(p.muted),
                    );
                });

                ui.add_space(6.0);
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
                    egui::Label::new(RichText::new(summary_line).size(12.5).color(p.ink_mid))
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
                if p.arrow_link_button(ui, "All body metrics & log").clicked() {
                    self.tab = Tab::Body;
                }
            } else {
                ui.add_space(4.0);
                ui.label(
                    RichText::new("No weigh-ins yet. Tap 'Scan Scale' above or log manually.")
                        .size(13.5)
                        .color(p.muted),
                );
                ui.add_space(6.0);
                if p.arrow_link_button(ui, "Open Body & Scale").clicked() {
                    self.tab = Tab::Body;
                }
            }
        });

        // 4. Top Insights
        let report = self.get_report(Period::Week);
        if !report.recommendations.is_empty() {
            p.section_header(ui, "Top Insights", Some("• Last 7 days"));
            for r in report.recommendations.iter().take(2) {
                p.recommendation_card(ui, r);
            }
            if p.arrow_link_button(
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

    /// Updates a chart's selected point index when the user touches or slides on the plot.
    fn update_chart_touch_selection(
        ui: &Ui,
        plot_resp: &egui_plot::PlotResponse<()>,
        len: usize,
        selected: &mut Option<usize>,
    ) -> usize {
        if len == 0 {
            return 0;
        }
        let touching = ui.ctx().input(|i| i.pointer.any_down() || i.pointer.any_pressed());
        if touching {
            if let Some(pos) = ui.ctx().pointer_latest_pos() {
                if plot_resp.response.rect.contains(pos) {
                    let pt = plot_resp.transform.value_from_position(pos);
                    let idx = pt.x.round().clamp(0.0, (len - 1) as f64) as usize;
                    if *selected != Some(idx) {
                        *selected = Some(idx);
                        ui.ctx().request_repaint();
                    }
                }
            }
        }
        selected.map(|i| i.min(len - 1)).unwrap_or(len - 1)
    }

    // -----------------------------------------------------------------------
    // Activity Tab
    // -----------------------------------------------------------------------

    fn ui_activity(&mut self, ui: &mut Ui) {
        let p = self.pal();
        p.section_header(ui, "Activity & Heart", Some("• Google Fitbit Air"));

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

        // 14-day KPI overview strip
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
            ui.add_space(6.0);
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

            Palette::two_col_row(
                ui,
                |ui| p.kpi_tile(ui, "Avg Steps / Day", &s_val, None),
                |ui| p.kpi_tile(ui, "10k Goal Days", &g_val, None),
            );
            ui.add_space(8.0);
            Palette::two_col_row(
                ui,
                |ui| p.kpi_tile(ui, "Avg Resting HR", &r_val, None),
                |ui| p.kpi_tile(ui, "Avg HRV (RMSSD)", &h_val, None),
            );
        });

        // Daily Steps Chart (Last 14 Days)
        p.card(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new("Daily Steps (14d)").size(15.5).strong());
                ui.label(
                    RichText::new("• Touch chart to inspect")
                        .size(11.5)
                        .color(p.muted),
                );
            });
            p.legend_dots(
                ui,
                &[
                    (">=10k goal", p.text),
                    ("7.5k–10k", p.ink_mid),
                    ("<7.5k", p.track),
                    ("Selected", p.red),
                ],
            );

            let sel_steps = self
                .selected_steps_idx
                .map(|i| i.min(steps_slice.len().saturating_sub(1)))
                .unwrap_or_else(|| steps_slice.len().saturating_sub(1));

            let bars: Vec<Bar> = steps_slice
                .iter()
                .enumerate()
                .map(|(i, d)| {
                    let s = d.steps.unwrap_or(0) as f64;
                    let is_sel = i == sel_steps;
                    let base_col = if s >= 10_000.0 {
                        p.text
                    } else if s >= 7_500.0 {
                        p.ink_mid
                    } else {
                        p.track
                    };
                    Bar::new(i as f64, s)
                        .width(0.62)
                        .fill(if is_sel { p.red } else { base_col })
                })
                .collect();

            let plot_w = ui.available_width().max(200.0);
            let plot_resp = Plot::new("steps_plot")
                .width(plot_w)
                .height(170.0)
                .allow_zoom(false)
                .allow_drag(false)
                .allow_scroll(false)
                .show_x(false)
                .show_y(false)
                .show_grid([false, true])
                .show_axes([false, true])
                .label_formatter(|_, _| String::new())
                .show(ui, |plot_ui| {
                    plot_ui.hline(
                        HLine::new(10_000.0)
                            .color(p.red.gamma_multiply(0.45))
                            .width(1.2_f32),
                    );
                    plot_ui.bar_chart(BarChart::new(bars));
                    plot_ui.vline(
                        VLine::new(sel_steps as f64)
                            .color(p.red.gamma_multiply(0.45))
                            .width(1.5_f32),
                    );
                });

            let active_idx = Self::update_chart_touch_selection(
                ui,
                &plot_resp,
                steps_slice.len(),
                &mut self.selected_steps_idx,
            );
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

        // Heart & Recovery Chart (filtered cleanly per selected metric)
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
                ui.label(RichText::new("Heart & Recovery (21d)").size(15.5).strong());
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
                let sel_heart = self
                    .selected_heart_idx
                    .map(|i| i.min(heart_slice.len() - 1))
                    .unwrap_or(heart_slice.len() - 1);

                let pts_vec: Vec<[f64; 2]> = heart_slice
                    .iter()
                    .enumerate()
                    .filter_map(|(i, d)| {
                        let val = if self.heart_show_hrv {
                            d.hrv_rmssd
                        } else {
                            d.resting_hr
                        };
                        val.map(|v| [i as f64, v])
                    })
                    .collect();

                let sel_pt: Vec<[f64; 2]> = pts_vec
                    .iter()
                    .copied()
                    .filter(|pt| (pt[0] - sel_heart as f64).abs() < 0.5)
                    .collect();

                let line_col = if self.heart_show_hrv {
                    p.ink_mid
                } else {
                    p.text
                };

                let plot_w = ui.available_width().max(200.0);
                let plot_resp = Plot::new("heart_plot")
                    .width(plot_w)
                    .height(165.0)
                    .allow_zoom(false)
                    .allow_drag(false)
                    .allow_scroll(false)
                    .show_x(false)
                    .show_y(false)
                    .show_grid([false, true])
                    .show_axes([false, true])
                    .label_formatter(|_, _| String::new())
                    .show(ui, |plot_ui| {
                        plot_ui.line(
                            Line::new(PlotPoints::from(pts_vec.clone()))
                                .color(line_col)
                                .width(2.2_f32),
                        );
                        plot_ui.points(
                            Points::new(PlotPoints::from(pts_vec))
                                .color(line_col)
                                .radius(3.4_f32),
                        );
                        plot_ui.vline(
                            VLine::new(sel_heart as f64)
                                .color(p.red.gamma_multiply(0.45))
                                .width(1.5_f32),
                        );
                        if !sel_pt.is_empty() {
                            plot_ui.points(
                                Points::new(PlotPoints::from(sel_pt))
                                    .color(p.red)
                                    .radius(6.2_f32),
                            );
                        }
                    });

                let active_idx = Self::update_chart_touch_selection(
                    ui,
                    &plot_resp,
                    heart_slice.len(),
                    &mut self.selected_heart_idx,
                );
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
        for d in days.iter().rev().take(14) {
            let steps_col = match d.steps {
                Some(s) if s >= 10_000 => p.good,
                Some(s) if s >= 7_500 => p.primary,
                _ => p.muted,
            };
            p.card(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.label(
                        RichText::new(Self::fmt_weekday_date(d.date))
                            .size(15.0)
                            .strong(),
                    );
                    p.pill_badge(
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
                ui.add_space(2.0);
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
                ui.label(RichText::new(line1).size(12.5).color(p.muted));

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
                ui.label(RichText::new(line2).size(12.5).color(p.info));
            });
        }
    }

    // -----------------------------------------------------------------------
    // Sleep Tab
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

        let recent: Vec<_> = self
            .store
            .sleep
            .iter()
            .rev()
            .take(14)
            .cloned()
            .collect::<Vec<_>>()
            .into_iter()
            .rev()
            .collect();

        // 14-night KPI summary card
        let asleep_mins: Vec<f64> = recent.iter().map(|s| s.breakdown().asleep_min).collect();
        let avg_asleep = (!asleep_mins.is_empty())
            .then(|| asleep_mins.iter().sum::<f64>() / asleep_mins.len() as f64);
        let target_nights = asleep_mins
            .iter()
            .filter(|&&m| (420.0..=540.0).contains(&m))
            .count();
        let effs: Vec<f64> = recent
            .iter()
            .filter_map(|s| {
                let b = s.breakdown();
                (b.in_bed_min > 1.0).then_some((b.asleep_min / b.in_bed_min * 100.0).min(100.0))
            })
            .collect();
        let avg_eff = (!effs.is_empty()).then(|| effs.iter().sum::<f64>() / effs.len() as f64);
        // Circular average for bedtime (minutes shifted relative to 18:00)
        let bed_mins: Vec<f64> = recent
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
            ui.add_space(6.0);
            let a_val = avg_asleep
                .map(reports::fmt_hours)
                .unwrap_or_else(|| "–".into());
            let t_val = format!("{target_nights} / {}", recent.len());
            let b_val = avg_bed
                .map(reports::fmt_clock)
                .unwrap_or_else(|| "–".into());
            let e_val = avg_eff
                .map(|v| format!("{v:.0}%"))
                .unwrap_or_else(|| "–".into());

            Palette::two_col_row(
                ui,
                |ui| p.kpi_tile(ui, "Avg Asleep", &a_val, None),
                |ui| p.kpi_tile(ui, "7–9h Target Nights", &t_val, None),
            );
            ui.add_space(8.0);
            Palette::two_col_row(
                ui,
                |ui| p.kpi_tile(ui, "Avg Bedtime", &b_val, None),
                |ui| p.kpi_tile(ui, "Avg Efficiency", &e_val, None),
            );
        });

        p.card(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new("Sleep Duration (14 Nights)").size(15.5).strong());
                ui.label(
                    RichText::new("• Touch chart to inspect")
                        .size(11.5)
                        .color(p.muted),
                );
            });
            p.legend_dots(
                ui,
                &[
                    ("7–9h target", p.text),
                    ("6–7h", p.ink_mid),
                    ("<6h", p.track),
                    ("Selected", p.red),
                ],
            );

            let sel_sleep = self
                .selected_sleep_idx
                .map(|i| i.min(recent.len().saturating_sub(1)))
                .unwrap_or_else(|| recent.len().saturating_sub(1));

            let bars: Vec<Bar> = recent
                .iter()
                .enumerate()
                .map(|(i, s)| {
                    let hrs = s.breakdown().asleep_min / 60.0;
                    let is_sel = i == sel_sleep;
                    let base_col = if (7.0..=9.0).contains(&hrs) {
                        p.text
                    } else if hrs >= 6.0 {
                        p.ink_mid
                    } else {
                        p.track
                    };
                    Bar::new(i as f64, hrs)
                        .width(0.62)
                        .fill(if is_sel { p.red } else { base_col })
                })
                .collect();

            let plot_w = ui.available_width().max(200.0);
            let plot_resp = Plot::new("sleep_plot")
                .width(plot_w)
                .height(170.0)
                .allow_zoom(false)
                .allow_drag(false)
                .allow_scroll(false)
                .show_x(false)
                .show_y(false)
                .show_grid([false, true])
                .show_axes([false, true])
                .label_formatter(|_, _| String::new())
                .show(ui, |plot_ui| {
                    plot_ui.hline(
                        HLine::new(7.0)
                            .color(p.red.gamma_multiply(0.45))
                            .width(1.2_f32),
                    );
                    plot_ui.hline(
                        HLine::new(9.0)
                            .color(p.muted.gamma_multiply(0.35))
                            .width(1.0_f32),
                    );
                    plot_ui.bar_chart(BarChart::new(bars));
                    plot_ui.vline(
                        VLine::new(sel_sleep as f64)
                            .color(p.red.gamma_multiply(0.45))
                            .width(1.5_f32),
                    );
                });

            let active_idx = Self::update_chart_touch_selection(
                ui,
                &plot_resp,
                recent.len(),
                &mut self.selected_sleep_idx,
            );
            if let Some(s) = recent.get(active_idx) {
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
                p.good
            } else if hrs >= 6.0 {
                p.primary
            } else {
                p.warn
            };

            p.card(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.label(
                        RichText::new(Self::fmt_weekday_date(s.date))
                            .size(15.0)
                            .strong(),
                    );
                    p.pill_badge(ui, &reports::fmt_hours(b.asleep_min), dur_col);
                    p.pill_badge(ui, &format!("{eff:.0}% eff."), p.muted);
                });
                ui.label(
                    RichText::new(format!(
                        "Bedtime {} • Total in bed {}",
                        reports::fmt_clock(s.bedtime_min as f64),
                        reports::fmt_hours(b.in_bed_min)
                    ))
                    .size(12.5)
                    .color(p.muted),
                );
                ui.add_space(6.0);
                p.sleep_stage_bar(ui, &b);
            });
        }
    }

    // -----------------------------------------------------------------------
    // Body (Xiaomi S400) Tab
    // -----------------------------------------------------------------------

    fn ui_body(&mut self, ui: &mut Ui) {
        let p = self.pal();
        let today = Local::now().date_naive();
        let profile = self.store.profile();
        let age = profile.age_on(today);

        p.section_header(ui, "Body & Scale", Some("• Xiaomi S400"));

        // Live BLE card + Manual Weigh-in
        p.card(ui, |ui| {
            p.eyebrow(ui, "WEIGH-IN");
            ui.add_space(4.0);
            ui.horizontal_wrapped(|ui| {
                let scan_resp = if self.bridge.scanning {
                    p.icon_button(ui, Icon::Stop, "Stop Scale Scan", Some(p.good))
                } else {
                    p.icon_button(ui, Icon::Radar, "Start Scale Scan", Some(p.primary))
                };
                if scan_resp.clicked() {
                    let next = !self.bridge.scanning;
                    self.bridge.set_ble_scanning(next);
                }

                if self.store.settings.bindkey.trim().len() != 32
                    && p.icon_button(ui, Icon::Key, "Set Bindkey", Some(p.warn))
                        .clicked()
                {
                    self.tab = Tab::Settings;
                }
            });

            if self.bridge.scanning {
                ui.add_space(4.0);
                p.pill_badge(ui, "Listening for S400 — step on barefoot", p.good);
            }

            if self.store.settings.bindkey.trim().len() != 32 {
                ui.add_space(4.0);
                ui.add(
                    egui::Label::new(
                        RichText::new(
                            "Paste your 32-character BLE bindkey in Settings to decrypt live S400 broadcasts.",
                        )
                        .size(12.5)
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
                        .size(12.5)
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
                    if p.icon_button(ui, Icon::Plus, "Save Weigh-in", Some(p.primary))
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

                    if p.icon_button(ui, Icon::Sparkle, "Simulate S400", None)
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
            p.section_header(ui, "Latest Body Composition", None);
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

            // When Body Fat (%) is active, only include measurements that actually have body fat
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
                    ui.label(RichText::new("Scale Trend").size(15.5).strong());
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
                    let sel_body = self
                        .selected_body_idx
                        .map(|i| i.min(plot_items.len() - 1))
                        .unwrap_or(plot_items.len() - 1);

                    let pts_vec: Vec<[f64; 2]> = plot_items
                        .iter()
                        .enumerate()
                        .filter_map(|(i, (m, c))| {
                            let y = if self.body_show_bf {
                                c.body_fat_pct? as f64
                            } else {
                                m.weight_kg as f64
                            };
                            Some([i as f64, y])
                        })
                        .collect();

                    let sel_pt: Vec<[f64; 2]> = pts_vec
                        .iter()
                        .copied()
                        .filter(|pt| (pt[0] - sel_body as f64).abs() < 0.5)
                        .collect();

                    let line_col = if self.body_show_bf {
                        p.ink_mid
                    } else {
                        p.text
                    };

                    let plot_w = ui.available_width().max(200.0);
                    let plot_resp = Plot::new("body_plot")
                        .width(plot_w)
                        .height(165.0)
                        .allow_zoom(false)
                        .allow_drag(false)
                        .allow_scroll(false)
                        .show_x(false)
                        .show_y(false)
                        .show_grid([false, true])
                        .show_axes([false, true])
                        .label_formatter(|_, _| String::new())
                        .show(ui, |plot_ui| {
                            plot_ui.line(
                                Line::new(PlotPoints::from(pts_vec.clone()))
                                    .color(line_col)
                                    .width(2.2_f32),
                            );
                            plot_ui.points(
                                Points::new(PlotPoints::from(pts_vec))
                                    .color(line_col)
                                    .radius(3.6_f32),
                            );
                            plot_ui.vline(
                                VLine::new(sel_body as f64)
                                    .color(p.red.gamma_multiply(0.45))
                                    .width(1.5_f32),
                            );
                            if !sel_pt.is_empty() {
                                plot_ui.points(
                                    Points::new(PlotPoints::from(sel_pt))
                                        .color(p.red)
                                        .radius(6.5_f32),
                                );
                            }
                        });

                    let active_idx = Self::update_chart_touch_selection(
                        ui,
                        &plot_resp,
                        plot_items.len(),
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

            p.section_header(ui, "Weigh-in History", Some("• Last 20"));
            let mut to_delete = None;
            for m in self.store.scale.iter().rev().take(20) {
                let c = bodycomp::compute(m, &profile, age);
                let dt = Self::fmt_short_time(m.time_ms);
                let (src_lbl, src_col) = match m.source {
                    MeasurementSource::ScaleBle => ("S400", p.red),
                    MeasurementSource::Manual => ("Manual", p.ink_mid),
                    MeasurementSource::HealthConnect => ("HC", p.muted),
                };
                let confirming = self.confirm_delete_scale_ts == Some(m.time_ms);

                p.card(ui, |ui| {
                    let row_w = ui.available_width();
                    let right_w = if confirming { 142.0 } else { 36.0 };
                    let left_w = (row_w - right_w - 6.0).max(120.0);
                    ui.horizontal(|ui| {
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
                                            .size(17.5)
                                            .strong()
                                            .color(p.text),
                                    );
                                    if let Some(bf) = c.body_fat_pct {
                                        ui.label(
                                            RichText::new(format!("• {bf:.1}%"))
                                                .size(15.0)
                                                .strong()
                                                .color(p.primary),
                                        );
                                    }
                                    p.pill_badge(ui, src_lbl, src_col);
                                });
                            },
                        );
                        ui.allocate_ui_with_layout(
                            Vec2::new(right_w, 0.0),
                            Layout::right_to_left(Align::Center),
                            |ui| {
                                ui.set_max_width(right_w);
                                if confirming {
                                    if p.trash_button(ui, "Delete").clicked() {
                                        to_delete = Some(m.time_ms);
                                        self.confirm_delete_scale_ts = None;
                                    }
                                    if ui.button(RichText::new("Cancel").size(12.5)).clicked() {
                                        self.confirm_delete_scale_ts = None;
                                    }
                                } else if p.delete_icon_button(ui).clicked() {
                                    self.confirm_delete_scale_ts = Some(m.time_ms);
                                }
                            },
                        );
                    });
                    ui.label(RichText::new(dt).size(12.0).color(p.muted));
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
                            .size(12.5)
                            .color(p.muted),
                        )
                        .wrap(),
                    );
                });
            }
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
                                p.pill_badge(ui, &dt, p.muted);
                                if let Some(pm) = prev {
                                    let diff = c.weight_kg - pm.weight_kg;
                                    let col = if diff.abs() < 0.2 {
                                        p.muted
                                    } else {
                                        p.red
                                    };
                                    p.pill_badge(ui, &format!("{diff:+.1} kg"), col);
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
                                .font(FontId::proportional(30.0))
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
                            p.pill_badge(ui, &dt, p.muted);
                            if let Some(pm) = prev {
                                let diff = c.weight_kg - pm.weight_kg;
                                let col = if diff.abs() < 0.2 {
                                    p.muted
                                } else {
                                    p.red
                                };
                                ui.add_space(4.0);
                                p.pill_badge(ui, &format!("{diff:+.1} kg vs prev"), col);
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

            ui.add_space(10.0);

            let lean_val = c
                .lean_mass_kg
                .map(|v| format!("{v:.1} kg"))
                .unwrap_or_else(|| "–".into());
            let water_val = c
                .water_pct
                .map(|v| format!("{v:.1} %"))
                .unwrap_or_else(|| "–".into());
            Palette::two_col_row(
                ui,
                |ui| p.kpi_tile(ui, "Lean Mass", &lean_val, None),
                |ui| p.kpi_tile(ui, "Body Water", &water_val, None),
            );
            ui.add_space(8.0);

            let bmr_val = c
                .bmr_kcal
                .map(|v| format!("{v:.0} kcal"))
                .unwrap_or_else(|| "–".into());
            let bone_prot_val = format!(
                "{} / {}",
                c.bone_mass_kg
                    .map(|v| format!("{v:.2} kg"))
                    .unwrap_or_else(|| "–".into()),
                c.protein_pct
                    .map(|v| format!("{v:.1}%"))
                    .unwrap_or_else(|| "–".into())
            );
            Palette::two_col_row(
                ui,
                |ui| p.kpi_tile(ui, "BMR (Daily Base)", &bmr_val, None),
                |ui| p.kpi_tile(ui, "Bone / Protein", &bone_prot_val, None),
            );

            ui.add_space(8.0);
            let mut footer = format!(
                "Scale HR: {} • Metabolic age: {}",
                m.heart_rate
                    .map(|h| format!("{h} bpm"))
                    .unwrap_or_else(|| "–".into()),
                c.metabolic_age
                    .map(|a| format!("{a:.0} yrs"))
                    .unwrap_or_else(|| "–".into())
            );
            if let (Some(z1), Some(z2)) = (m.impedance_low, m.impedance_high) {
                footer.push_str(&format!(" • {z1:.0}/{z2:.0} Ω"));
            } else if let Some(z1) = m.impedance_low {
                footer.push_str(&format!(" • {z1:.0} Ω"));
            }
            ui.add(egui::Label::new(RichText::new(footer).size(12.0).color(p.muted)).wrap());
        });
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
                if p.icon_button(ui, Icon::Clipboard, "Copy", None).clicked() {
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
                        .size(12.5)
                        .color(p.muted),
                );
                let (arrow_rect, _) =
                    ui.allocate_exact_size(Vec2::new(14.0, 14.0), Sense::hover());
                Palette::paint_arrow_right(ui.painter(), arrow_rect.center(), p.primary);
                ui.label(
                    RichText::new(report.end.to_string())
                        .size(12.5)
                        .color(p.muted),
                );
            });
        });

        let report = self.get_report(self.report_period);
        for n in &report.notes {
            p.accent_card(ui, p.warn, |ui| {
                ui.add(egui::Label::new(RichText::new(n).size(12.5).color(p.warn)).wrap());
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
                                        RichText::new(&st.label).size(13.0).color(p.muted),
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
                                            .size(14.0)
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
                                        p.pill_badge(ui, chg, chg_col);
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
            egui::Label::new(RichText::new(reports::DISCLAIMER).size(12.0).color(p.muted)).wrap(),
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
                ui.label(RichText::new("Health Connect (Fitbit Air)").size(13.5));
                let (icon, lbl, col) = if !self.hc_available {
                    (None, "Unavailable", p.alert)
                } else if self.health_granted {
                    (Some(Icon::Check), "Granted", p.good)
                } else {
                    (None, "Not Granted", p.warn)
                };
                p.pill_badge_icon(ui, icon, lbl, col);
            });

            ui.add_space(4.0);
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(8.0, 4.0);
                ui.label(RichText::new("Bluetooth LE (Xiaomi S400)").size(13.5));
                let (icon, lbl, col) = if self.ble_granted {
                    (Some(Icon::Check), "Granted", p.good)
                } else {
                    (None, "Not Granted", p.warn)
                };
                p.pill_badge_icon(ui, icon, lbl, col);
            });

            ui.add_space(6.0);
            ui.horizontal_wrapped(|ui| {
                if p.icon_button(ui, Icon::Key, "Manage Permissions", Some(p.primary))
                    .clicked()
                {
                    self.bridge.request_permissions();
                    self.bridge.check_permissions();
                }
                if p.icon_button(ui, Icon::Sync, "Refresh", None).clicked() {
                    self.bridge.check_permissions();
                }
            });

            ui.add_space(6.0);
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(8.0, 4.0);
                ui.label(RichText::new("Sync window:").size(13.5).color(p.muted));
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
                let (icon, lbl, col) = if valid_hex {
                    (Some(Icon::Check), "32/32 valid".to_string(), p.good)
                } else {
                    (None, format!("{len}/32 hex"), p.warn)
                };
                p.pill_badge_icon(ui, icon, &lbl, col);
            });
            ui.add(
                egui::Label::new(
                    RichText::new(
                        "Copy your 32-character S400 BLE bindkey onto your clipboard, then tap 'Paste Key':",
                    )
                    .size(12.5)
                    .color(p.muted),
                )
                .wrap(),
            );
            ui.add_space(4.0);

            ui.horizontal_wrapped(|ui| {
                if p.icon_button(ui, Icon::Clipboard, "Paste Key", Some(p.primary))
                    .clicked()
                {
                    self.bridge.paste_from_system(ClipboardTarget::Bindkey);
                }
                if p.clear_button(ui, "Clear").clicked() {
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
                    .size(12.5)
                    .color(p.muted),
                )
                .wrap(),
            );
            ui.horizontal_wrapped(|ui| {
                if p.icon_button(ui, Icon::Clipboard, "Paste MAC", None)
                    .clicked()
                {
                    self.bridge.paste_from_system(ClipboardTarget::ScaleMac);
                }
                if p.clear_button(ui, "Clear").clicked() {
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
            if p.icon_button(
                ui,
                Icon::Check,
                "Save Profile & Scale Settings",
                Some(p.primary),
            )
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
                ui.label(RichText::new("Theme:").size(13.5).color(p.muted));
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
                if p.icon_button(ui, Icon::Sparkle, "Load Demo Data", None)
                    .clicked()
                {
                    platform::populate_demo_data(&mut self.store);
                    self.save_store();
                    self.set_status(StatusLevel::Success, "Loaded 35 days of demo data.");
                }

                if self.confirm_clear_data {
                    if p.trash_button(ui, "Confirm Clear All").clicked() {
                        self.store.days.clear();
                        self.store.sleep.clear();
                        self.store.scale.clear();
                        self.store.last_sync_ms = None;
                        self.confirm_clear_data = false;
                        self.save_store();
                        self.set_status(StatusLevel::Warn, "Cleared all stored health data.");
                    }
                    if ui.button(RichText::new("Cancel").size(13.0)).clicked() {
                        self.confirm_clear_data = false;
                    }
                } else if p.trash_button(ui, "Clear All Data").clicked() {
                    self.confirm_clear_data = true;
                }
            });

            ui.add_space(4.0);
            ui.add(
                egui::Label::new(
                    RichText::new(
                        "100% local health storage (health_hub_store.json) • Network access occurs only when you manually tap Check for Updates.",
                    )
                    .size(12.0)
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
                p.pill_badge(ui, &badge_txt, badge_col);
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
                        .size(12.0)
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
                if p.icon_button(ui, Icon::Sync, check_lbl, None).clicked()
                    && !self.update_checking
                {
                    self.update_checking = true;
                    self.set_status(StatusLevel::Info, "Checking GitHub for updates…");
                    self.bridge.check_for_updates();
                }

                if p.icon_button(ui, Icon::ExternalLink, "Releases", None)
                    .clicked()
                {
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
                        egui::Label::new(
                            RichText::new(title).size(13.5).strong().color(p.text),
                        )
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
                            if p.icon_button(ui, Icon::Download, "Download APK", Some(p.red))
                                .clicked()
                            {
                                self.bridge.open_url(apk_url.clone());
                            }
                        }
                        if p.icon_button(ui, Icon::ExternalLink, "View Release", None)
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
                        top: 6.0,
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
                                    Tab::Activity => self.ui_activity(ui),
                                    Tab::Sleep => self.ui_sleep(ui),
                                    Tab::Body => self.ui_body(ui),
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

    fn assert_tabs_fit_s25_ultra(ctx: &egui::Context, raw: &egui::RawInput, app: &mut HealthHubApp, label: &str) {
        let mut failed_tabs = Vec::new();
        for tab in [
            Tab::Today,
            Tab::Activity,
            Tab::Sleep,
            Tab::Body,
            Tab::Reports,
            Tab::Settings,
        ] {
            app.tab = tab;
            // Run 2 passes for layout stabilization
            let _ = ctx.run(raw.clone(), |c| app.render_frame(c));
            let out = ctx.run(raw.clone(), |c| app.render_frame(c));
            let mut max_content_x = 0.0_f32;
            let mut min_content_x = 411.4_f32;
            let mut overflows = 0usize;
            for cs in &out.shapes {
                let bb = cs.shape.visual_bounding_rect();
                // TopBottomPanel's 1dp horizontal seam hairline spans 0..411.4 with +/-0.5 stroke expansion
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
                            "  [{label} {tab:?}] OVERFLOW bb=({:.1}..{:.1}, {:.1}..{:.1}) clip=({:.1}..{:.1})",
                            bb.min.x, bb.max.x, bb.min.y, bb.max.y, cs.clip_rect.min.x, cs.clip_rect.max.x
                        );
                    }
                }
            }
            println!(
                "[{label}] TAB {tab:?}: shapes={}, min_x={min_content_x:.1}, max_x={max_content_x:.1}, overflows={overflows}",
                out.shapes.len()
            );
            if overflows > 0 || max_content_x > 411.4 {
                failed_tabs.push(format!("{tab:?}(max_x={max_content_x:.1}, overflows={overflows})"));
            }
        }
        assert!(
            failed_tabs.is_empty(),
            "[{label}] Overflowed S25 Ultra screen (411.4dp): {}",
            failed_tabs.join(", ")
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

        // Prime fonts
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
            dark_mode: true,
            status_msg: "Synced 30 days, 29 sleep sessions".into(),
            status_level: StatusLevel::Success,
            health_granted: true,
            ble_granted: true,
            hc_available: true,
            sync_days_back: 30,
            last_ble_poll: Instant::now(),
            last_seen_mac: Some(("8C:D0:B2:F6:BE:EF".into(), -58)),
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
            heart_show_hrv: false,
            body_show_bf: false,
            confirm_delete_scale_ts: latest_scale_ts,
            confirm_clear_data: false,
            did_initial_sync: false,
            update_checking: false,
            update_result: Some(Ok(UpdateCheckOutcome::UpdateAvailable {
                current: "0.3.0".into(),
                release: platform::ReleaseInfo {
                    tag_name: "v0.3.1".into(),
                    version: "0.3.1".into(),
                    name: "Health Hub v0.3.1".into(),
                    body: "Improved Wabi-Sabi graphics and BLE reliability.".into(),
                    html_url: platform::GITHUB_RELEASES_URL.into(),
                    apk_download_url: Some(
                        "https://github.com/carlesaguilarr/Health-hub/releases/download/v0.3.1/HealthHub.apk"
                            .into(),
                    ),
                    published_at: "2026-12-15T18:00:00Z".into(),
                },
            })),
        };
        app.apply_theme(&ctx);
        assert_tabs_fit_s25_ultra(&ctx, &raw, &mut app, "demo_dark");

        // 2. Populated store in light mode
        app.dark_mode = false;
        app.apply_theme(&ctx);
        assert_tabs_fit_s25_ultra(&ctx, &raw, &mut app, "demo_light");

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
        assert_tabs_fit_s25_ultra(&ctx, &raw, &mut app, "empty");
    }
}
