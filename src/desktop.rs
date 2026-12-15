#[cfg(windows)]
use crate::ecoguard::{self, ProtectedApp};
use crate::{
    engine::{self, Command, Snapshot},
    prefs::{self, Preferences, ThemeMode},
    rules::Rule,
    tools::{AwakeMode, QuickAction},
};
use eframe::egui::{
    self, Color32, CornerRadius, Frame, Margin, RichText, Shadow, Stroke, Vec2, ViewportCommand,
};
use std::sync::mpsc::{Receiver, Sender};

thread_local! {
    static DARK: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

fn themed(light: [u8; 3], dark: [u8; 3]) -> Color32 {
    let c = if DARK.with(|v| v.get()) { dark } else { light };
    Color32::from_rgb(c[0], c[1], c[2])
}

fn is_dark() -> bool {
    DARK.with(|v| v.get())
}

fn bg() -> Color32 {
    themed([242, 245, 250], [13, 17, 25])
}
fn sidebar_bg() -> Color32 {
    themed([255, 255, 255], [18, 23, 35])
}
fn panel() -> Color32 {
    themed([255, 255, 255], [23, 30, 46])
}
fn surface_alt() -> Color32 {
    themed([244, 247, 252], [29, 37, 56])
}
fn border() -> Color32 {
    themed([220, 227, 240], [37, 48, 72])
}
fn accent() -> Color32 {
    themed([49, 88, 216], [91, 134, 255])
}
fn primary_fill() -> Color32 {
    themed([49, 88, 216], [67, 110, 242])
}
fn primary_text() -> Color32 {
    Color32::WHITE
}
fn smart_bg() -> Color32 {
    themed([235, 241, 255], [23, 34, 58])
}
fn smart_border() -> Color32 {
    themed([190, 208, 250], [49, 73, 122])
}
fn emerald() -> Color32 {
    themed([19, 154, 99], [44, 201, 138])
}
fn emerald_bg() -> Color32 {
    themed([235, 249, 241], [20, 42, 35])
}
fn emerald_border() -> Color32 {
    themed([179, 230, 201], [34, 84, 64])
}
#[cfg(windows)]
fn whatsapp_green() -> Color32 {
    themed([22, 158, 78], [37, 211, 102])
}
fn amber() -> Color32 {
    themed([196, 118, 10], [244, 169, 56])
}
fn amber_bg() -> Color32 {
    themed([254, 246, 230], [46, 36, 20])
}
fn amber_border() -> Color32 {
    themed([238, 210, 156], [94, 72, 32])
}
fn coral() -> Color32 {
    themed([209, 60, 68], [239, 100, 107])
}
fn coral_bg() -> Color32 {
    themed([253, 238, 239], [52, 25, 29])
}
fn coral_border() -> Color32 {
    themed([240, 188, 191], [108, 44, 49])
}
fn text_color() -> Color32 {
    themed([18, 28, 48], [237, 242, 251])
}
fn muted() -> Color32 {
    themed([90, 107, 132], [143, 158, 184])
}
fn button_bg() -> Color32 {
    themed([239, 243, 249], [31, 40, 61])
}
fn hover_bg() -> Color32 {
    themed([226, 234, 248], [41, 53, 80])
}
fn selected_bg() -> Color32 {
    themed([220, 231, 253], [38, 56, 94])
}

fn apply_theme(ctx: &egui::Context, dark: bool) {
    DARK.with(|v| v.set(dark));
    ctx.set_theme(if dark {
        egui::Theme::Dark
    } else {
        egui::Theme::Light
    });
    let mut v = if dark {
        egui::Visuals::dark()
    } else {
        egui::Visuals::light()
    };
    v.panel_fill = bg();
    v.window_fill = panel();
    v.extreme_bg_color = surface_alt();
    v.faint_bg_color = surface_alt();
    v.override_text_color = Some(text_color());
    v.widgets.noninteractive.bg_fill = panel();
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, border());
    v.widgets.inactive.bg_fill = button_bg();
    v.widgets.inactive.weak_bg_fill = button_bg();
    v.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, border());
    v.widgets.hovered.bg_fill = hover_bg();
    v.widgets.hovered.weak_bg_fill = hover_bg();
    v.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, accent());
    v.widgets.hovered.expansion = 0.0;
    v.widgets.active.bg_fill = selected_bg();
    v.widgets.active.expansion = 0.0;
    v.widgets.inactive.corner_radius = CornerRadius::same(8);
    v.widgets.hovered.corner_radius = CornerRadius::same(8);
    v.widgets.active.corner_radius = CornerRadius::same(8);
    v.selection.bg_fill = selected_bg();
    v.selection.stroke = Stroke::new(1.0_f32, accent());
    ctx.set_visuals(v);
}

fn resolve_dark(ctx: &egui::Context, mode: ThemeMode) -> bool {
    #[cfg(feature = "preview-capture")]
    if let Ok(override_theme) = std::env::var("PULSE_PREVIEW_THEME") {
        if override_theme.eq_ignore_ascii_case("light") {
            return false;
        }
        if override_theme.eq_ignore_ascii_case("dark") {
            return true;
        }
    }
    match mode {
        ThemeMode::Dark => true,
        ThemeMode::Light => false,
        ThemeMode::System => ctx
            .system_theme()
            .map(|t| t == egui::Theme::Dark)
            .unwrap_or_else(system_fallback),
    }
}

#[cfg(windows)]
fn system_fallback() -> bool {
    static VALUE: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *VALUE.get_or_init(|| {
        const HKEY_CURRENT_USER: isize = 0x80000001u32 as i32 as isize;
        let sub: Vec<u16> = r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize"
            .encode_utf16()
            .chain([0])
            .collect();
        let val: Vec<u16> = "AppsUseLightTheme".encode_utf16().chain([0]).collect();
        let (mut d, mut size) = (1u32, 4u32);
        let n = unsafe {
            crate::hardware::RegGetValueW(
                HKEY_CURRENT_USER,
                sub.as_ptr(),
                val.as_ptr(),
                0x10,
                std::ptr::null_mut(),
                (&mut d as *mut u32).cast(),
                &mut size,
            )
        };
        n == 0 && d == 0
    })
}

#[cfg(not(windows))]
fn system_fallback() -> bool {
    false
}

fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    let lerp = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t.clamp(0.0, 1.0)).round() as u8;
    Color32::from_rgb(lerp(a.r(), b.r()), lerp(a.g(), b.g()), lerp(a.b(), b.b()))
}

#[derive(Clone, Copy)]
enum IconKind {
    Home,
    Hardware,
    #[cfg(windows)]
    Shield,
    Tools,
    Automation,
    Settings,
    #[cfg(windows)]
    WhatsApp,
    Leaf,
    Scale,
    Flame,
    Coffee,
    Memory,
}

fn paint_icon(ui: &mut egui::Ui, kind: IconKind, size: f32, color: Color32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(size), egui::Sense::hover());
    let p = ui.painter();
    let s = Stroke::new((size * 0.105).max(1.3), color);
    let pt = |x: f32, y: f32| egui::pos2(rect.left() + size * x, rect.top() + size * y);

    match kind {
        IconKind::Home => {
            p.line(vec![pt(0.15, 0.48), pt(0.50, 0.16), pt(0.85, 0.48)], s);
            p.line(
                vec![
                    pt(0.24, 0.44),
                    pt(0.24, 0.84),
                    pt(0.76, 0.84),
                    pt(0.76, 0.44),
                ],
                s,
            );
            p.line_segment([pt(0.44, 0.84), pt(0.44, 0.60)], s);
            p.line_segment([pt(0.56, 0.84), pt(0.56, 0.60)], s);
            p.line_segment([pt(0.44, 0.60), pt(0.56, 0.60)], s);
        }
        IconKind::Hardware => {
            let core = egui::Rect::from_min_max(pt(0.26, 0.26), pt(0.74, 0.74));
            p.rect_stroke(core, CornerRadius::same(2), s, egui::StrokeKind::Middle);
            p.rect_filled(
                egui::Rect::from_min_max(pt(0.40, 0.40), pt(0.60, 0.60)),
                CornerRadius::same(1),
                color,
            );
            for t in [0.38, 0.62] {
                p.line_segment([pt(t, 0.12), pt(t, 0.26)], s);
                p.line_segment([pt(t, 0.74), pt(t, 0.88)], s);
                p.line_segment([pt(0.12, t), pt(0.26, t)], s);
                p.line_segment([pt(0.74, t), pt(0.88, t)], s);
            }
        }
        #[cfg(windows)]
        IconKind::Shield => {
            p.line(
                vec![
                    pt(0.50, 0.14),
                    pt(0.82, 0.25),
                    pt(0.78, 0.57),
                    pt(0.50, 0.86),
                    pt(0.22, 0.57),
                    pt(0.18, 0.25),
                    pt(0.50, 0.14),
                ],
                s,
            );
            p.line(vec![pt(0.36, 0.50), pt(0.47, 0.61), pt(0.66, 0.39)], s);
        }
        IconKind::Tools => {
            for (y, x_dot) in [(0.26, 0.34), (0.50, 0.66), (0.74, 0.42)] {
                p.line_segment([pt(0.16, y), pt(0.84, y)], s);
                p.circle_filled(pt(x_dot, y), size * 0.095, color);
            }
        }
        IconKind::Automation => {
            p.line(
                vec![
                    pt(0.57, 0.13),
                    pt(0.26, 0.53),
                    pt(0.49, 0.53),
                    pt(0.43, 0.87),
                    pt(0.74, 0.47),
                    pt(0.51, 0.47),
                    pt(0.57, 0.13),
                ],
                s,
            );
        }
        IconKind::Settings => {
            p.circle_stroke(rect.center(), size * 0.20, s);
            for i in 0..8 {
                let a = i as f32 * std::f32::consts::FRAC_PI_4;
                let dir = Vec2::new(a.cos(), a.sin());
                p.line_segment(
                    [
                        rect.center() + dir * (size * 0.24),
                        rect.center() + dir * (size * 0.37),
                    ],
                    s,
                );
            }
        }
        #[cfg(windows)]
        IconKind::WhatsApp => {
            p.circle_stroke(pt(0.50, 0.48), size * 0.34, s);
            p.line(vec![pt(0.26, 0.72), pt(0.18, 0.86), pt(0.36, 0.80)], s);
            p.line(
                vec![
                    pt(0.53, 0.29),
                    pt(0.40, 0.50),
                    pt(0.52, 0.50),
                    pt(0.47, 0.67),
                    pt(0.61, 0.46),
                    pt(0.49, 0.46),
                ],
                s,
            );
        }
        IconKind::Leaf => {
            p.line(
                vec![
                    pt(0.24, 0.76),
                    pt(0.24, 0.36),
                    pt(0.52, 0.18),
                    pt(0.80, 0.22),
                    pt(0.76, 0.52),
                    pt(0.58, 0.76),
                    pt(0.24, 0.76),
                ],
                s,
            );
            p.line_segment([pt(0.18, 0.82), pt(0.62, 0.38)], s);
        }
        IconKind::Scale => {
            p.line(
                vec![
                    pt(0.14, 0.56),
                    pt(0.32, 0.56),
                    pt(0.44, 0.28),
                    pt(0.56, 0.74),
                    pt(0.68, 0.44),
                    pt(0.86, 0.44),
                ],
                s,
            );
        }
        IconKind::Flame => {
            p.line(
                vec![
                    pt(0.50, 0.14),
                    pt(0.74, 0.42),
                    pt(0.74, 0.66),
                    pt(0.50, 0.86),
                    pt(0.26, 0.66),
                    pt(0.26, 0.46),
                    pt(0.42, 0.32),
                    pt(0.50, 0.14),
                ],
                s,
            );
            p.line(
                vec![
                    pt(0.50, 0.48),
                    pt(0.58, 0.66),
                    pt(0.42, 0.66),
                    pt(0.50, 0.48),
                ],
                s,
            );
        }
        IconKind::Coffee => {
            let body = egui::Rect::from_min_max(pt(0.20, 0.42), pt(0.68, 0.82));
            p.rect_stroke(body, CornerRadius::same(3), s, egui::StrokeKind::Middle);
            p.line(
                vec![
                    pt(0.68, 0.48),
                    pt(0.82, 0.48),
                    pt(0.82, 0.68),
                    pt(0.68, 0.68),
                ],
                s,
            );
            p.line_segment([pt(0.34, 0.18), pt(0.34, 0.32)], s);
            p.line_segment([pt(0.52, 0.16), pt(0.52, 0.32)], s);
        }
        IconKind::Memory => {
            let stick = egui::Rect::from_min_max(pt(0.16, 0.30), pt(0.84, 0.66));
            p.rect_stroke(stick, CornerRadius::same(2), s, egui::StrokeKind::Middle);
            for x in [0.32, 0.50, 0.68] {
                p.rect_filled(
                    egui::Rect::from_min_max(pt(x - 0.05, 0.40), pt(x + 0.05, 0.56)),
                    CornerRadius::same(1),
                    color,
                );
            }
            for x in [0.24, 0.38, 0.50, 0.62, 0.76] {
                p.line_segment([pt(x, 0.66), pt(x, 0.80)], s);
            }
        }
    }
}

fn switch(
    ui: &mut egui::Ui,
    id: impl std::hash::Hash,
    on: bool,
    tooltip: &str,
    reduce: bool,
) -> egui::Response {
    let (r, response) = ui.allocate_exact_size(Vec2::new(42.0, 24.0), egui::Sense::click());
    let t =
        ui.ctx()
            .animate_bool_with_time(egui::Id::new(id), on, if reduce { 0.001 } else { 0.16 });
    let fill = mix(border(), accent(), t);
    ui.painter().rect_filled(r, CornerRadius::same(12), fill);
    ui.painter().circle_filled(
        egui::pos2(
            egui::lerp(r.left() + 12.0..=r.right() - 12.0, t),
            r.center().y,
        ),
        8.8,
        Color32::WHITE,
    );
    if response.has_focus() {
        ui.painter().rect_stroke(
            r.expand(2.0),
            CornerRadius::same(14),
            Stroke::new(1.5_f32, accent()),
            egui::StrokeKind::Outside,
        );
    }
    response.on_hover_text(tooltip)
}

fn card() -> Frame {
    let shadow = if is_dark() {
        Shadow::NONE
    } else {
        Shadow {
            offset: [0, 2],
            blur: 10,
            spread: 0,
            color: Color32::from_black_alpha(12),
        }
    };
    Frame::new()
        .fill(panel())
        .stroke(Stroke::new(1.0_f32, border()))
        .corner_radius(CornerRadius::same(12))
        .inner_margin(Margin::same(16))
        .shadow(shadow)
}

fn tinted_card(fill: Color32, stroke_col: Color32) -> Frame {
    let mut f = card();
    f.fill = fill;
    f.stroke = Stroke::new(1.0_f32, stroke_col);
    f
}

fn pill(ui: &mut egui::Ui, text: &str, fg: Color32, bg_col: Color32, stroke_col: Color32) {
    Frame::new()
        .fill(bg_col)
        .stroke(Stroke::new(1.0_f32, stroke_col))
        .corner_radius(CornerRadius::same(20))
        .inner_margin(Margin::symmetric(9, 3))
        .show(ui, |ui| {
            ui.label(RichText::new(text).size(11.5).strong().color(fg));
        });
}

fn primary_btn(ui: &mut egui::Ui, label: &str) -> egui::Response {
    ui.add(
        egui::Button::new(RichText::new(label).strong().color(primary_text()))
            .fill(primary_fill())
            .stroke(Stroke::NONE)
            .corner_radius(CornerRadius::same(8))
            .min_size(Vec2::new(130.0, 36.0)),
    )
}

#[cfg(windows)]
fn emerald_btn(ui: &mut egui::Ui, label: &str) -> egui::Response {
    ui.add(
        egui::Button::new(RichText::new(label).strong().color(Color32::WHITE))
            .fill(whatsapp_green())
            .stroke(Stroke::NONE)
            .corner_radius(CornerRadius::same(8))
            .min_size(Vec2::new(150.0, 36.0)),
    )
}

fn small(ui: &mut egui::Ui, s: impl Into<String>) {
    ui.label(RichText::new(s.into()).color(muted()).size(12.5));
}

fn eyebrow(ui: &mut egui::Ui, s: &str) {
    ui.label(RichText::new(s).color(accent()).size(11.0).strong());
}

fn page_header(
    ui: &mut egui::Ui,
    eyebrow_str: &str,
    title_str: &str,
    desc: &str,
    right: impl FnOnce(&mut egui::Ui),
) {
    ui.horizontal(|ui| {
        ui.vertical(|ui| {
            eyebrow(ui, eyebrow_str);
            ui.label(
                RichText::new(title_str)
                    .size(26.0)
                    .strong()
                    .color(text_color()),
            );
            small(ui, desc);
        });
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), right);
    });
    ui.add_space(10.0);
}

fn sparkline(ui: &mut egui::Ui, history: &[u8], color: Color32, height: f32) {
    let width = ui.available_width().max(120.0);
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, height), egui::Sense::hover());
    let p = ui.painter();
    p.rect_filled(rect, CornerRadius::same(8), surface_alt());
    p.rect_stroke(
        rect,
        CornerRadius::same(8),
        Stroke::new(1.0_f32, border()),
        egui::StrokeKind::Inside,
    );

    let pad = 6.0;
    let inner = rect.shrink(pad);
    // Subtle 50% grid guide
    let mid_y = inner.center().y;
    p.line_segment(
        [
            egui::pos2(inner.left(), mid_y),
            egui::pos2(inner.right(), mid_y),
        ],
        Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(128, 140, 165, 36)),
    );

    if history.is_empty() {
        return;
    }

    let pts: Vec<egui::Pos2> = if history.len() == 1 {
        let y = inner.bottom() - (history[0].min(100) as f32 / 100.0) * inner.height();
        vec![egui::pos2(inner.left(), y), egui::pos2(inner.right(), y)]
    } else {
        let n = (history.len() - 1) as f32;
        history
            .iter()
            .enumerate()
            .map(|(i, &val)| {
                let x = inner.left() + inner.width() * (i as f32 / n);
                let y = inner.bottom() - (val.min(100) as f32 / 100.0) * inner.height();
                egui::pos2(x, y)
            })
            .collect()
    };

    let fill_col = Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), 36);
    for w in pts.windows(2) {
        let poly = vec![
            w[0],
            w[1],
            egui::pos2(w[1].x, inner.bottom()),
            egui::pos2(w[0].x, inner.bottom()),
        ];
        p.add(egui::Shape::convex_polygon(poly, fill_col, Stroke::NONE));
    }
    p.add(egui::Shape::line(pts, Stroke::new(2.0_f32, color)));
}

fn progress_bar(ui: &mut egui::Ui, fraction: f32, fill: Color32, height: f32) {
    let width = ui.available_width().max(80.0);
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, height), egui::Sense::hover());
    let cr = CornerRadius::same((height / 2.0).round() as u8);
    ui.painter().rect_filled(rect, cr, surface_alt());
    let f = fraction.clamp(0.0, 1.0);
    if f > 0.01 {
        let mut filled = rect;
        filled.set_width((rect.width() * f).max(height));
        ui.painter().rect_filled(filled, cr, fill);
    }
}

fn logo(ui: &mut egui::Ui, size: f32) {
    let (r, _) = ui.allocate_exact_size(Vec2::splat(size), egui::Sense::hover());
    ui.painter()
        .rect_filled(r, CornerRadius::same((size * 0.26) as u8), smart_bg());
    ui.painter().rect_stroke(
        r,
        CornerRadius::same((size * 0.26) as u8),
        Stroke::new(1.0_f32, smart_border()),
        egui::StrokeKind::Inside,
    );
    let at = |x: f32, y: f32| egui::pos2(r.left() + size * x, r.top() + size * y);
    ui.painter().add(egui::Shape::line(
        vec![
            at(0.14, 0.55),
            at(0.32, 0.55),
            at(0.43, 0.26),
            at(0.57, 0.76),
            at(0.69, 0.44),
            at(0.86, 0.44),
        ],
        Stroke::new((size * 0.08).max(1.2), accent()),
    ));
}

fn pretty(s: &str) -> String {
    let s = s.replace(['_', '-'], " ");
    let mut chars = s.chars();
    match chars.next() {
        Some(x) => x.to_uppercase().collect::<String>() + chars.as_str(),
        None => s,
    }
}

fn truncate_str(s: &str, max_chars: usize) -> String {
    if s.chars().count() <= max_chars {
        s.to_string()
    } else {
        let take = max_chars.saturating_sub(1);
        let prefix: String = s.chars().take(take).collect();
        format!("{prefix}…")
    }
}

#[cfg(windows)]
fn nice_display_name(exe: &str) -> String {
    let stem = exe
        .trim_end_matches(".exe")
        .trim_end_matches(".root")
        .replace(['-', '_'], " ");
    pretty(&stem)
}

#[derive(Clone, Copy, PartialEq)]
enum Page {
    Overview,
    Hardware,
    #[cfg(windows)]
    EfficiencyMode,
    Tools,
    Automation,
    Settings,
}

#[cfg(windows)]
mod win {
    use super::*;
    use global_hotkey::{
        hotkey::{Code, HotKey, Modifiers},
        GlobalHotKeyEvent, GlobalHotKeyManager, HotKeyState,
    };
    use tray_icon::{
        menu::{Menu, MenuEvent, MenuItem, PredefinedMenuItem},
        Icon, MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent,
    };

    pub enum Event {
        Show,
        Exit,
    }

    pub struct Integration {
        pub tray: Option<TrayIcon>,
        pub tray_error: String,
        pub events: Receiver<Event>,
        manager: Option<GlobalHotKeyManager>,
        keys: [HotKey; 3],
        pub enabled: bool,
        pub error: String,
        pub startup: bool,
    }

    fn icon() -> Icon {
        let src = include_bytes!("../assets/icon.rgba");
        let mut rgba = Vec::with_capacity(32 * 32 * 4);
        for y in 0..32usize {
            for x in 0..32usize {
                let mut acc = [0u32; 4];
                for dy in 0..2 {
                    for dx in 0..2 {
                        let idx = ((y * 2 + dy) * 64 + (x * 2 + dx)) * 4;
                        for c in 0..4 {
                            acc[c] += src.get(idx + c).copied().unwrap_or(0) as u32;
                        }
                    }
                }
                for c in acc {
                    rgba.push((c / 4) as u8);
                }
            }
        }
        Icon::from_rgba(rgba, 32, 32).unwrap()
    }

    pub fn restart_elevated() -> Result<(), String> {
        #[link(name = "shell32")]
        extern "system" {
            fn ShellExecuteW(
                hwnd: isize,
                verb: *const u16,
                file: *const u16,
                params: *const u16,
                dir: *const u16,
                show: i32,
            ) -> isize;
        }
        use std::os::windows::ffi::OsStrExt;
        let exe = std::env::current_exe().map_err(|e| e.to_string())?;
        let path: Vec<u16> = exe.as_os_str().encode_wide().chain([0]).collect();
        let verb: Vec<u16> = "runas".encode_utf16().chain([0]).collect();
        let args: Vec<u16> = "--wait-restart".encode_utf16().chain([0]).collect();
        let result = unsafe {
            ShellExecuteW(
                0,
                verb.as_ptr(),
                path.as_ptr(),
                args.as_ptr(),
                std::ptr::null(),
                1,
            )
        };
        if result <= 32 {
            Err(format!(
                "Administrator restart was cancelled or unavailable ({result})"
            ))
        } else {
            Ok(())
        }
    }

    pub fn startup_enabled() -> bool {
        crate::hardware::cmd(
            "reg.exe",
            &[
                "query",
                r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run",
                "/v",
                "PulseControl",
            ],
        )
        .is_ok()
    }

    pub fn set_startup(enabled: bool) -> Result<(), String> {
        let key = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run";
        if enabled {
            let exe = std::env::current_exe().map_err(|e| e.to_string())?;
            let val = format!("\"{}\" --background", exe.display());
            crate::hardware::cmd(
                "reg.exe",
                &[
                    "add",
                    key,
                    "/v",
                    "PulseControl",
                    "/t",
                    "REG_SZ",
                    "/d",
                    &val,
                    "/f",
                ],
            )?;
        } else if startup_enabled() {
            crate::hardware::cmd("reg.exe", &["delete", key, "/v", "PulseControl", "/f"])?;
        }
        Ok(())
    }

    impl Integration {
        pub fn new(ctx: &egui::Context, worker: Sender<Command>) -> Self {
            let (tx, events) = std::sync::mpsc::channel();
            let show_tx = tx.clone();
            let exit_tx = tx.clone();
            let show_ctx = ctx.clone();
            let exit_ctx = ctx.clone();
            let exit_worker = worker.clone();
            crate::lifecycle::listen(
                move || {
                    let _ = show_tx.send(Event::Show);
                    crate::lifecycle::show_window();
                    show_ctx.request_repaint();
                },
                move || {
                    let _ = exit_worker.send(Command::Shutdown);
                    let _ = exit_tx.send(Event::Exit);
                    crate::lifecycle::show_window();
                    exit_ctx.request_repaint();
                },
            );

            let menu = Menu::new();
            let open = MenuItem::with_id("show", "Open PulseControl", true, None);
            let sep1 = PredefinedMenuItem::separator();
            let quiet = MenuItem::with_id("quiet", "Power: Quiet", true, None);
            let balance = MenuItem::with_id("balanced", "Power: Balanced", true, None);
            let perf = MenuItem::with_id("performance", "Power: Performance", true, None);
            let sep2 = PredefinedMenuItem::separator();
            let awake_1h = MenuItem::with_id("awake_1h", "Keep Awake (1 hour)", true, None);
            let awake_off = MenuItem::with_id("awake_off", "Stop Keep Awake", true, None);
            let sep3 = PredefinedMenuItem::separator();
            let charge_cons =
                MenuItem::with_id("charge_conservation", "Battery: Conservation", true, None);
            let charge_norm =
                MenuItem::with_id("charge_normal", "Battery: Normal Charge", true, None);
            let fix_wa =
                MenuItem::with_id("fix_whatsapp", "Fix WhatsApp Efficiency Mode", true, None);
            let sep4 = PredefinedMenuItem::separator();
            let exit = MenuItem::with_id("exit", "Exit (stop background engine)", true, None);

            let _ = menu.append_items(&[
                &open,
                &sep1,
                &quiet,
                &balance,
                &perf,
                &sep2,
                &awake_1h,
                &awake_off,
                &sep3,
                &charge_cons,
                &charge_norm,
                &fix_wa,
                &sep4,
                &exit,
            ]);

            let eventtx = tx.clone();
            let c = ctx.clone();
            let w = worker.clone();
            MenuEvent::set_event_handler(Some(move |e: MenuEvent| {
                match e.id.0.as_str() {
                    "show" => {
                        let _ = eventtx.send(Event::Show);
                        crate::lifecycle::show_window();
                    }
                    "exit" => {
                        let _ = eventtx.send(Event::Exit);
                        let _ = w.send(Command::Shutdown);
                        crate::lifecycle::show_window();
                    }
                    "quiet" | "balanced" | "performance" => {
                        let _ = w.send(Command::Profile(e.id.0.clone()));
                    }
                    "awake_1h" => {
                        let _ = w.send(Command::SetAwake(AwakeMode::KeepDisplayOn, Some(60)));
                    }
                    "awake_off" => {
                        let _ = w.send(Command::SetAwake(AwakeMode::Off, None));
                    }
                    "charge_conservation" => {
                        let _ = w.send(Command::Set("charge".into(), "conservation".into()));
                    }
                    "charge_normal" => {
                        let _ = w.send(Command::Set("charge".into(), "normal".into()));
                    }
                    "fix_whatsapp" => {
                        let _ = w.send(Command::FixWhatsApp { restart: true });
                    }
                    _ => {}
                }
                c.request_repaint();
            }));

            let c = ctx.clone();
            TrayIconEvent::set_event_handler(Some(move |e| {
                if matches!(
                    e,
                    TrayIconEvent::Click {
                        button: MouseButton::Left,
                        button_state: MouseButtonState::Up,
                        ..
                    } | TrayIconEvent::DoubleClick {
                        button: MouseButton::Left,
                        ..
                    }
                ) {
                    let _ = tx.send(Event::Show);
                    crate::lifecycle::show_window();
                    c.request_repaint();
                }
            }));

            let tray_result = TrayIconBuilder::new()
                .with_tooltip("PulseControl")
                .with_menu(Box::new(menu))
                .with_icon(icon())
                .with_menu_on_left_click(false)
                .build();
            let (tray, tray_error) = match tray_result {
                Ok(t) => (Some(t), String::new()),
                Err(e) => (None, e.to_string()),
            };

            let keys = [Code::Digit1, Code::Digit2, Code::Digit3]
                .map(|code| HotKey::new(Some(Modifiers::CONTROL | Modifiers::ALT), code));
            let ids = keys.map(|k| k.id());
            let c = ctx.clone();
            GlobalHotKeyEvent::set_event_handler(Some(move |e: GlobalHotKeyEvent| {
                if e.state == HotKeyState::Pressed {
                    if let Some(i) = ids.iter().position(|id| *id == e.id) {
                        let _ = worker.send(Command::Profile(
                            ["quiet", "balanced", "performance"][i].into(),
                        ));
                        c.request_repaint();
                    }
                }
            }));

            Self {
                tray,
                tray_error,
                events,
                manager: GlobalHotKeyManager::new().ok(),
                keys,
                enabled: false,
                error: String::new(),
                startup: startup_enabled(),
            }
        }

        pub fn hotkeys(&mut self, on: bool) {
            self.error.clear();
            if let Some(m) = &self.manager {
                if on {
                    let mut registered = vec![];
                    for key in self.keys {
                        match m.register(key) {
                            Ok(()) => registered.push(key),
                            Err(e) => {
                                for k in registered {
                                    let _ = m.unregister(k);
                                }
                                self.error = format!("Shortcut unavailable: {e}");
                                self.enabled = false;
                                return;
                            }
                        }
                    }
                    self.enabled = true;
                } else {
                    let mut failed = false;
                    for k in self.keys {
                        if m.unregister(k).is_err() {
                            failed = true;
                        }
                    }
                    self.enabled = false;
                    if failed {
                        self.error =
                            "Some shortcuts could not be released; exit to release them.".into();
                    }
                }
            } else {
                self.error = "Global shortcut manager unavailable".into();
            }
        }
    }
}

struct App {
    tx: Sender<Command>,
    rx: Receiver<Snapshot>,
    snap: Snapshot,
    page: Page,
    last_page: Page,
    page_started: std::time::Instant,
    resolved_dark: bool,
    trigger: usize,
    argument: String,
    control: usize,
    value: usize,
    local_error: String,
    exiting: bool,
    background: bool,
    prefs: Preferences,
    onboarding: Option<usize>,
    setup_smart: bool,
    setup_predict: bool,
    setup_startup: bool,
    setup_hotkeys: bool,
    #[cfg(windows)]
    setup_whatsapp: bool,
    brightness_draft: Option<u8>,
    #[cfg(windows)]
    wa_restart: bool,
    #[cfg(windows)]
    app_name: String,
    #[cfg(windows)]
    app_exe: String,
    #[cfg(windows)]
    app_pattern: String,
    #[cfg(windows)]
    app_webview2: bool,
    #[cfg(windows)]
    app_priority: usize,
    #[cfg(windows)]
    app_live: bool,
    #[cfg(windows)]
    app_permanent: bool,
    #[cfg(windows)]
    app_search: String,
    rule_app_search: String,
    awake_mode: AwakeMode,
    #[cfg(feature = "preview-capture")]
    preview_requested: bool,
    #[cfg(feature = "preview-capture")]
    preview_started: std::time::Instant,
    #[cfg(windows)]
    win: win::Integration,
}

impl App {
    fn new(cc: &eframe::CreationContext<'_>, background: bool) -> Self {
        let ctx = &cc.egui_ctx;
        #[cfg(windows)]
        {
            if let Ok(font) = std::fs::read(r"C:\Windows\Fonts\segoeui.ttf") {
                let mut fonts = egui::FontDefinitions::default();
                fonts
                    .font_data
                    .insert("system_ui".into(), egui::FontData::from_owned(font).into());
                fonts
                    .families
                    .entry(egui::FontFamily::Proportional)
                    .or_default()
                    .insert(0, "system_ui".into());
                ctx.set_fonts(fonts);
            }
        }
        let loaded_prefs = Preferences::load();
        let dark = resolve_dark(ctx, loaded_prefs.theme);
        apply_theme(ctx, dark);
        ctx.all_styles_mut(|style| {
            style.spacing.item_spacing = Vec2::new(10.0, 8.0);
            style.spacing.interact_size.y = 30.0;
            style.spacing.button_padding = Vec2::new(12.0, 6.0);
            style
                .text_styles
                .insert(egui::TextStyle::Body, egui::FontId::proportional(14.0));
            style.animation_time = 0.16;
        });

        let (tx, rx) = engine::start(ctx.clone());
        #[cfg(windows)]
        let mut win = win::Integration::new(ctx, tx.clone());
        let prefs = loaded_prefs;
        #[cfg(windows)]
        if prefs.onboarded && prefs.hotkeys {
            win.hotkeys(true);
        }
        #[cfg(windows)]
        let setup_startup = if crate::hardware::cmd(
            "reg.exe",
            &["query", r"HKCU\Software\PulseControl", "/v", "InstallPath"],
        )
        .is_ok()
        {
            win.startup
        } else {
            true
        };
        #[cfg(not(windows))]
        let setup_startup = true;

        let old_smart = crate::smart::Settings::load(&prefs::directory().join("smart.tsv"));
        let has_smart = prefs::directory().join("smart.tsv").exists();
        let onboarding = if prefs.onboarded { None } else { Some(0) };
        #[cfg(feature = "preview-capture")]
        let onboarding = match std::env::var("PULSE_PREVIEW_PAGE").as_deref() {
            Ok(
                "overview" | "hardware" | "efficiency" | "appguard" | "tools" | "automation"
                | "settings",
            ) => None,
            Ok("detect") => Some(1),
            Ok("setup") => Some(2),
            _ => onboarding,
        };

        Self {
            tx,
            rx,
            snap: Snapshot::initial(),
            page: {
                #[cfg(feature = "preview-capture")]
                {
                    match std::env::var("PULSE_PREVIEW_PAGE").as_deref() {
                        Ok("hardware") => Page::Hardware,
                        #[cfg(windows)]
                        Ok("efficiency" | "appguard") => Page::EfficiencyMode,
                        Ok("tools") => Page::Tools,
                        Ok("automation") => Page::Automation,
                        Ok("settings") => Page::Settings,
                        _ => Page::Overview,
                    }
                }
                #[cfg(not(feature = "preview-capture"))]
                {
                    Page::Overview
                }
            },
            last_page: Page::Overview,
            page_started: std::time::Instant::now(),
            resolved_dark: dark,
            trigger: 0,
            argument: String::new(),
            control: 0,
            value: 0,
            local_error: String::new(),
            exiting: false,
            background,
            onboarding,
            setup_smart: if has_smart { old_smart.enabled } else { true },
            setup_predict: old_smart.prepare,
            setup_startup,
            setup_hotkeys: prefs.hotkeys,
            #[cfg(windows)]
            setup_whatsapp: false,
            brightness_draft: None,
            #[cfg(windows)]
            wa_restart: true,
            #[cfg(windows)]
            app_name: String::new(),
            #[cfg(windows)]
            app_exe: String::new(),
            #[cfg(windows)]
            app_pattern: String::new(),
            #[cfg(windows)]
            app_webview2: false,
            #[cfg(windows)]
            app_priority: 0,
            #[cfg(windows)]
            app_live: true,
            #[cfg(windows)]
            app_permanent: false,
            #[cfg(windows)]
            app_search: String::new(),
            rule_app_search: String::new(),
            awake_mode: AwakeMode::KeepDisplayOn,
            #[cfg(feature = "preview-capture")]
            preview_requested: false,
            #[cfg(feature = "preview-capture")]
            preview_started: std::time::Instant::now(),
            prefs,
            #[cfg(windows)]
            win,
        }
    }

    fn send(&mut self, cmd: Command) {
        if let Err(e) = self.tx.send(cmd) {
            self.local_error = e.to_string();
        }
    }

    fn set_theme_mode(&mut self, ctx: &egui::Context, mode: ThemeMode) {
        self.prefs.theme = mode;
        self.resolved_dark = resolve_dark(ctx, mode);
        apply_theme(ctx, self.resolved_dark);
        if let Err(e) = self.prefs.save() {
            self.local_error = e;
        }
    }

    fn hide(&mut self, ctx: &egui::Context) {
        #[cfg(windows)]
        if self.win.tray.is_some() {
            ctx.send_viewport_cmd(ViewportCommand::Visible(false));
            return;
        }
        ctx.send_viewport_cmd(ViewportCommand::Minimized(true));
    }

    fn finish_setup(&mut self, ctx: &egui::Context, background: bool) {
        #[cfg(windows)]
        let result = win::set_startup(self.setup_startup);
        #[cfg(not(windows))]
        let result = prefs::set_startup(self.setup_startup);
        if let Err(e) = result {
            self.local_error = format!("Could not save launch preference: {e}");
            return;
        }
        #[cfg(windows)]
        {
            self.win.startup = self.setup_startup;
            if self.win.enabled != self.setup_hotkeys {
                self.win.hotkeys(self.setup_hotkeys);
            }
            self.prefs.hotkeys = self.win.enabled;
        }
        self.send(Command::Smart(self.setup_smart, self.setup_predict));
        #[cfg(windows)]
        if self.setup_whatsapp {
            self.send(Command::FixWhatsApp { restart: true });
        }
        self.prefs.onboarded = true;
        self.prefs.start_hidden = true;
        if let Err(e) = self.prefs.save() {
            self.local_error = e;
            return;
        }
        self.onboarding = None;
        self.local_error.clear();
        self.page = Page::Overview;
        if background {
            self.hide(ctx);
        }
    }

    fn onboarding_ui(&mut self, ctx: &egui::Context) {
        let step = self.onboarding.unwrap_or(0);
        egui::CentralPanel::default()
            .frame(Frame::new().fill(bg()).inner_margin(Margin::same(28)))
            .show(ctx, |ui| {
                egui::ScrollArea::vertical().show(ui, |ui| {
                    ui.vertical_centered(|ui| {
                        ui.add_space(14.0);
                        logo(ui, 60.0);
                        ui.add_space(8.0);
                        ui.label(RichText::new("PulseControl").size(30.0).strong());
                        small(ui, "Your laptop control center — fast, native, private.");
                        ui.add_space(14.0);
                        let (r, _) =
                            ui.allocate_exact_size(Vec2::new(190.0, 6.0), egui::Sense::hover());
                        for i in 0..3 {
                            let x = r.left() + i as f32 * 66.0;
                            ui.painter().rect_filled(
                                egui::Rect::from_min_size(
                                    egui::pos2(x, r.top()),
                                    Vec2::new(56.0, 6.0),
                                ),
                                CornerRadius::same(3),
                                if i <= step { accent() } else { border() },
                            );
                        }
                        ui.add_space(18.0);
                    });

                    let width = ui.available_width().min(690.0);
                    ui.horizontal(|ui| {
                        ui.add_space(((ui.available_width() - width) / 2.0).max(0.0));
                        ui.allocate_ui_with_layout(
                            Vec2::new(width, 0.0),
                            egui::Layout::top_down(egui::Align::LEFT),
                            |ui| {
                                card().show(ui, |ui| {
                                    ui.set_min_width((width - 36.0).max(260.0));
                                    eyebrow(ui, &format!("STEP {} OF 3", step + 1));
                                    ui.add_space(4.0);
                                    match step {
                                        0 => {
                                            ui.label(
                                                RichText::new("Welcome to a faster laptop")
                                                    .size(24.0)
                                                    .strong(),
                                            );
                                            #[cfg(windows)]
                                            {
                                                ui.label("Unify battery protection, power profiles, Efficiency Mode controls, and utilities in one lightweight native app.");
                                                ui.add_space(14.0);
                                                for (num, title_s, detail) in [
                                                    ("01", "Smart adaptive power", "Learns charging habits locally and picks power & battery conservation modes."),
                                                    ("02", "Efficiency Mode control", "Stops Windows Efficiency Mode (EcoQoS) lag in WhatsApp and any app you choose."),
                                                    ("03", "Power-user tools", "Keep Awake, RAM optimizer, battery health telemetry, and custom automation."),
                                                ] {
                                                    ui.horizontal(|ui| {
                                                        pill(ui, num, accent(), smart_bg(), smart_border());
                                                        ui.vertical(|ui| {
                                                            ui.label(RichText::new(title_s).strong().size(15.0));
                                                            small(ui, detail);
                                                        });
                                                    });
                                                    ui.add_space(4.0);
                                                }
                                            }
                                            #[cfg(not(windows))]
                                            {
                                                ui.label("Unify battery protection, power profiles, and laptop utilities in one lightweight native app.");
                                                ui.add_space(14.0);
                                                for (num, title_s, detail) in [
                                                    ("01", "Smart adaptive power", "Learns charging habits locally and picks power & battery conservation modes."),
                                                    ("02", "Battery & hardware control", "Manage firmware charge limits, thermal profiles, and display brightness."),
                                                    ("03", "Power-user tools", "Keep Awake, memory stats, quick scenes, and custom process automation."),
                                                ] {
                                                    ui.horizontal(|ui| {
                                                        pill(ui, num, accent(), smart_bg(), smart_border());
                                                        ui.vertical(|ui| {
                                                            ui.label(RichText::new(title_s).strong().size(15.0));
                                                            small(ui, detail);
                                                        });
                                                    });
                                                    ui.add_space(4.0);
                                                }
                                            }
                                        }
                                        1 => {
                                            ui.label(
                                                RichText::new("Detected hardware")
                                                    .size(24.0)
                                                    .strong(),
                                            );
                                            small(ui, self.snap.status.model.clone());
                                            ui.add_space(8.0);
                                            if self.snap.busy {
                                                ui.horizontal(|ui| {
                                                    ui.spinner();
                                                    ui.label("Inspecting hardware capabilities…");
                                                });
                                            } else {
                                                ui.label(
                                                    RichText::new(format!(
                                                        "{} controls discovered",
                                                        self.snap.controls.len()
                                                    ))
                                                    .color(accent())
                                                    .size(18.0)
                                                    .strong(),
                                                );
                                                ui.add_space(4.0);
                                                ui.horizontal_wrapped(|ui| {
                                                    for c in &self.snap.controls {
                                                        pill(
                                                            ui,
                                                            c.label,
                                                            text_color(),
                                                            surface_alt(),
                                                            border(),
                                                        );
                                                    }
                                                });
                                                if self.snap.controls.is_empty() {
                                                    small(ui, "No controls were detected with current permissions.");
                                                }
                                                ui.add_space(6.0);
                                                if ui.button("Rescan hardware").clicked() {
                                                    self.send(Command::Scan);
                                                }
                                            }
                                        }
                                        _ => {
                                            ui.label(
                                                RichText::new("Make it work your way")
                                                    .size(24.0)
                                                    .strong(),
                                            );
                                            ui.add_space(8.0);
                                            ui.checkbox(
                                                &mut self.setup_smart,
                                                "Enable Smart Mode (recommended)",
                                            );
                                            small(ui, "Adapts power profiles and protects the battery during extended AC use.");
                                            ui.checkbox(
                                                &mut self.setup_predict,
                                                "Predictive full charge before typical unplug time",
                                            );
                                            small(ui, "Uses locally stored AC session averages only.");
                                            ui.checkbox(
                                                &mut self.setup_startup,
                                                "Start automatically in the background at sign-in",
                                            );
                                            small(ui, "Closing the window keeps the engine in the tray.");
                                            #[cfg(windows)]
                                            {
                                                ui.checkbox(
                                                    &mut self.setup_hotkeys,
                                                    "Enable global profile shortcuts (Ctrl + Alt + 1 / 2 / 3)",
                                                );
                                                ui.checkbox(
                                                    &mut self.setup_whatsapp,
                                                    "Disable Efficiency Mode for WhatsApp Desktop",
                                                );
                                                small(ui, "Applies IFEO policy, WebView2 flags, and background access (prompts UAC once).");
                                            }
                                        }
                                    }

                                    if !self.local_error.is_empty() {
                                        ui.add_space(6.0);
                                        ui.label(RichText::new(&self.local_error).color(coral()));
                                    }
                                    ui.add_space(16.0);
                                    ui.horizontal_wrapped(|ui| {
                                        if step > 0 && ui.button("Back").clicked() {
                                            self.onboarding = Some(step - 1);
                                        }
                                        if step < 2 {
                                            if primary_btn(ui, "Continue").clicked() {
                                                self.onboarding = Some(step + 1);
                                            }
                                        } else {
                                            if primary_btn(ui, "Finish & run in background")
                                                .clicked()
                                            {
                                                self.finish_setup(ctx, true);
                                            }
                                            if ui.button("Finish & open dashboard").clicked() {
                                                self.finish_setup(ctx, false);
                                            }
                                        }
                                    });
                                });
                            },
                        );
                    });
                    ui.add_space(12.0);
                    ui.vertical_centered(|ui| {
                        small(
                            ui,
                            "PRIVATE BY DESIGN    ·    NATIVE RUST    ·    NO TELEMETRY",
                        );
                    });
                });
            });
    }

    fn sidebar(&mut self, ctx: &egui::Context) {
        egui::SidePanel::left("sidebar")
            .resizable(false)
            .exact_width(220.0)
            .frame(
                Frame::new()
                    .fill(sidebar_bg())
                    .stroke(Stroke::new(1.0_f32, border()))
                    .inner_margin(Margin::symmetric(14, 18)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    logo(ui, 36.0);
                    ui.vertical(|ui| {
                        ui.label(
                            RichText::new("PulseControl")
                                .size(18.0)
                                .strong()
                                .color(text_color()),
                        );
                        small(ui, truncate_str(&self.snap.status.model, 22));
                    });
                });
                if self.snap.is_elevated {
                    ui.add_space(4.0);
                    pill(
                        ui,
                        "Administrator",
                        emerald(),
                        emerald_bg(),
                        emerald_border(),
                    );
                }
                ui.add_space(16.0);

                let nav_items: &[(Page, &str, IconKind)] = &[
                    (Page::Overview, "Overview", IconKind::Home),
                    (Page::Hardware, "Hardware", IconKind::Hardware),
                    #[cfg(windows)]
                    (Page::EfficiencyMode, "Efficiency Mode", IconKind::Shield),
                    (Page::Tools, "Tools", IconKind::Tools),
                    (Page::Automation, "Automation", IconKind::Automation),
                    (Page::Settings, "Settings", IconKind::Settings),
                ];

                for &(page, label, icon_kind) in nav_items {
                    let selected = self.page == page;
                    let anim = ctx.animate_bool_with_time(
                        egui::Id::new(("nav_anim", label)),
                        selected,
                        if self.prefs.reduce_motion {
                            0.001
                        } else {
                            0.16
                        },
                    );
                    let fill = mix(sidebar_bg(), smart_bg(), anim);
                    let stroke_col = if selected {
                        smart_border()
                    } else {
                        Color32::TRANSPARENT
                    };
                    let fg = if selected { accent() } else { muted() };

                    let (rect, resp) = ui.allocate_exact_size(
                        Vec2::new(ui.available_width(), 38.0),
                        egui::Sense::click(),
                    );
                    let bg_col = if resp.hovered() && !selected {
                        surface_alt()
                    } else {
                        fill
                    };
                    ui.painter()
                        .rect_filled(rect, CornerRadius::same(9), bg_col);
                    if selected {
                        ui.painter().rect_stroke(
                            rect,
                            CornerRadius::same(9),
                            Stroke::new(1.0_f32, stroke_col),
                            egui::StrokeKind::Inside,
                        );
                        ui.painter().rect_filled(
                            egui::Rect::from_min_size(
                                egui::pos2(rect.left() + 3.0, rect.top() + 8.0),
                                Vec2::new(3.0, rect.height() - 16.0),
                            ),
                            CornerRadius::same(2),
                            accent(),
                        );
                    }
                    let mut child_ui = ui.new_child(
                        egui::UiBuilder::new()
                            .max_rect(rect.shrink2(Vec2::new(12.0, 0.0)))
                            .layout(egui::Layout::left_to_right(egui::Align::Center)),
                    );
                    paint_icon(&mut child_ui, icon_kind, 16.0, fg);
                    child_ui.add_space(2.0);
                    child_ui.label(RichText::new(label).size(14.0).strong().color(if selected {
                        text_color()
                    } else {
                        fg
                    }));
                    if resp.clicked() {
                        self.page = page;
                    }
                }

                ui.add_space((ui.available_height() - 104.0).max(16.0));

                // Live compact telemetry card
                Frame::new()
                    .fill(surface_alt())
                    .stroke(Stroke::new(1.0_f32, border()))
                    .corner_radius(CornerRadius::same(9))
                    .inner_margin(Margin::symmetric(10, 8))
                    .show(ui, |ui| {
                        ui.set_min_width(ui.available_width());
                        ui.horizontal(|ui| {
                            let (r, _) =
                                ui.allocate_exact_size(Vec2::splat(9.0), egui::Sense::hover());
                            ui.painter().circle_filled(
                                r.center(),
                                4.0,
                                if self.snap.busy { amber() } else { emerald() },
                            );
                            ui.label(
                                RichText::new(if self.snap.busy {
                                    "Syncing…"
                                } else {
                                    "Engine online"
                                })
                                .size(12.0)
                                .strong()
                                .color(text_color()),
                            );
                        });
                        let pct = self
                            .snap
                            .status
                            .battery
                            .map(|b| format!("{b}%"))
                            .unwrap_or("—".into());
                        let rate = self
                            .snap
                            .battery_health
                            .rate_mw
                            .map(|mw| format!(" · {:+.1} W", mw as f32 / 1000.0))
                            .unwrap_or_default();
                        small(ui, format!("Battery {pct}{rate}"));
                    });

                ui.add_space(8.0);

                // Theme 3-segment switcher
                Frame::new()
                    .fill(surface_alt())
                    .stroke(Stroke::new(1.0_f32, border()))
                    .corner_radius(CornerRadius::same(9))
                    .inner_margin(Margin::same(4))
                    .show(ui, |ui| {
                        ui.set_min_width(ui.available_width());
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 4.0;
                            let seg_w = ((ui.available_width() - 8.0) / 3.0).max(40.0);
                            for (m, lbl) in [
                                (ThemeMode::System, "Auto"),
                                (ThemeMode::Light, "Light"),
                                (ThemeMode::Dark, "Dark"),
                            ] {
                                let active = self.prefs.theme == m;
                                let btn = egui::Button::new(
                                    RichText::new(lbl).size(12.0).strong().color(if active {
                                        accent()
                                    } else {
                                        muted()
                                    }),
                                )
                                .fill(if active {
                                    panel()
                                } else {
                                    Color32::TRANSPARENT
                                })
                                .stroke(if active {
                                    Stroke::new(1.0_f32, border())
                                } else {
                                    Stroke::NONE
                                })
                                .corner_radius(CornerRadius::same(6))
                                .min_size(Vec2::new(seg_w, 26.0));
                                if ui.add(btn).clicked() && !active {
                                    self.set_theme_mode(ctx, m);
                                }
                            }
                        });
                    });
            });
    }

    fn notice_banner(&mut self, ui: &mut egui::Ui) {
        if !self.local_error.is_empty() {
            let msg = self.local_error.clone();
            tinted_card(coral_bg(), coral_border())
                .inner_margin(Margin::symmetric(14, 10))
                .show(ui, |ui| {
                    ui.set_min_width(ui.available_width());
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(&msg).color(coral()).strong());
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui.small_button("Dismiss").clicked() {
                                self.local_error.clear();
                            }
                        });
                    });
                });
            ui.add_space(10.0);
        }
        if let Some((is_err, msg)) = self.snap.last_notice.clone() {
            let (bg_c, st_c, fg_c) = if is_err {
                (coral_bg(), coral_border(), coral())
            } else {
                (emerald_bg(), emerald_border(), emerald())
            };
            tinted_card(bg_c, st_c)
                .inner_margin(Margin::symmetric(14, 10))
                .show(ui, |ui| {
                    ui.set_min_width(ui.available_width());
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(&msg).color(fg_c).strong());
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui.small_button("Dismiss").clicked() {
                                self.send(Command::ClearNotice);
                            }
                        });
                    });
                });
            ui.add_space(10.0);
        }
    }

    fn overview(&mut self, ui: &mut egui::Ui) {
        let st = self.snap.status.clone();
        let tel = self.snap.battery_health.clone();
        let mem = self.snap.memory.clone();
        let model_desc = st.model.clone();

        page_header(
            ui,
            "WORKSPACE / OVERVIEW",
            "Device overview",
            &model_desc,
            |ui| {
                if ui.button("Refresh").clicked() {
                    self.send(Command::Scan);
                }
            },
        );

        let battery_fraction = ui.ctx().animate_value_with_time(
            egui::Id::new("battery_arc"),
            st.battery.unwrap_or(0) as f32 / 100.0,
            if self.prefs.reduce_motion { 0.001 } else { 0.6 },
        );
        let pct_val = st.battery;
        let ring_color = match (st.ac, pct_val) {
            (Some(true), _) => emerald(),
            (_, Some(p)) if p <= 20 => coral(),
            (_, Some(p)) if p <= 45 => amber(),
            _ => accent(),
        };
        let current_profile = self
            .snap
            .controls
            .iter()
            .find(|c| c.id == "power" || c.id == "thermal")
            .map(|c| c.value.clone())
            .unwrap_or_default();

        // 2-Column Hero Row
        ui.columns(2, |cols| {
            // Left: Battery & Power Telemetry
            card()
                .inner_margin(Margin::same(13))
                .show(&mut cols[0], |ui| {
                    ui.set_min_height(172.0);
                    ui.set_min_width(ui.available_width());
                    ui.horizontal(|ui| {
                        let (r, _) =
                            ui.allocate_exact_size(Vec2::splat(94.0), egui::Sense::hover());
                        let center = r.center();
                        ui.painter()
                            .circle_stroke(center, 40.0, Stroke::new(8.0_f32, border()));
                        if st.battery.is_some() {
                            let pts = (0..=64)
                                .map(|i| {
                                    let a = -std::f32::consts::FRAC_PI_2
                                        + std::f32::consts::TAU
                                            * battery_fraction
                                            * (i as f32 / 64.0);
                                    center + Vec2::new(a.cos(), a.sin()) * 40.0
                                })
                                .collect();
                            ui.painter()
                                .add(egui::Shape::line(pts, Stroke::new(8.0_f32, ring_color)));
                        }
                        ui.painter().text(
                            center + Vec2::new(0.0, -4.0),
                            egui::Align2::CENTER_CENTER,
                            st.battery.map(|n| format!("{n}%")).unwrap_or("—".into()),
                            egui::FontId::proportional(20.0),
                            text_color(),
                        );
                        ui.painter().text(
                            center + Vec2::new(0.0, 15.0),
                            egui::Align2::CENTER_CENTER,
                            if st.ac == Some(true) { "AC" } else { "BAT" },
                            egui::FontId::proportional(10.5),
                            muted(),
                        );

                        ui.add_space(10.0);
                        ui.vertical(|ui| {
                            eyebrow(ui, "POWER & BATTERY");
                            ui.add_space(2.0);
                            match st.ac {
                                Some(true) => pill(
                                    ui,
                                    "AC Connected",
                                    emerald(),
                                    emerald_bg(),
                                    emerald_border(),
                                ),
                                Some(false) => {
                                    pill(ui, "On Battery", amber(), amber_bg(), amber_border())
                                }
                                None => pill(ui, "Power Unknown", muted(), surface_alt(), border()),
                            }
                            ui.add_space(4.0);
                            let rate_str = tel
                                .rate_mw
                                .map(|mw| format!("{:+.1} W", mw as f32 / 1000.0))
                                .unwrap_or_else(|| "—".into());
                            let time_str = tel
                                .time_remaining_min
                                .map(|m| {
                                    if m >= 60 {
                                        format!("{}h {:02}m left", m / 60, m % 60)
                                    } else {
                                        format!("{m}m left")
                                    }
                                })
                                .unwrap_or_else(|| {
                                    if st.ac == Some(true) {
                                        "Plugged in".into()
                                    } else {
                                        "Estimating".into()
                                    }
                                });
                            ui.label(
                                RichText::new(format!("{rate_str} · {time_str}"))
                                    .size(15.0)
                                    .strong(),
                            );
                            let health_str = match (tel.health_pct, tel.cycle_count) {
                                (Some(h), Some(c)) => format!("Health {h}% · {c} cycles"),
                                (Some(h), None) => format!("Health {h}%"),
                                (None, Some(c)) => format!("{c} charge cycles"),
                                (None, None) => "Battery telemetry ready".into(),
                            };
                            small(ui, health_str);
                        });
                    });

                    ui.add_space(10.0);
                    ui.separator();
                    ui.add_space(4.0);
                    ui.columns(3, |mcols| {
                        mcols[0].vertical(|ui| {
                            small(ui, "PROFILE");
                            ui.label(
                                RichText::new(if current_profile.is_empty() {
                                    "Unavailable".into()
                                } else {
                                    pretty(&current_profile)
                                })
                                .size(15.0)
                                .strong(),
                            );
                        });
                        mcols[1].vertical(|ui| {
                            small(ui, "VOLTAGE");
                            ui.label(
                                RichText::new(
                                    tel.voltage_mv
                                        .map(|mv| format!("{:.2} V", mv as f32 / 1000.0))
                                        .unwrap_or("—".into()),
                                )
                                .size(15.0)
                                .strong(),
                            );
                        });
                        mcols[2].vertical(|ui| {
                            small(ui, "REMAINING");
                            ui.label(
                                RichText::new(
                                    tel.remaining_mwh
                                        .map(|mwh| format!("{:.1} Wh", mwh as f32 / 1000.0))
                                        .unwrap_or("—".into()),
                                )
                                .size(15.0)
                                .strong(),
                            );
                        });
                    });
                });

            // Right: Smart Management + Charge Boost
            tinted_card(smart_bg(), smart_border())
                .inner_margin(Margin::same(13))
                .show(&mut cols[1], |ui| {
                    ui.set_min_height(172.0);
                    ui.set_min_width(ui.available_width());
                    ui.horizontal(|ui| {
                        ui.vertical(|ui| {
                            eyebrow(ui, "ADAPTIVE ENGINE");
                            ui.label(RichText::new("Smart management").size(19.0).strong());
                        });
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            let on = self.snap.smart.enabled;
                            if switch(
                                ui,
                                "smart_toggle",
                                on,
                                if on {
                                    "Turn Smart Mode off"
                                } else {
                                    "Turn Smart Mode on"
                                },
                                self.prefs.reduce_motion,
                            )
                            .clicked()
                            {
                                self.send(Command::Smart(!on, self.snap.smart.prepare));
                            }
                            small(ui, if on { "Active" } else { "Off" });
                        });
                    });
                    ui.add_space(4.0);
                    let reason = if self.snap.paused {
                        "Automation paused".to_string()
                    } else if !self.snap.hold.is_empty() && self.snap.smart.enabled {
                        self.snap.hold.clone()
                    } else if self.snap.smart.enabled {
                        self.snap.insight.reason.clone()
                    } else {
                        "Enable Smart Mode to adapt power & charging automatically.".into()
                    };
                    ui.label(RichText::new(reason).size(15.0).strong().color(accent()));
                    small(
                        ui,
                        format!(
                            "{} learned charging sessions{}",
                            self.snap.smart.samples,
                            self.snap
                                .insight
                                .connected_minutes
                                .map(|m| format!(" · AC {}h {:02}m", m / 60, m % 60))
                                .unwrap_or_default()
                        ),
                    );
                    ui.add_space(6.0);
                    ui.horizontal_wrapped(|ui| {
                        if self.snap.hold.is_empty() {
                            if ui
                                .add_enabled(self.snap.smart.enabled, egui::Button::new("Pause 1h"))
                                .clicked()
                            {
                                self.send(Command::PauseSmart(60));
                            }
                            if ui
                                .add_enabled(self.snap.smart.enabled, egui::Button::new("Pause 4h"))
                                .clicked()
                            {
                                self.send(Command::PauseSmart(240));
                            }
                        } else if primary_btn(ui, "Resume Smart").clicked() {
                            self.send(Command::ResumeSmart);
                        }
                        let mut predict = self.snap.smart.prepare;
                        if ui.checkbox(&mut predict, "Predictive charge").changed() {
                            self.send(Command::Smart(self.snap.smart.enabled, predict));
                        }
                    });

                    ui.add_space(4.0);
                    ui.separator();
                    ui.horizontal(|ui| {
                        ui.vertical(|ui| {
                            ui.label(RichText::new("Charge for a trip").size(13.5).strong());
                            small(
                                ui,
                                if self.snap.boost.is_empty() {
                                    "Temporary 2h full charge"
                                } else {
                                    &self.snap.boost
                                },
                            );
                        });
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if !self.snap.boost.is_empty() {
                                if ui.button("End & restore").clicked() {
                                    self.send(Command::EndBoost);
                                }
                            } else {
                                let avail =
                                    crate::boost::Boost::new(&self.snap.controls, 2).is_some();
                                if ui
                                    .add_enabled(
                                        avail && !self.snap.busy,
                                        egui::Button::new("Charge 2h"),
                                    )
                                    .clicked()
                                {
                                    self.send(Command::ChargeBoost(2));
                                }
                            }
                        });
                    });
                });
        });

        ui.add_space(8.0);

        // Live Telemetry Sparklines Row
        ui.columns(2, |cols| {
            card()
                .inner_margin(Margin::same(13))
                .show(&mut cols[0], |ui| {
                    ui.set_min_width(ui.available_width());
                    ui.horizontal(|ui| {
                        ui.vertical(|ui| {
                            eyebrow(ui, "LIVE CPU LOAD");
                            let cpu_str = self
                                .snap
                                .insight
                                .cpu
                                .map(|n| format!("{n}%"))
                                .unwrap_or("—".into());
                            ui.label(RichText::new(cpu_str).size(22.0).strong());
                        });
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::TOP), |ui| {
                            pill(ui, "System", accent(), smart_bg(), smart_border());
                        });
                    });
                    ui.add_space(4.0);
                    sparkline(ui, &self.snap.cpu_history, accent(), 30.0);
                });

            card()
                .inner_margin(Margin::same(12))
                .show(&mut cols[1], |ui| {
                    ui.set_min_width(ui.available_width());
                    ui.horizontal(|ui| {
                        ui.vertical(|ui| {
                            eyebrow(ui, "MEMORY USAGE");
                            let mem_str = if mem.total_mb > 0 {
                                format!(
                                    "{:.1} / {:.1} GB ({}%)",
                                    mem.used_mb as f32 / 1024.0,
                                    mem.total_mb as f32 / 1024.0,
                                    mem.percent
                                )
                            } else {
                                "—".into()
                            };
                            ui.label(RichText::new(mem_str).size(19.0).strong());
                        });
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::TOP), |ui| {
                            if ui.button("Trim RAM").clicked() {
                                self.send(Command::TrimMemory);
                            }
                        });
                    });
                    ui.add_space(4.0);
                    let ram_col = if mem.percent >= 85 {
                        amber()
                    } else {
                        emerald()
                    };
                    sparkline(ui, &self.snap.ram_history, ram_col, 30.0);
                });
        });

        ui.add_space(8.0);
        ui.horizontal(|ui| {
            ui.label(RichText::new("Power profiles").size(17.0).strong());
            small(ui, " · Instant profile switching or Ctrl + Alt + 1 / 2 / 3");
        });
        ui.add_space(4.0);

        ui.columns(3, |cols| {
            for (i, (mode, label, desc, key, icon_kind)) in [
                (
                    "quiet",
                    "Quiet",
                    "Lower fan noise & draw",
                    "Ctrl+Alt+1",
                    IconKind::Leaf,
                ),
                (
                    "balanced",
                    "Balanced",
                    "Smart daily performance",
                    "Ctrl+Alt+2",
                    IconKind::Scale,
                ),
                (
                    "performance",
                    "Performance",
                    "Max CPU & thermal headroom",
                    "Ctrl+Alt+3",
                    IconKind::Flame,
                ),
            ]
            .into_iter()
            .enumerate()
            {
                let selected = current_profile == mode
                    || match mode {
                        "quiet" => matches!(current_profile.as_str(), "low-power" | "cool"),
                        "balanced" => current_profile == "balance",
                        _ => current_profile == "high-performance",
                    };
                let frame = (if selected {
                    tinted_card(smart_bg(), accent())
                } else {
                    card()
                })
                .inner_margin(Margin::same(12));
                frame.show(&mut cols[i], |ui| {
                    ui.set_min_width(ui.available_width());
                    ui.horizontal(|ui| {
                        paint_icon(
                            ui,
                            icon_kind,
                            18.0,
                            if selected { accent() } else { muted() },
                        );
                        ui.label(RichText::new(label).size(17.0).strong().color(if selected {
                            accent()
                        } else {
                            text_color()
                        }));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if selected {
                                pill(ui, "ACTIVE", accent(), panel(), accent());
                            } else {
                                small(ui, key);
                            }
                        });
                    });
                    small(ui, desc);
                    ui.add_space(5.0);
                    let btn = egui::Button::new(
                        RichText::new(if selected {
                            "Selected"
                        } else {
                            "Apply profile"
                        })
                        .strong()
                        .color(if selected {
                            primary_text()
                        } else {
                            text_color()
                        }),
                    )
                    .fill(if selected {
                        primary_fill()
                    } else {
                        button_bg()
                    })
                    .stroke(Stroke::new(
                        1.0_f32,
                        if selected { primary_fill() } else { border() },
                    ))
                    .min_size(Vec2::new(ui.available_width(), 29.0));
                    if ui.add_enabled(!self.snap.busy, btn).clicked() {
                        self.send(Command::Profile(mode.into()));
                    }
                });
            }
        });

        ui.add_space(8.0);
        // Quick Feature Shortcuts Row
        let awake_active = self.snap.awake.mode != AwakeMode::Off;
        let awake_lbl = self.snap.awake.label.clone();

        #[cfg(windows)]
        {
            let wa_ok = self.snap.whatsapp_status.is_protected_fully;
            let wa_live = self.snap.whatsapp_status.live_guard_enabled;
            let protected_len = self.snap.protected_apps.len();
            ui.columns(2, |cols| {
                card()
                    .inner_margin(Margin::same(12))
                    .show(&mut cols[0], |ui| {
                        ui.set_min_width(ui.available_width());
                        ui.horizontal(|ui| {
                            paint_icon(
                                ui,
                                IconKind::WhatsApp,
                                20.0,
                                if wa_ok { whatsapp_green() } else { amber() },
                            );
                            ui.vertical(|ui| {
                                ui.label(RichText::new("Efficiency Mode").size(15.0).strong());
                                small(
                                    ui,
                                    format!(
                                        "{} · {} exempted apps",
                                        if wa_ok && wa_live {
                                            "WhatsApp fixed"
                                        } else if wa_ok {
                                            "WhatsApp policy active"
                                        } else {
                                            "WhatsApp fix available"
                                        },
                                        protected_len
                                    ),
                                );
                            });
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    if ui.button("Open").clicked() {
                                        self.page = Page::EfficiencyMode;
                                    }
                                    if !wa_ok && emerald_btn(ui, "Fix WhatsApp").clicked() {
                                        self.send(Command::FixWhatsApp { restart: true });
                                    }
                                },
                            );
                        });
                    });

                card()
                    .inner_margin(Margin::same(12))
                    .show(&mut cols[1], |ui| {
                        ui.set_min_width(ui.available_width());
                        ui.horizontal(|ui| {
                            paint_icon(
                                ui,
                                IconKind::Coffee,
                                20.0,
                                if awake_active { amber() } else { muted() },
                            );
                            ui.vertical(|ui| {
                                ui.label(RichText::new("Keep Awake").size(15.5).strong());
                                small(ui, &awake_lbl);
                            });
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    if ui.button("Tools").clicked() {
                                        self.page = Page::Tools;
                                    }
                                    if awake_active {
                                        if ui.button("Turn Off").clicked() {
                                            self.send(Command::SetAwake(AwakeMode::Off, None));
                                        }
                                    } else if ui.button("Keep On 1h").clicked() {
                                        self.send(Command::SetAwake(
                                            AwakeMode::KeepDisplayOn,
                                            Some(60),
                                        ));
                                    }
                                },
                            );
                        });
                    });
            });
        }
        #[cfg(not(windows))]
        {
            card().inner_margin(Margin::same(12)).show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                ui.horizontal(|ui| {
                    paint_icon(
                        ui,
                        IconKind::Coffee,
                        20.0,
                        if awake_active { amber() } else { muted() },
                    );
                    ui.vertical(|ui| {
                        ui.label(RichText::new("Keep Awake").size(15.5).strong());
                        small(ui, &awake_lbl);
                    });
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.button("Tools").clicked() {
                            self.page = Page::Tools;
                        }
                        if awake_active {
                            if ui.button("Turn Off").clicked() {
                                self.send(Command::SetAwake(AwakeMode::Off, None));
                            }
                        } else if ui.button("Keep On 1h").clicked() {
                            self.send(Command::SetAwake(AwakeMode::KeepDisplayOn, Some(60)));
                        }
                    });
                });
            });
        }
    }

    fn hardware(&mut self, ui: &mut egui::Ui) {
        page_header(
            ui,
            "WORKSPACE / HARDWARE",
            "Hardware controls",
            "Only controls exposed by your detected firmware and operating system.",
            |ui| {
                if ui.button("Rescan").clicked() {
                    self.send(Command::Scan);
                }
            },
        );

        let tel = self.snap.battery_health.clone();
        if tel.design_mwh.is_some() || tel.full_mwh.is_some() || tel.cycle_count.is_some() {
            card().show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                ui.horizontal(|ui| {
                    eyebrow(ui, "BATTERY DIAGNOSTICS");
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if let Some(h) = tel.health_pct {
                            pill(
                                ui,
                                &format!("{h}% Health"),
                                if h >= 85 { emerald() } else { amber() },
                                if h >= 85 { emerald_bg() } else { amber_bg() },
                                if h >= 85 {
                                    emerald_border()
                                } else {
                                    amber_border()
                                },
                            );
                        }
                    });
                });
                ui.add_space(6.0);
                ui.columns(4, |cols| {
                    for (idx, (lbl, val)) in [
                        (
                            "DESIGN CAPACITY",
                            tel.design_mwh
                                .map(|v| format!("{:.2} Wh", v as f32 / 1000.0))
                                .unwrap_or("—".into()),
                        ),
                        (
                            "FULL CHARGE",
                            tel.full_mwh
                                .map(|v| format!("{:.2} Wh", v as f32 / 1000.0))
                                .unwrap_or("—".into()),
                        ),
                        (
                            "CHARGE CYCLES",
                            tel.cycle_count.map(|c| c.to_string()).unwrap_or("—".into()),
                        ),
                        (
                            "LIVE POWER",
                            tel.rate_mw
                                .map(|r| format!("{:+.1} W", r as f32 / 1000.0))
                                .unwrap_or("—".into()),
                        ),
                    ]
                    .into_iter()
                    .enumerate()
                    {
                        cols[idx].vertical(|ui| {
                            small(ui, lbl);
                            ui.label(RichText::new(val).size(17.0).strong());
                        });
                    }
                });
                if let Some(h) = tel.health_pct {
                    ui.add_space(8.0);
                    progress_bar(
                        ui,
                        h as f32 / 100.0,
                        if h >= 85 { emerald() } else { amber() },
                        7.0,
                    );
                }
            });
            ui.add_space(10.0);
        }

        if self.snap.controls.is_empty() {
            card().show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                ui.label(RichText::new("No supported controls detected yet.").strong());
                small(
                    ui,
                    "Check device drivers and permissions, or run device diagnostics in Settings.",
                );
            });
            ui.add_space(10.0);
        }

        let controls = self.snap.controls.clone();
        for c in controls {
            if c.id == "brightness" {
                card().show(ui, |ui| {
                    ui.set_min_width(ui.available_width());
                    let current_val = c.value.parse::<u8>().unwrap_or(75).clamp(5, 100);
                    let mut draft = self.brightness_draft.unwrap_or(current_val);
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(c.label).size(17.0).strong());
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            pill(
                                ui,
                                &format!("{draft}%"),
                                accent(),
                                smart_bg(),
                                smart_border(),
                            );
                        });
                    });
                    small(ui, c.detail);
                    ui.add_space(8.0);
                    let slider = ui.add_enabled(
                        !self.snap.busy,
                        egui::Slider::new(&mut draft, 5..=100)
                            .suffix("%")
                            .show_value(false),
                    );
                    if slider.changed() {
                        self.brightness_draft = Some(draft);
                    }
                    if slider.drag_stopped() || (slider.clicked() && !slider.dragged()) {
                        self.brightness_draft = None;
                        self.send(Command::Set("brightness".into(), draft.to_string()));
                    }
                    ui.add_space(4.0);
                    ui.horizontal_wrapped(|ui| {
                        for preset in [10u8, 25, 50, 75, 100] {
                            let active = current_val == preset;
                            let btn = egui::Button::new(
                                RichText::new(format!("{preset}%")).color(if active {
                                    primary_text()
                                } else {
                                    text_color()
                                }),
                            )
                            .fill(if active { primary_fill() } else { button_bg() })
                            .stroke(Stroke::new(
                                1.0_f32,
                                if active { primary_fill() } else { border() },
                            ));
                            if ui.add_enabled(!self.snap.busy, btn).clicked() {
                                self.brightness_draft = None;
                                self.send(Command::Set("brightness".into(), preset.to_string()));
                            }
                        }
                    });
                });
                ui.add_space(8.0);
                continue;
            }

            card().show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                let suffix = match c.id {
                    "refresh_rate" => " Hz",
                    "limit" | "keyboard" => "%",
                    _ => "",
                };
                ui.horizontal(|ui| {
                    ui.label(RichText::new(c.label).size(17.0).strong());
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        pill(
                            ui,
                            &format!("{}{suffix}", pretty(&c.value)),
                            accent(),
                            smart_bg(),
                            smart_border(),
                        );
                    });
                });
                small(ui, c.detail);
                ui.add_space(8.0);
                ui.horizontal_wrapped(|ui| {
                    for v in &c.options {
                        let selected = *v == c.value;
                        let label = format!("{}{suffix}", pretty(v));
                        let btn =
                            egui::Button::new(RichText::new(label).strong().color(if selected {
                                primary_text()
                            } else {
                                text_color()
                            }))
                            .fill(if selected {
                                primary_fill()
                            } else {
                                button_bg()
                            })
                            .stroke(Stroke::new(
                                1.0_f32,
                                if selected { primary_fill() } else { border() },
                            ))
                            .min_size(Vec2::new(82.0, 30.0));
                        if ui.add_enabled(!self.snap.busy, btn).clicked() {
                            self.send(Command::Set(c.id.into(), v.clone()));
                        }
                    }
                });
            });
            ui.add_space(8.0);
        }

        ui.add_space(4.0);
        card().show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.label(RichText::new("Missing a hardware control?").size(16.5).strong());
            small(
                ui,
                "Some vendor features (like Lenovo GameZone thermal modes) require administrator access or model-specific drivers.",
            );
            ui.add_space(6.0);
            ui.horizontal_wrapped(|ui| {
                if ui.button("Run diagnostics").clicked() {
                    self.page = Page::Settings;
                    self.send(Command::Diagnostics);
                }
                #[cfg(windows)]
                if !self.snap.is_elevated && ui.button("Restart as administrator").clicked() {
                    match win::restart_elevated() {
                        Ok(()) => {
                            self.exiting = true;
                            ui.ctx().send_viewport_cmd(ViewportCommand::Close);
                        }
                        Err(e) => self.local_error = e,
                    }
                }
            });
        });
    }

    #[cfg(windows)]
    fn efficiency_mode(&mut self, ui: &mut egui::Ui) {
        page_header(
            ui,
            "WINDOWS PROCESS PRIORITY",
            "Efficiency Mode",
            "Prevent Windows 11 Efficiency Mode (EcoQoS) from throttling WhatsApp or any application you choose.",
            |ui| {
                if ui.button("Refresh status").clicked() {
                    self.send(Command::RefreshAppGuard);
                }
            },
        );

        let wa = self.snap.whatsapp_status.clone();
        let hero_frame = if wa.is_protected_fully {
            tinted_card(emerald_bg(), emerald_border())
        } else {
            tinted_card(panel(), whatsapp_green())
        };

        hero_frame.show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.horizontal(|ui| {
                paint_icon(ui, IconKind::WhatsApp, 28.0, whatsapp_green());
                ui.vertical(|ui| {
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new("WhatsApp Desktop — Disable Efficiency Mode")
                                .size(19.0)
                                .strong(),
                        );
                        if wa.is_protected_fully && wa.live_guard_enabled {
                            pill(ui, "Protected", emerald(), panel(), emerald_border());
                        } else if wa.is_protected_fully {
                            pill(ui, "Policy Active", emerald(), panel(), emerald_border());
                        } else {
                            pill(
                                ui,
                                "Throttling Possible",
                                amber(),
                                amber_bg(),
                                amber_border(),
                            );
                        }
                    });
                    small(
                        ui,
                        "One-click permanent fix for WhatsApp Desktop and its embedded WebView2 runtime.",
                    );
                });
            });

            ui.add_space(8.0);
            Frame::new()
                .fill(panel())
                .stroke(Stroke::new(1.0_f32, border()))
                .corner_radius(CornerRadius::same(9))
                .inner_margin(Margin::symmetric(12, 9))
                .show(ui, |ui| {
                    ui.set_min_width(ui.available_width());
                    ui.label(RichText::new("Why this is needed").size(13.5).strong());
                    small(
                        ui,
                        "Windows 11 automatically puts WhatsApp Desktop and its WebView2 processes into Efficiency Mode (EcoQoS) whenever the window is minimized, covered by another window, or idle. This throttles CPU scheduling and timers — causing delayed messages, late notifications, and sluggish wake-ups.",
                    );
                });

            ui.add_space(8.0);
            ui.label(RichText::new("What this fix does").size(13.5).strong());
            ui.add_space(3.0);

            ui.columns(4, |cols| {
                let proc_sub = format!(
                    "Clears EcoQoS live ({} app, {} WebView2)",
                    wa.running_count, wa.webview2_count
                );
                let uwp_sub = if wa.installed_pfns.is_empty() {
                    "Allows Store app background execution".to_string()
                } else {
                    format!(
                        "Allows Store background & Battery Saver bypass ({} pkg)",
                        wa.installed_pfns.len()
                    )
                };
                let uwp_ok = wa.uwp_bg_active || wa.installed_pfns.is_empty();
                let tiles = [
                    (
                        "Live EcoQoS Guard",
                        if wa.live_guard_enabled { "Active" } else { "Off" },
                        wa.live_guard_enabled,
                        proc_sub.as_str(),
                    ),
                    (
                        "IFEO Registry Policy",
                        if wa.ifeo_active { "Active" } else { "Not set" },
                        wa.ifeo_active,
                        "Sets UseEcoQoS = 0 across reboots & updates",
                    ),
                    (
                        "WebView2 Anti-Throttle",
                        if wa.webview2_flags_active {
                            "Active"
                        } else {
                            "Not set"
                        },
                        wa.webview2_flags_active,
                        "Disables timer & occlusion throttling flags",
                    ),
                    (
                        "Background Access",
                        if wa.uwp_bg_active {
                            "Allowed"
                        } else if wa.installed_pfns.is_empty() {
                            "N/A"
                        } else {
                            "Restricted"
                        },
                        uwp_ok,
                        uwp_sub.as_str(),
                    ),
                ];
                for (idx, (title_s, state_s, ok, sub)) in tiles.into_iter().enumerate() {
                    Frame::new()
                        .fill(panel())
                        .stroke(Stroke::new(
                            1.0_f32,
                            if ok { emerald_border() } else { border() },
                        ))
                        .corner_radius(CornerRadius::same(9))
                        .inner_margin(Margin::same(10))
                        .show(&mut cols[idx], |ui| {
                            ui.set_min_height(74.0);
                            ui.set_min_width(ui.available_width());
                            small(ui, title_s);
                            ui.label(
                                RichText::new(state_s)
                                    .size(14.5)
                                    .strong()
                                    .color(if ok { emerald() } else { amber() }),
                            );
                            small(ui, sub);
                        });
                }
            });

            ui.add_space(10.0);
            ui.horizontal_wrapped(|ui| {
                let primary_label = if wa.is_protected_fully {
                    "Re-apply & Restart WhatsApp"
                } else {
                    "Fix WhatsApp Permanently"
                };
                if ui
                    .add_enabled(
                        !self.snap.busy,
                        egui::Button::new(
                            RichText::new(primary_label).strong().color(Color32::WHITE),
                        )
                        .fill(whatsapp_green())
                        .stroke(Stroke::NONE)
                        .corner_radius(CornerRadius::same(8))
                        .min_size(Vec2::new(190.0, 36.0)),
                    )
                    .clicked()
                {
                    self.send(Command::FixWhatsApp {
                        restart: self.wa_restart,
                    });
                }
                ui.checkbox(&mut self.wa_restart, "Restart WhatsApp to apply immediately");
                if wa.ifeo_active || wa.webview2_flags_active || wa.uwp_bg_active {
                    if ui.button("Revert Fix").clicked() {
                        self.send(Command::RevertWhatsApp);
                    }
                }
            });
            ui.add_space(3.0);
            small(
                ui,
                "Prompts for Administrator permission once to apply the permanent Windows policy. Use Revert Fix anytime to undo.",
            );
        });

        ui.add_space(14.0);

        // Quick-Add Presets
        ui.label(RichText::new("Quick-add popular apps").size(16.5).strong());
        small(
            ui,
            "Exempt an app immediately so Windows keeps it responsive in the background.",
        );
        ui.add_space(4.0);
        ui.horizontal_wrapped(|ui| {
            for preset in ecoguard::presets() {
                let already = self
                    .snap
                    .protected_apps
                    .iter()
                    .any(|a| a.name.eq_ignore_ascii_case(&preset.name));
                let label = if already {
                    format!("Added · {}", preset.name)
                } else {
                    format!("+ {}", preset.name)
                };
                let btn = egui::Button::new(RichText::new(label).color(if already {
                    emerald()
                } else {
                    text_color()
                }))
                .fill(if already { emerald_bg() } else { button_bg() })
                .stroke(Stroke::new(
                    1.0_f32,
                    if already { emerald_border() } else { border() },
                ));
                if ui.add_enabled(!already && !self.snap.busy, btn).clicked() {
                    self.send(Command::AddProtectedApp {
                        app: preset,
                        apply_permanent: false,
                    });
                }
            }
        });

        ui.add_space(12.0);

        // Add Any App Card
        card().show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.label(
                RichText::new("Disable Efficiency Mode for any app")
                    .size(17.5)
                    .strong(),
            );
            small(
                ui,
                "Pick any running app on your computer or enter an executable name to exempt it from Windows EcoQoS throttling.",
            );
            ui.add_space(8.0);

            ui.columns(2, |cols| {
                cols[0].vertical(|ui| {
                    ui.label(RichText::new("Pick from running apps").size(13.5).strong());
                    ui.add(
                        egui::TextEdit::singleline(&mut self.app_search)
                            .hint_text("Filter running processes…")
                            .desired_width(ui.available_width()),
                    );
                    ui.add_space(4.0);
                    let query = self.app_search.trim().to_ascii_lowercase();
                    let running = self.snap.running_apps.clone();
                    Frame::new()
                        .fill(surface_alt())
                        .stroke(Stroke::new(1.0_f32, border()))
                        .corner_radius(CornerRadius::same(8))
                        .inner_margin(Margin::same(6))
                        .show(ui, |ui| {
                            egui::ScrollArea::vertical()
                                .id_salt("running_apps_scroll")
                                .max_height(172.0)
                                .show(ui, |ui| {
                                    ui.set_min_width(ui.available_width());
                                    let mut shown = 0usize;
                                    for item in &running {
                                        if !query.is_empty() && !item.exe.contains(&query) {
                                            continue;
                                        }
                                        shown += 1;
                                        let selected = self
                                            .app_exe
                                            .trim()
                                            .eq_ignore_ascii_case(&item.exe);
                                        let txt = if item.count > 1 {
                                            format!("{} ({})", item.exe, item.count)
                                        } else {
                                            item.exe.clone()
                                        };
                                        if ui.selectable_label(selected, txt).clicked() {
                                            self.app_exe = item.exe.clone();
                                            self.app_name = nice_display_name(&item.exe);
                                        }
                                    }
                                    if shown == 0 {
                                        small(ui, "No matching running processes found.");
                                    }
                                });
                        });
                });

                cols[1].vertical(|ui| {
                    ui.label(RichText::new("App configuration").size(13.5).strong());
                    small(ui, "Display name");
                    ui.add(
                        egui::TextEdit::singleline(&mut self.app_name)
                            .hint_text("e.g. OBS Studio")
                            .desired_width(ui.available_width()),
                    );
                    small(ui, "Executable name(s) (comma-separated)");
                    ui.add(
                        egui::TextEdit::singleline(&mut self.app_exe)
                            .hint_text("e.g. obs64.exe")
                            .desired_width(ui.available_width()),
                    );
                    small(ui, "UWP / Store package keyword (optional)");
                    ui.add(
                        egui::TextEdit::singleline(&mut self.app_pattern)
                            .hint_text("Optional, e.g. WhatsApp or MSTeams")
                            .desired_width(ui.available_width()),
                    );
                    ui.add_space(4.0);
                    small(ui, "Target CPU priority");
                    ui.horizontal(|ui| {
                        for (idx, lbl) in ["Normal", "Above Normal", "High"].into_iter().enumerate() {
                            let active = self.app_priority == idx;
                            let btn = egui::Button::new(RichText::new(lbl).size(12.5).color(
                                if active { primary_text() } else { text_color() },
                            ))
                            .fill(if active { primary_fill() } else { button_bg() })
                            .stroke(Stroke::new(
                                1.0_f32,
                                if active { primary_fill() } else { border() },
                            ));
                            if ui.add(btn).clicked() {
                                self.app_priority = idx;
                            }
                        }
                    });
                    ui.add_space(4.0);
                    ui.checkbox(&mut self.app_live, "Keep EcoQoS cleared automatically (Live Guard)");
                    ui.checkbox(&mut self.app_webview2, "Also exempt child WebView2 processes");
                    ui.checkbox(
                        &mut self.app_permanent,
                        "Apply permanent Windows IFEO policy now (prompts UAC)",
                    );
                    ui.add_space(6.0);
                    if primary_btn(ui, "Add Exemption").clicked() {
                        let exes = ecoguard::normalize_exe_list(&self.app_exe);
                        if exes.is_empty() {
                            self.local_error =
                                "Enter a valid executable name (for example discord.exe).".into();
                        } else {
                            self.local_error.clear();
                            let name = if self.app_name.trim().is_empty() {
                                nice_display_name(&exes[0])
                            } else {
                                self.app_name.trim().to_string()
                            };
                            let prio = match self.app_priority {
                                1 => "above_normal",
                                2 => "high",
                                _ => "normal",
                            }
                            .to_string();
                            let app = ProtectedApp {
                                name,
                                executables: exes,
                                package_pattern: self.app_pattern.trim().to_string(),
                                include_webview2: self.app_webview2,
                                priority: prio,
                                live_guard: self.app_live,
                                permanent_policy: self.app_permanent,
                            };
                            let perm = self.app_permanent;
                            self.send(Command::AddProtectedApp {
                                app,
                                apply_permanent: perm,
                            });
                            self.app_name.clear();
                            self.app_exe.clear();
                            self.app_pattern.clear();
                        }
                    }
                });
            });
        });

        ui.add_space(14.0);
        ui.label(
            RichText::new(format!(
                "Exempted applications ({})",
                self.snap.protected_apps.len()
            ))
            .size(17.5)
            .strong(),
        );
        ui.add_space(6.0);

        if self.snap.protected_apps.is_empty() {
            card().show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                small(
                    ui,
                    "No applications exempted yet. Click 'Fix WhatsApp Permanently' or pick any app above.",
                );
            });
        } else {
            let apps = self.snap.protected_apps.clone();
            let statuses = self.snap.app_guard_statuses.clone();
            for (idx, app) in apps.iter().enumerate() {
                let st = statuses
                    .get(idx)
                    .or_else(|| statuses.iter().find(|s| s.name == app.name));
                let running_cnt = st.map(|s| s.running_count).unwrap_or(0);
                let wv_cnt = st.map(|s| s.webview2_count).unwrap_or(0);
                let ifeo = st.is_some_and(|s| s.ifeo_active);
                let uwp = st.is_some_and(|s| s.uwp_bg_active);
                let wv_flags = st.is_some_and(|s| s.webview2_flags_active);

                card().show(ui, |ui| {
                    ui.set_min_width(ui.available_width());
                    ui.horizontal_wrapped(|ui| {
                        ui.vertical(|ui| {
                            ui.horizontal(|ui| {
                                ui.label(RichText::new(&app.name).size(16.0).strong());
                                if running_cnt > 0 {
                                    let run_lbl = if wv_cnt > 0 {
                                        format!("Running ({running_cnt} + {wv_cnt} WebView2)")
                                    } else {
                                        format!("Running ({running_cnt})")
                                    };
                                    pill(ui, &run_lbl, emerald(), emerald_bg(), emerald_border());
                                } else {
                                    pill(ui, "Not running", muted(), surface_alt(), border());
                                }
                                if ifeo {
                                    pill(
                                        ui,
                                        "IFEO Permanent",
                                        accent(),
                                        smart_bg(),
                                        smart_border(),
                                    );
                                }
                                if uwp {
                                    pill(ui, "UWP BG", emerald(), emerald_bg(), emerald_border());
                                }
                                if wv_flags {
                                    pill(ui, "WebView2", accent(), smart_bg(), smart_border());
                                }
                                pill(
                                    ui,
                                    &format!("Priority: {}", pretty(&app.priority)),
                                    muted(),
                                    surface_alt(),
                                    border(),
                                );
                            });
                            small(ui, app.executables.join(", "));
                        });

                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui.button("Remove").clicked() {
                                self.send(Command::RemoveProtectedApp {
                                    name: app.name.clone(),
                                    remove_policy: ifeo,
                                });
                            }
                            if ifeo {
                                if ui.button("Remove Policy").clicked() {
                                    self.send(Command::RemoveAppPermanentPolicy(app.name.clone()));
                                }
                            } else if ui.button("Apply Permanent").clicked() {
                                self.send(Command::ApplyAppPermanentPolicy(app.name.clone()));
                            }
                            let mut live = app.live_guard;
                            if switch(
                                ui,
                                ("live_guard", &app.name),
                                live,
                                "Toggle live EcoQoS clearing",
                                self.prefs.reduce_motion,
                            )
                            .clicked()
                            {
                                live = !live;
                                self.send(Command::ToggleAppLiveGuard {
                                    name: app.name.clone(),
                                    enabled: live,
                                });
                            }
                            small(ui, "Live Guard");
                        });
                    });
                });
                ui.add_space(6.0);
            }
        }
    }

    fn tools(&mut self, ui: &mut egui::Ui) {
        page_header(
            ui,
            "UTILITIES & WORKFLOWS",
            "Power-user tools",
            "Keep your laptop awake, reclaim memory, apply instant scenes, and run diagnostics.",
            |_| {},
        );

        let awake = self.snap.awake.clone();
        let mem = self.snap.memory.clone();

        ui.columns(2, |cols| {
            // Keep Awake
            card().show(&mut cols[0], |ui| {
                ui.set_min_height(190.0);
                ui.set_min_width(ui.available_width());
                ui.horizontal(|ui| {
                    paint_icon(
                        ui,
                        IconKind::Coffee,
                        20.0,
                        if awake.mode != AwakeMode::Off {
                            amber()
                        } else {
                            muted()
                        },
                    );
                    ui.label(RichText::new("Keep Awake (Caffeine)").size(17.5).strong());
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if awake.mode != AwakeMode::Off {
                            pill(ui, "Active", amber(), amber_bg(), amber_border());
                        } else {
                            pill(ui, "Off", muted(), surface_alt(), border());
                        }
                    });
                });
                small(ui, &awake.label);
                ui.add_space(8.0);
                small(ui, "Wake behavior");
                ui.horizontal(|ui| {
                    for (mode, lbl) in [
                        (AwakeMode::KeepDisplayOn, "Keep Display On"),
                        (AwakeMode::SystemOnly, "System Only"),
                    ] {
                        let active = self.awake_mode == mode;
                        let btn = egui::Button::new(RichText::new(lbl).color(if active {
                            primary_text()
                        } else {
                            text_color()
                        }))
                        .fill(if active { primary_fill() } else { button_bg() })
                        .stroke(Stroke::new(
                            1.0_f32,
                            if active { primary_fill() } else { border() },
                        ));
                        if ui.add(btn).clicked() {
                            self.awake_mode = mode;
                            if awake.mode != AwakeMode::Off {
                                self.send(Command::SetAwake(mode, None));
                            }
                        }
                    }
                });
                ui.add_space(6.0);
                small(ui, "Duration");
                ui.horizontal_wrapped(|ui| {
                    if ui
                        .add(
                            egui::Button::new("Off")
                                .fill(if awake.mode == AwakeMode::Off {
                                    selected_bg()
                                } else {
                                    button_bg()
                                }),
                        )
                        .clicked()
                    {
                        self.send(Command::SetAwake(AwakeMode::Off, None));
                    }
                    for (mins, lbl) in [
                        (Some(30), "30m"),
                        (Some(60), "1h"),
                        (Some(120), "2h"),
                        (None, "Indefinite"),
                    ] {
                        if ui.button(lbl).clicked() {
                            self.send(Command::SetAwake(self.awake_mode, mins));
                        }
                    }
                });
            });

            // Smart Memory
            card().show(&mut cols[1], |ui| {
                ui.set_min_height(190.0);
                ui.set_min_width(ui.available_width());
                ui.horizontal(|ui| {
                    paint_icon(ui, IconKind::Memory, 20.0, accent());
                    ui.label(RichText::new("Smart Memory").size(17.5).strong());
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let col = if mem.percent >= 85 { amber() } else { emerald() };
                        pill(
                            ui,
                            &format!("{}% Used", mem.percent),
                            col,
                            if mem.percent >= 85 {
                                amber_bg()
                            } else {
                                emerald_bg()
                            },
                            if mem.percent >= 85 {
                                amber_border()
                            } else {
                                emerald_border()
                            },
                        );
                    });
                });
                if mem.total_mb > 0 {
                    ui.add_space(6.0);
                    ui.label(
                        RichText::new(format!(
                            "{:.1} GB used · {:.1} GB free of {:.1} GB",
                            mem.used_mb as f32 / 1024.0,
                            mem.available_mb as f32 / 1024.0,
                            mem.total_mb as f32 / 1024.0
                        ))
                        .size(14.5)
                        .strong(),
                    );
                    ui.add_space(6.0);
                    progress_bar(
                        ui,
                        mem.percent as f32 / 100.0,
                        if mem.percent >= 85 { amber() } else { emerald() },
                        8.0,
                    );
                }
                ui.add_space(8.0);
                small(
                    ui,
                    "Safely trims idle process working sets via native OS memory management without closing apps.",
                );
                ui.add_space(8.0);
                if primary_btn(ui, "Optimize RAM Now").clicked() {
                    self.send(Command::TrimMemory);
                }
            });
        });

        ui.add_space(14.0);
        ui.label(RichText::new("Quick scenes").size(18.0).strong());
        small(
            ui,
            "Apply coordinated power, charging, display, and awake presets in one click.",
        );
        ui.add_space(6.0);

        let scenes = [
            (
                "desk",
                "Desk Docked",
                "Balanced power · Conservation charge (or 80% limit) · Keep Awake off",
            ),
            (
                "battery_saver",
                "On the Go",
                "Quiet power · 40% brightness · Lowest panel refresh rate",
            ),
            (
                "presentation",
                "Presentation",
                "Balanced power · 85% brightness · Keep Display On for 2h",
            ),
            (
                "heavy_work",
                "Heavy Workload",
                if cfg!(windows) {
                    "Performance profile · Max refresh rate · Clear Efficiency Mode"
                } else {
                    "Performance profile · Max refresh rate"
                },
            ),
        ];

        for row in scenes.chunks(2) {
            ui.columns(2, |cols| {
                for (i, (id, name, desc)) in row.iter().enumerate() {
                    card().show(&mut cols[i], |ui| {
                        ui.set_min_width(ui.available_width());
                        ui.horizontal(|ui| {
                            ui.label(RichText::new(*name).size(15.5).strong());
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    if ui
                                        .add_enabled(!self.snap.busy, egui::Button::new("Apply"))
                                        .clicked()
                                    {
                                        self.send(Command::ApplyScene((*id).into()));
                                    }
                                },
                            );
                        });
                        ui.add_space(2.0);
                        small(ui, *desc);
                    });
                }
            });
            ui.add_space(8.0);
        }

        ui.add_space(6.0);
        card().show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.label(RichText::new("System utilities & tweaks").size(17.0).strong());
            if let Some(gm) = self.snap.game_mode {
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.label(RichText::new("Windows Game Mode").size(14.5).strong());
                        small(
                            ui,
                            "Reduces background OS activity and stabilizes frame pacing during games.",
                        );
                    });
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if switch(
                            ui,
                            "game_mode_toggle",
                            gm,
                            "Toggle Windows Game Mode",
                            self.prefs.reduce_motion,
                        )
                        .clicked()
                        {
                            self.send(Command::SetGameMode(!gm));
                        }
                        small(ui, if gm { "On" } else { "Off" });
                    });
                });
                ui.separator();
            }
            ui.add_space(6.0);
            ui.horizontal_wrapped(|ui| {
                if ui.button("Generate Battery Report").clicked() {
                    self.send(Command::RunQuickAction(QuickAction::BatteryReport));
                }
                if ui.button("Flush DNS Cache").clicked() {
                    self.send(Command::RunQuickAction(QuickAction::FlushDns));
                }
                #[cfg(windows)]
                if ui.button("Restart Windows Explorer").clicked() {
                    self.send(Command::RunQuickAction(QuickAction::RestartExplorer));
                }
            });
        });
    }

    fn automation(&mut self, ui: &mut egui::Ui) {
        page_header(
            ui,
            "RULES & TRIGGERS",
            "Automation",
            "Create explicit rules. The first matching rule for each control wins.",
            |_| {},
        );

        card().show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.label(RichText::new("Rule execution").size(16.0).strong());
                    small(
                        ui,
                        "Rules take priority over Smart Mode and apply when conditions change.",
                    );
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let mut p = self.snap.paused;
                    if switch(
                        ui,
                        "pause_all_rules",
                        !p,
                        "Enable or pause all automation rules",
                        self.prefs.reduce_motion,
                    )
                    .clicked()
                    {
                        p = !p;
                        self.send(Command::Pause(p));
                    }
                    small(ui, if p { "Paused" } else { "Active" });
                });
            });
        });

        ui.add_space(10.0);
        let mut new_rules = self.snap.rules.clone();
        if new_rules.is_empty() {
            card().show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                small(
                    ui,
                    "No custom rules yet. Smart Mode handles default power & battery care automatically.",
                );
            });
        }

        let mut edited = false;
        let mut remove = None;
        let mut move_up = None;
        let mut move_down = None;
        let len = new_rules.len();

        for (i, r) in new_rules.iter_mut().enumerate() {
            card().show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                ui.horizontal_wrapped(|ui| {
                    if ui.checkbox(&mut r.enabled, "").changed() {
                        edited = true;
                    }
                    let cond = match r.trigger.as_str() {
                        "ac" => "When plugged into AC".to_string(),
                        "battery" => "When running on battery".to_string(),
                        "below" => format!("Battery <= {}%", r.argument),
                        "above" => format!("Battery >= {}%", r.argument),
                        "process" => format!("App running: {}", r.argument),
                        "absent" => format!("App not running: {}", r.argument),
                        _ => format!("{} {}", pretty(&r.trigger), r.argument),
                    };
                    ui.label(RichText::new(cond).strong());
                    pill(
                        ui,
                        &format!("{} → {}", pretty(&r.control), pretty(&r.value)),
                        accent(),
                        smart_bg(),
                        smart_border(),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.button("Remove").clicked() {
                            remove = Some(i);
                        }
                        if ui
                            .add_enabled(i + 1 < len, egui::Button::new("Down"))
                            .clicked()
                        {
                            move_down = Some(i);
                        }
                        if ui.add_enabled(i > 0, egui::Button::new("Up")).clicked() {
                            move_up = Some(i);
                        }
                    });
                });
            });
            ui.add_space(6.0);
        }

        if let Some(i) = remove {
            new_rules.remove(i);
            edited = true;
        }
        if let Some(i) = move_up {
            if i > 0 && i < new_rules.len() {
                new_rules.swap(i - 1, i);
                edited = true;
            }
        }
        if let Some(i) = move_down {
            if i + 1 < new_rules.len() {
                new_rules.swap(i, i + 1);
                edited = true;
            }
        }
        if edited {
            self.send(Command::Rules(new_rules));
        }

        ui.add_space(10.0);
        card().show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.label(RichText::new("New automation rule").size(17.5).strong());
            let ts = [
                ("ac", "When plugged in"),
                ("battery", "When on battery"),
                ("below", "Battery at or below (%)"),
                ("above", "Battery at or above (%)"),
                ("process", "App is running"),
                ("absent", "App is not running"),
            ];
            self.trigger = self.trigger.min(ts.len() - 1);

            ui.add_space(6.0);
            small(ui, "WHEN");
            egui::ComboBox::from_id_salt("trigger")
                .width(340.0)
                .selected_text(ts[self.trigger].1)
                .show_ui(ui, |ui| {
                    for (i, t) in ts.iter().enumerate() {
                        ui.selectable_value(&mut self.trigger, i, t.1);
                    }
                });

            if self.trigger == 2 || self.trigger == 3 {
                ui.add(
                    egui::TextEdit::singleline(&mut self.argument)
                        .hint_text("Battery percentage (0–100)")
                        .desired_width(340.0),
                );
            } else if self.trigger >= 4 {
                ui.horizontal_wrapped(|ui| {
                    ui.add(
                        egui::TextEdit::singleline(&mut self.argument)
                            .hint_text("Executable name, e.g. code.exe")
                            .desired_width(240.0),
                    );
                    egui::ComboBox::from_id_salt("rule_pick_running")
                        .selected_text("Pick running app…")
                        .width(180.0)
                        .show_ui(ui, |ui| {
                            ui.add(
                                egui::TextEdit::singleline(&mut self.rule_app_search)
                                    .hint_text("Filter…"),
                            );
                            let q = self.rule_app_search.trim().to_ascii_lowercase();
                            for item in &self.snap.running_apps {
                                if !q.is_empty() && !item.exe.contains(&q) {
                                    continue;
                                }
                                if ui.selectable_label(false, &item.exe).clicked() {
                                    self.argument = item.exe.clone();
                                }
                            }
                        });
                });
            }

            let controls = self.snap.controls.clone();
            if controls.is_empty() {
                small(
                    ui,
                    "Detect at least one hardware control before creating rules.",
                );
                return;
            }
            self.control = self.control.min(controls.len() - 1);
            let prev = self.control;
            small(ui, "SET CONTROL");
            egui::ComboBox::from_id_salt("control")
                .width(340.0)
                .selected_text(controls[self.control].label)
                .show_ui(ui, |ui| {
                    for (i, c) in controls.iter().enumerate() {
                        ui.selectable_value(&mut self.control, i, c.label);
                    }
                });
            if self.control != prev {
                self.value = 0;
            }
            let c = &controls[self.control];
            if c.options.is_empty() {
                return;
            }
            self.value = self.value.min(c.options.len() - 1);
            small(ui, "TO VALUE");
            egui::ComboBox::from_id_salt("value")
                .width(340.0)
                .selected_text(pretty(&c.options[self.value]))
                .show_ui(ui, |ui| {
                    for (i, v) in c.options.iter().enumerate() {
                        ui.selectable_value(&mut self.value, i, pretty(v));
                    }
                });

            ui.add_space(8.0);
            if primary_btn(ui, "Add rule").clicked() {
                let arg = if self.trigger >= 2 {
                    self.argument.trim()
                } else {
                    ""
                };
                if arg.contains(['\t', '\r', '\n']) {
                    self.local_error = "Invalid rule argument".into();
                    return;
                }
                let raw = format!(
                    "1\t{}\t{}\t{}\t{}",
                    ts[self.trigger].0, arg, c.id, c.options[self.value]
                );
                if let Some(r) = Rule::parse(&raw) {
                    let mut all = self.snap.rules.clone();
                    all.push(r);
                    self.send(Command::Rules(all));
                    self.local_error.clear();
                } else {
                    self.local_error = "Check the rule argument.".into();
                }
            }
        });
    }

    fn settings(&mut self, ui: &mut egui::Ui) {
        page_header(
            ui,
            "PREFERENCES & SYSTEM",
            "Settings",
            "Appearance, background startup, global shortcuts, and device diagnostics.",
            |ui| {
                if ui.button("Exit PulseControl").clicked() {
                    self.exiting = true;
                    ui.ctx().send_viewport_cmd(ViewportCommand::Close);
                }
            },
        );

        card().show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.label(RichText::new("Appearance").size(17.0).strong());
                    small(
                        ui,
                        "Follow your OS appearance or lock to Light / Dark mode.",
                    );
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    for m in [ThemeMode::Dark, ThemeMode::Light, ThemeMode::System] {
                        let active = self.prefs.theme == m;
                        let btn = egui::Button::new(RichText::new(m.label()).color(if active {
                            primary_text()
                        } else {
                            text_color()
                        }))
                        .fill(if active { primary_fill() } else { button_bg() })
                        .stroke(Stroke::new(
                            1.0_f32,
                            if active { primary_fill() } else { border() },
                        ));
                        if ui.add(btn).clicked() && !active {
                            self.set_theme_mode(ui.ctx(), m);
                        }
                    }
                });
            });
            ui.add_space(4.0);
            if ui
                .checkbox(&mut self.prefs.reduce_motion, "Reduce animations")
                .changed()
            {
                if let Err(e) = self.prefs.save() {
                    self.local_error = e;
                }
            }
        });

        ui.add_space(8.0);
        card().show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.label(RichText::new("Background operation").size(17.0).strong());
            #[cfg(windows)]
            {
                small(
                    ui,
                    if self.win.tray.is_some() {
                        "Closing the window keeps PulseControl in the system tray. Right-click the tray icon for quick controls or Exit."
                    } else {
                        "Tray icon unavailable. Closing minimizes to keep automation running."
                    },
                );
                if !self.win.tray_error.is_empty() {
                    small(ui, format!("Tray: {}", self.win.tray_error));
                }
                let mut start = self.win.startup;
                if ui
                    .checkbox(&mut start, "Launch in the background when I sign in")
                    .changed()
                {
                    match win::set_startup(start) {
                        Ok(()) => self.win.startup = start,
                        Err(e) => self.local_error = e,
                    }
                }
            }
            #[cfg(not(windows))]
            {
                small(
                    ui,
                    "Closing minimizes PulseControl to keep background rules & Smart Mode active.",
                );
                let mut on = prefs::startup_enabled();
                if ui
                    .checkbox(&mut on, "Launch in the background when I sign in")
                    .changed()
                {
                    if let Err(e) = prefs::set_startup(on) {
                        self.local_error = e;
                    }
                }
            }
        });

        ui.add_space(8.0);
        card().show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.label(RichText::new("Keyboard shortcuts").size(17.0).strong());
            #[cfg(windows)]
            {
                let mut enabled = self.win.enabled;
                if ui
                    .checkbox(&mut enabled, "Enable global quick-profile shortcuts")
                    .changed()
                {
                    self.win.hotkeys(enabled);
                    self.prefs.hotkeys = self.win.enabled;
                    if let Err(e) = self.prefs.save() {
                        self.local_error = e;
                    }
                }
                small(
                    ui,
                    "Ctrl + Alt + 1 Quiet · Ctrl + Alt + 2 Balanced · Ctrl + Alt + 3 Performance",
                );
                if !self.win.error.is_empty() {
                    ui.label(RichText::new(&self.win.error).color(coral()));
                }
            }
            #[cfg(not(windows))]
            small(
                ui,
                "Bind desktop shortcuts to `pulsecontrol set CONTROL VALUE`.",
            );
        });

        ui.add_space(8.0);
        card().show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.label(RichText::new("Privacy & learning").size(17.0).strong());
            small(
                ui,
                format!(
                    "Smart Mode stores only aggregate AC session timing locally ({} sessions, avg {:.0} min). No cloud or telemetry.",
                    self.snap.smart.samples, self.snap.smart.average_minutes
                ),
            );
            ui.add_space(6.0);
            ui.horizontal_wrapped(|ui| {
                if ui.button("Reset learned habits").clicked() {
                    self.send(Command::ResetLearning);
                }
                if ui.button("Run onboarding again").clicked() {
                    self.setup_smart = self.snap.smart.enabled;
                    self.setup_predict = self.snap.smart.prepare;
                    self.onboarding = Some(0);
                }
            });
        });

        ui.add_space(8.0);
        card().show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.label(RichText::new("Device diagnostics").size(17.0).strong());
            small(
                ui,
                "Inspect hardware interfaces, battery telemetry, and driver permissions.",
            );
            ui.add_space(6.0);
            ui.horizontal_wrapped(|ui| {
                if ui
                    .add_enabled(!self.snap.busy, egui::Button::new("Run diagnostics"))
                    .clicked()
                {
                    self.send(Command::Diagnostics);
                }
                if ui
                    .add_enabled(!self.snap.busy, egui::Button::new("Rescan controls"))
                    .clicked()
                {
                    self.send(Command::Scan);
                }
                if !self.snap.diagnostics.is_empty() && ui.button("Copy diagnostics").clicked() {
                    ui.ctx().copy_text(self.snap.diagnostics.join("\n"));
                }
                #[cfg(windows)]
                if !self.snap.is_elevated && ui.button("Restart as administrator").clicked() {
                    match win::restart_elevated() {
                        Ok(()) => {
                            self.exiting = true;
                            ui.ctx().send_viewport_cmd(ViewportCommand::Close);
                        }
                        Err(e) => self.local_error = e,
                    }
                }
            });
            if !self.snap.diagnostics.is_empty() {
                ui.add_space(6.0);
                Frame::new()
                    .fill(surface_alt())
                    .stroke(Stroke::new(1.0_f32, border()))
                    .corner_radius(CornerRadius::same(8))
                    .inner_margin(Margin::same(10))
                    .show(ui, |ui| {
                        ui.set_min_width(ui.available_width());
                        for d in &self.snap.diagnostics {
                            ui.label(RichText::new(d).monospace().size(12.0));
                        }
                    });
            }
        });

        ui.add_space(8.0);
        card().show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.label(RichText::new("Activity log").size(17.0).strong());
            ui.add_space(4.0);
            Frame::new()
                .fill(surface_alt())
                .stroke(Stroke::new(1.0_f32, border()))
                .corner_radius(CornerRadius::same(8))
                .inner_margin(Margin::same(10))
                .show(ui, |ui| {
                    ui.set_min_width(ui.available_width());
                    egui::ScrollArea::vertical()
                        .id_salt("activity_log_scroll")
                        .max_height(180.0)
                        .show(ui, |ui| {
                            if self.snap.logs.is_empty() {
                                small(ui, "No activity recorded yet.");
                            } else {
                                for r in self.snap.logs.iter().rev().take(40) {
                                    ui.label(RichText::new(r).monospace().size(12.0));
                                }
                            }
                        });
                });
        });
    }
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
        #[cfg(feature = "preview-capture")]
        if let Ok(path) = std::env::var("PULSE_PREVIEW_CAPTURE") {
            if !self.preview_requested {
                if self.preview_started.elapsed().as_secs() >= 2 && !self.snap.busy {
                    self.preview_requested = true;
                    ctx.send_viewport_cmd(ViewportCommand::Screenshot(egui::UserData::default()));
                } else {
                    ctx.request_repaint_after(std::time::Duration::from_millis(180));
                }
            }
            for event in ctx.input(|i| i.events.clone()) {
                if let egui::Event::Screenshot { image, .. } = event {
                    let mut data =
                        format!("P6\n{} {}\n255\n", image.size[0], image.size[1]).into_bytes();
                    for pixel in &image.pixels {
                        data.extend_from_slice(&[pixel.r(), pixel.g(), pixel.b()]);
                    }
                    let _ = std::fs::write(&path, data);
                    self.exiting = true;
                    ctx.send_viewport_cmd(ViewportCommand::Close);
                }
            }
        }

        let dark = resolve_dark(ctx, self.prefs.theme);
        if dark != self.resolved_dark {
            self.resolved_dark = dark;
            apply_theme(ctx, dark);
        }

        while let Ok(s) = self.rx.try_recv() {
            self.snap = s;
        }

        #[cfg(feature = "preview-capture")]
        if std::env::var("PULSE_PREVIEW_DEMO").as_deref() == Ok("1") {
            self.snap.status.model = "Lenovo Yoga 7 2-in-1 14ILL10".into();
            self.snap.status.ac = Some(false);
            self.snap.status.battery = Some(78);
            self.snap.battery_health = crate::hardware::BatteryTelemetry {
                design_mwh: Some(70000),
                full_mwh: Some(67200),
                remaining_mwh: Some(52416),
                rate_mw: Some(-10450),
                voltage_mv: Some(7680),
                cycle_count: Some(62),
                time_remaining_min: Some(301),
                health_pct: Some(96),
            };
            self.snap.memory = crate::tools::MemoryInfo {
                total_mb: 16384,
                used_mb: 9830,
                available_mb: 6554,
                percent: 60,
            };
            self.snap.cpu_history = vec![
                14, 16, 15, 19, 24, 22, 18, 21, 29, 26, 20, 17, 15, 18, 23, 19, 16, 18,
            ];
            self.snap.ram_history = vec![
                56, 57, 57, 58, 59, 61, 60, 59, 60, 62, 61, 60, 59, 60, 61, 60,
            ];
            self.snap.insight.cpu = Some(18);
            self.snap.insight.connected_minutes = Some(95);
            self.snap.smart.enabled = true;
            self.snap.smart.samples = 12;
            self.snap.insight.reason = "On battery · efficiency & battery protection active".into();
            self.snap.controls = vec![
                crate::hardware::Control {
                    id: "power",
                    label: "Windows power & intelligent cooling",
                    value: "balanced".into(),
                    options: vec!["quiet".into(), "balanced".into(), "performance".into()],
                    detail: "Switches Windows power overlay & Lenovo intelligent cooling.",
                },
                crate::hardware::Control {
                    id: "charge",
                    label: "Battery charging",
                    value: "conservation".into(),
                    options: vec!["normal".into(), "conservation".into(), "rapid".into()],
                    detail: "Conservation uses your firmware-defined charge limit.",
                },
                crate::hardware::Control {
                    id: "usb",
                    label: "Always-on USB",
                    value: "sleep".into(),
                    options: vec!["off".into(), "sleep".into(), "always".into()],
                    detail: "USB charging while asleep or off, if supported.",
                },
                crate::hardware::Control {
                    id: "brightness",
                    label: "Internal display brightness",
                    value: "75".into(),
                    options: vec![
                        "10".into(),
                        "25".into(),
                        "50".into(),
                        "75".into(),
                        "100".into(),
                    ],
                    detail: "Built-in display only.",
                },
                crate::hardware::Control {
                    id: "refresh_rate",
                    label: "Display refresh rate",
                    value: "120".into(),
                    options: vec!["60".into(), "120".into()],
                    detail: "Panel refresh rates supported at current resolution (Hz).",
                },
            ];
            #[cfg(windows)]
            {
                let wa = ecoguard::whatsapp_app();
                let discord = ProtectedApp {
                    name: "Discord".into(),
                    executables: vec!["discord.exe".into()],
                    package_pattern: String::new(),
                    include_webview2: false,
                    priority: "normal".into(),
                    live_guard: true,
                    permanent_policy: false,
                };
                let teams = ProtectedApp {
                    name: "Microsoft Teams".into(),
                    executables: vec!["ms-teams.exe".into()],
                    package_pattern: "MSTeams".into(),
                    include_webview2: true,
                    priority: "normal".into(),
                    live_guard: true,
                    permanent_policy: true,
                };
                self.snap.protected_apps = vec![wa, discord, teams];
                self.snap.app_guard_statuses = vec![
                    ecoguard::AppGuardStatus {
                        name: "WhatsApp Desktop".into(),
                        running_count: 1,
                        webview2_count: 7,
                        ifeo_active: true,
                        uwp_bg_active: true,
                        webview2_flags_active: true,
                    },
                    ecoguard::AppGuardStatus {
                        name: "Discord".into(),
                        running_count: 4,
                        webview2_count: 0,
                        ifeo_active: false,
                        uwp_bg_active: false,
                        webview2_flags_active: false,
                    },
                    ecoguard::AppGuardStatus {
                        name: "Microsoft Teams".into(),
                        running_count: 2,
                        webview2_count: 5,
                        ifeo_active: true,
                        uwp_bg_active: true,
                        webview2_flags_active: true,
                    },
                ];
                self.snap.whatsapp_status = ecoguard::WhatsAppStatus {
                    installed_pfns: vec!["5319275A.WhatsAppDesktop_cv1g1gvanyjgm".into()],
                    running_count: 1,
                    webview2_count: 7,
                    live_guard_enabled: true,
                    ifeo_active: true,
                    webview2_flags_active: true,
                    uwp_bg_active: true,
                    is_protected_fully: true,
                };
                self.snap.running_apps = vec![
                    ecoguard::RunningAppInfo {
                        exe: "chrome.exe".into(),
                        count: 12,
                    },
                    ecoguard::RunningAppInfo {
                        exe: "code.exe".into(),
                        count: 6,
                    },
                    ecoguard::RunningAppInfo {
                        exe: "discord.exe".into(),
                        count: 4,
                    },
                    ecoguard::RunningAppInfo {
                        exe: "ms-teams.exe".into(),
                        count: 2,
                    },
                    ecoguard::RunningAppInfo {
                        exe: "spotify.exe".into(),
                        count: 5,
                    },
                    ecoguard::RunningAppInfo {
                        exe: "whatsapp.exe".into(),
                        count: 1,
                    },
                ];
            }
            #[cfg(not(windows))]
            {
                self.snap.running_apps = vec![
                    crate::ecoguard::RunningAppInfo {
                        exe: "chrome".into(),
                        count: 8,
                    },
                    crate::ecoguard::RunningAppInfo {
                        exe: "code".into(),
                        count: 4,
                    },
                ];
            }
            self.snap.awake = crate::tools::AwakeStatus {
                mode: AwakeMode::KeepDisplayOn,
                deadline: None,
                label: "Display & system awake · 1h 45m left".into(),
            };
            self.snap.game_mode = Some(true);
        }

        #[cfg(windows)]
        {
            while let Ok(e) = self.win.events.try_recv() {
                match e {
                    win::Event::Show => {
                        ctx.send_viewport_cmd(ViewportCommand::Visible(true));
                        ctx.send_viewport_cmd(ViewportCommand::Minimized(false));
                        ctx.send_viewport_cmd(ViewportCommand::Focus);
                    }
                    win::Event::Exit => {
                        self.exiting = true;
                        ctx.send_viewport_cmd(ViewportCommand::Close);
                    }
                }
            }
            if self.background {
                self.background = false;
                if self.win.tray.is_some() {
                    ctx.send_viewport_cmd(ViewportCommand::Visible(false));
                } else {
                    ctx.send_viewport_cmd(ViewportCommand::Minimized(true));
                }
            }
            if ctx.input(|i| i.viewport().close_requested())
                && !self.exiting
                && self.prefs.start_hidden
            {
                ctx.send_viewport_cmd(ViewportCommand::CancelClose);
                if self.win.tray.is_some() {
                    ctx.send_viewport_cmd(ViewportCommand::Visible(false));
                } else {
                    ctx.send_viewport_cmd(ViewportCommand::Minimized(true));
                }
            }
        }
        #[cfg(not(windows))]
        {
            if self.background {
                self.background = false;
                ctx.send_viewport_cmd(ViewportCommand::Minimized(true));
            }
            if ctx.input(|i| i.viewport().close_requested())
                && !self.exiting
                && self.prefs.start_hidden
            {
                ctx.send_viewport_cmd(ViewportCommand::CancelClose);
                ctx.send_viewport_cmd(ViewportCommand::Minimized(true));
            }
        }

        if self.onboarding.is_some() {
            self.onboarding_ui(ctx);
            return;
        }

        self.sidebar(ctx);

        egui::CentralPanel::default()
            .frame(
                Frame::new()
                    .fill(bg())
                    .inner_margin(Margin::symmetric(24, 18)),
            )
            .show(ctx, |ui| {
                if self.snap.busy {
                    ui.horizontal(|ui| {
                        ui.spinner();
                        small(ui, "Working with system…");
                    });
                }
                self.notice_banner(ui);

                if self.page != self.last_page {
                    self.last_page = self.page;
                    self.page_started = std::time::Instant::now();
                }
                let t = if self.prefs.reduce_motion {
                    1.0
                } else {
                    (self.page_started.elapsed().as_secs_f32() / 0.16).min(1.0)
                };
                if t < 1.0 {
                    ctx.request_repaint();
                }
                ui.multiply_opacity(0.75 + 0.25 * (1.0 - (1.0 - t) * (1.0 - t)));

                egui::ScrollArea::vertical().show(ui, |ui| match self.page {
                    Page::Overview => self.overview(ui),
                    Page::Hardware => self.hardware(ui),
                    #[cfg(windows)]
                    Page::EfficiencyMode => self.efficiency_mode(ui),
                    Page::Tools => self.tools(ui),
                    Page::Automation => self.automation(ui),
                    Page::Settings => self.settings(ui),
                });
            });
    }
}

impl Drop for App {
    fn drop(&mut self) {
        let _ = self.tx.send(Command::Shutdown);
    }
}

pub fn run() -> eframe::Result {
    let background = std::env::args().any(|x| x == "--background");
    let opts = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("PulseControl")
            .with_icon(egui::IconData {
                rgba: include_bytes!("../assets/icon.rgba").to_vec(),
                width: 64,
                height: 64,
            })
            .with_inner_size([1180.0, 780.0])
            .with_min_inner_size([960.0, 620.0]),
        renderer: eframe::Renderer::Glow,
        vsync: true,
        ..Default::default()
    };
    eframe::run_native(
        "PulseControl",
        opts,
        Box::new(move |cc| Ok(Box::new(App::new(cc, background)))),
    )
}
