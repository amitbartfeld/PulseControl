#[cfg(windows)]
use crate::ecoguard::{self, ProtectedApp};
use crate::{
    engine::{self, Command, Snapshot},
    prefs::{self, Preferences, ThemeMode},
    rules::Rule,
    smart::Features,
    tools::{AwakeMode, QuickAction},
};
use eframe::egui::{
    self, Align, Align2, Color32, CornerRadius, CursorIcon, FontFamily, FontId, Frame, Layout,
    Margin, Painter, Rect, Response, RichText, Sense, Shadow, Stroke, StrokeKind, Ui, Vec2,
    ViewportCommand,
};
use std::sync::mpsc::{Receiver, Sender};
use std::time::{Duration, Instant};

// ───────────────────────────── Palette ─────────────────────────────
//
// Warm neutrals with a single accent. Dark mode uses a lime "signal" accent,
// light mode uses ink-black primary actions with a deep olive accent.

thread_local! {
    static DARK: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    static REDUCE: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

fn is_dark() -> bool {
    DARK.with(|v| v.get())
}
fn reduced() -> bool {
    REDUCE.with(|v| v.get())
}
fn themed(light: [u8; 3], dark: [u8; 3]) -> Color32 {
    let c = if is_dark() { dark } else { light };
    Color32::from_rgb(c[0], c[1], c[2])
}

fn bg() -> Color32 {
    themed([246, 245, 242], [16, 16, 18])
}
fn sidebar_bg() -> Color32 {
    themed([239, 238, 234], [11, 11, 13])
}
fn surface() -> Color32 {
    themed([255, 255, 255], [23, 23, 26])
}
fn raised() -> Color32 {
    themed([242, 241, 237], [33, 33, 37])
}
fn track() -> Color32 {
    themed([235, 233, 228], [30, 30, 34])
}
fn thumb() -> Color32 {
    themed([255, 255, 255], [52, 52, 58])
}
fn nav_highlight() -> Color32 {
    themed([228, 226, 220], [29, 29, 33])
}
fn line() -> Color32 {
    themed([229, 227, 221], [37, 37, 42])
}
fn line_strong() -> Color32 {
    themed([208, 205, 198], [62, 62, 68])
}
fn text() -> Color32 {
    themed([27, 26, 23], [236, 236, 239])
}
fn muted() -> Color32 {
    themed([106, 102, 94], [150, 150, 159])
}
fn faint() -> Color32 {
    themed([158, 154, 146], [100, 100, 108])
}
fn accent() -> Color32 {
    themed([72, 118, 12], [197, 240, 74])
}
fn accent_soft() -> Color32 {
    themed([236, 243, 222], [35, 42, 20])
}
fn primary_fill() -> Color32 {
    themed([27, 26, 23], [197, 240, 74])
}
fn on_primary() -> Color32 {
    themed([255, 255, 255], [17, 19, 9])
}
fn warn() -> Color32 {
    themed([176, 104, 8], [240, 182, 72])
}
fn bad() -> Color32 {
    themed([190, 48, 48], [242, 112, 104])
}
#[cfg(windows)]
fn wa_green() -> Color32 {
    themed([22, 150, 74], [37, 211, 102])
}

fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    let l = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    Color32::from_rgba_premultiplied(
        l(a.r(), b.r()),
        l(a.g(), b.g()),
        l(a.b(), b.b()),
        l(a.a(), b.a()),
    )
}
fn alpha(c: Color32, a: u8) -> Color32 {
    Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), a)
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
    let r8 = CornerRadius::same(8);
    v.panel_fill = bg();
    v.window_fill = surface();
    v.window_stroke = Stroke::new(1.0_f32, line());
    v.window_corner_radius = CornerRadius::same(10);
    v.menu_corner_radius = CornerRadius::same(8);
    v.window_shadow = Shadow {
        offset: [0, 6],
        blur: 24,
        spread: 0,
        color: Color32::from_black_alpha(if dark { 90 } else { 28 }),
    };
    v.popup_shadow = v.window_shadow;
    v.extreme_bg_color = themed([251, 250, 248], [19, 19, 22]);
    v.faint_bg_color = raised();
    v.code_bg_color = track();
    v.override_text_color = Some(text());
    v.hyperlink_color = accent();
    v.interact_cursor = Some(CursorIcon::PointingHand);
    v.slider_trailing_fill = true;
    v.text_cursor.stroke = Stroke::new(2.0_f32, accent());

    v.widgets.noninteractive.bg_fill = surface();
    v.widgets.noninteractive.weak_bg_fill = surface();
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, line());
    v.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, text());
    v.widgets.noninteractive.corner_radius = r8;

    v.widgets.inactive.bg_fill = raised();
    v.widgets.inactive.weak_bg_fill = raised();
    v.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, line());
    v.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, text());
    v.widgets.inactive.corner_radius = r8;

    let hover = mix(raised(), line_strong(), 0.45);
    v.widgets.hovered.bg_fill = hover;
    v.widgets.hovered.weak_bg_fill = hover;
    v.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, line_strong());
    v.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, text());
    v.widgets.hovered.corner_radius = r8;
    v.widgets.hovered.expansion = 0.0;

    v.widgets.active.bg_fill = line_strong();
    v.widgets.active.weak_bg_fill = line_strong();
    v.widgets.active.bg_stroke = Stroke::new(1.0_f32, line_strong());
    v.widgets.active.fg_stroke = Stroke::new(1.0_f32, text());
    v.widgets.active.corner_radius = r8;
    v.widgets.active.expansion = 0.0;

    v.widgets.open = v.widgets.hovered;

    v.selection.bg_fill = mix(bg(), accent(), if dark { 0.35 } else { 0.25 });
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

// ───────────────────────────── Type ─────────────────────────────

fn install_fonts(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();
    let base = fonts
        .families
        .get(&FontFamily::Proportional)
        .cloned()
        .unwrap_or_default();
    for name in ["semibold", "display"] {
        fonts
            .families
            .insert(FontFamily::Name(name.into()), base.clone());
    }
    #[cfg(windows)]
    {
        let dir = std::env::var("WINDIR").unwrap_or_else(|_| r"C:\Windows".into());
        for (key, file, family) in [
            ("segoe", "segoeui.ttf", FontFamily::Proportional),
            (
                "segoe_sb",
                "seguisb.ttf",
                FontFamily::Name("semibold".into()),
            ),
            (
                "bahnschrift",
                "bahnschrift.ttf",
                FontFamily::Name("display".into()),
            ),
        ] {
            if let Ok(bytes) = std::fs::read(format!(r"{dir}\Fonts\{file}")) {
                fonts
                    .font_data
                    .insert(key.into(), egui::FontData::from_owned(bytes).into());
                fonts
                    .families
                    .entry(family)
                    .or_default()
                    .insert(0, key.into());
            }
        }
    }
    ctx.set_fonts(fonts);
}

fn f_body(size: f32) -> FontId {
    FontId::proportional(size)
}
fn f_semi(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("semibold".into()))
}
fn f_disp(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("display".into()))
}

fn text_label(ui: &mut Ui, s: impl Into<String>, font: FontId, color: Color32) -> Response {
    ui.add(
        egui::Label::new(RichText::new(s.into()).font(font).color(color))
            .selectable(false)
            .wrap(),
    )
}
fn para(ui: &mut Ui, s: impl Into<String>) -> Response {
    text_label(ui, s, f_body(13.0), muted())
}
fn caption(ui: &mut Ui, s: impl Into<String>) -> Response {
    text_label(ui, s, f_body(12.0), faint())
}
fn strong(ui: &mut Ui, s: impl Into<String>) -> Response {
    text_label(ui, s, f_semi(14.0), text())
}
fn text_width(ui: &Ui, s: &str, font: FontId) -> f32 {
    ui.fonts(|f| {
        f.layout_no_wrap(s.to_owned(), font, Color32::WHITE)
            .size()
            .x
    })
}

// ───────────────────────────── Motion ─────────────────────────────

fn dur(secs: f32) -> f32 {
    if reduced() {
        0.0001
    } else {
        secs
    }
}
fn ease_out(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    1.0 - (1.0 - t).powi(3)
}
fn anim_bool(ui: &Ui, id: egui::Id, on: bool, secs: f32) -> f32 {
    ui.ctx().animate_bool_with_time(id, on, dur(secs))
}

// ───────────────────────────── Icons ─────────────────────────────

#[derive(Clone, Copy)]
enum IconKind {
    Home,
    Battery,
    Chip,
    Bolt,
    #[cfg(windows)]
    Shield,
    Sliders,
    Gear,
    #[cfg(windows)]
    WhatsApp,
}

fn draw_icon(p: &Painter, rect: Rect, kind: IconKind, color: Color32) {
    let size = rect.width();
    let s = Stroke::new((size * 0.095).max(1.4), color);
    let pt = |x: f32, y: f32| egui::pos2(rect.left() + size * x, rect.top() + size * y);
    match kind {
        IconKind::Home => {
            p.line(vec![pt(0.16, 0.46), pt(0.50, 0.17), pt(0.84, 0.46)], s);
            p.line(
                vec![
                    pt(0.25, 0.40),
                    pt(0.25, 0.83),
                    pt(0.75, 0.83),
                    pt(0.75, 0.40),
                ],
                s,
            );
        }
        IconKind::Battery => {
            let body = Rect::from_min_max(pt(0.10, 0.28), pt(0.80, 0.72));
            p.rect_stroke(body, CornerRadius::same(2), s, StrokeKind::Middle);
            p.rect_filled(
                Rect::from_min_max(pt(0.84, 0.42), pt(0.90, 0.58)),
                CornerRadius::same(1),
                color,
            );
            p.rect_filled(
                Rect::from_min_max(pt(0.22, 0.40), pt(0.52, 0.60)),
                CornerRadius::same(1),
                color,
            );
        }
        IconKind::Chip => {
            let core = Rect::from_min_max(pt(0.26, 0.26), pt(0.74, 0.74));
            p.rect_stroke(core, CornerRadius::same(3), s, StrokeKind::Middle);
            for t in [0.40, 0.60] {
                p.line_segment([pt(t, 0.12), pt(t, 0.26)], s);
                p.line_segment([pt(t, 0.74), pt(t, 0.88)], s);
                p.line_segment([pt(0.12, t), pt(0.26, t)], s);
                p.line_segment([pt(0.74, t), pt(0.88, t)], s);
            }
        }
        IconKind::Bolt => {
            p.line(
                vec![
                    pt(0.56, 0.12),
                    pt(0.26, 0.54),
                    pt(0.49, 0.54),
                    pt(0.44, 0.88),
                    pt(0.74, 0.46),
                    pt(0.51, 0.46),
                    pt(0.56, 0.12),
                ],
                s,
            );
        }
        #[cfg(windows)]
        IconKind::Shield => {
            p.line(
                vec![
                    pt(0.50, 0.13),
                    pt(0.80, 0.24),
                    pt(0.77, 0.56),
                    pt(0.50, 0.87),
                    pt(0.23, 0.56),
                    pt(0.20, 0.24),
                    pt(0.50, 0.13),
                ],
                s,
            );
        }
        IconKind::Sliders => {
            for (y, x) in [(0.28, 0.36), (0.50, 0.64), (0.72, 0.44)] {
                p.line_segment([pt(0.16, y), pt(0.84, y)], s);
                p.rect_filled(
                    Rect::from_center_size(pt(x, y), Vec2::new(size * 0.12, size * 0.22)),
                    CornerRadius::same(1),
                    color,
                );
            }
        }
        IconKind::Gear => {
            let c = rect.center();
            p.circle_stroke(c, size * 0.17, s);
            for i in 0..6 {
                let a = i as f32 * std::f32::consts::TAU / 6.0;
                let d = Vec2::new(a.cos(), a.sin());
                p.line_segment([c + d * (size * 0.26), c + d * (size * 0.38)], s);
            }
        }
        #[cfg(windows)]
        IconKind::WhatsApp => {
            p.circle_stroke(pt(0.52, 0.48), size * 0.33, s);
            p.line(vec![pt(0.28, 0.70), pt(0.17, 0.86), pt(0.36, 0.79)], s);
        }
    }
}

fn icon(ui: &mut Ui, kind: IconKind, size: f32, color: Color32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
    draw_icon(ui.painter(), rect, kind, color);
}

fn logo(ui: &mut Ui, size: f32) {
    let (r, _) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
    let at = |x: f32, y: f32| egui::pos2(r.left() + size * x, r.top() + size * y);
    ui.painter().add(egui::Shape::line(
        vec![
            at(0.02, 0.56),
            at(0.26, 0.56),
            at(0.40, 0.18),
            at(0.58, 0.86),
            at(0.72, 0.44),
            at(0.98, 0.44),
        ],
        Stroke::new((size * 0.11).max(1.6), accent()),
    ));
}

// ───────────────────────────── Widgets ─────────────────────────────

#[derive(Clone, Copy, PartialEq)]
enum Btn {
    Primary,
    Secondary,
    Ghost,
    Danger,
}

fn button(ui: &mut Ui, label: &str, kind: Btn) -> Response {
    button_ex(ui, label, kind, true, 0.0)
}

fn button_ex(ui: &mut Ui, label: &str, kind: Btn, enabled: bool, min_w: f32) -> Response {
    if !enabled {
        return ui
            .add_enabled_ui(false, |ui| draw_button(ui, label, kind, min_w))
            .inner;
    }
    draw_button(ui, label, kind, min_w).on_hover_cursor(CursorIcon::PointingHand)
}

fn draw_button(ui: &mut Ui, label: &str, kind: Btn, min_w: f32) -> Response {
    let galley = ui
        .painter()
        .layout_no_wrap(label.to_owned(), f_semi(13.0), Color32::PLACEHOLDER);
    let size = Vec2::new((galley.size().x + 28.0).max(min_w), 32.0);
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    if ui.is_rect_visible(rect) {
        let enabled = ui.is_enabled();
        let h = anim_bool(ui, resp.id.with("hover"), enabled && resp.hovered(), 0.12);
        let (base, hover, stroke, fg) = match kind {
            Btn::Primary => (
                primary_fill(),
                mix(
                    primary_fill(),
                    if is_dark() {
                        Color32::WHITE
                    } else {
                        Color32::from_rgb(90, 86, 78)
                    },
                    0.16,
                ),
                Stroke::NONE,
                on_primary(),
            ),
            Btn::Secondary => (
                raised(),
                mix(raised(), line_strong(), 0.5),
                Stroke::new(1.0_f32, line()),
                text(),
            ),
            Btn::Ghost => (Color32::TRANSPARENT, raised(), Stroke::NONE, text()),
            Btn::Danger => (
                raised(),
                mix(raised(), bad(), 0.12),
                Stroke::new(1.0_f32, line()),
                bad(),
            ),
        };
        let pressed = resp.is_pointer_button_down_on();
        let r = if pressed { rect.shrink(0.7) } else { rect };
        ui.painter().rect(
            r,
            CornerRadius::same(8),
            mix(base, hover, h),
            stroke,
            StrokeKind::Inside,
        );
        let pos = rect.center() - galley.size() / 2.0;
        ui.painter().galley(pos, galley, fg);
    }
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, label));
    resp
}

/// Animated on/off switch.
fn toggle(ui: &mut Ui, on: bool) -> Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(40.0, 22.0), Sense::click());
    if ui.is_rect_visible(rect) {
        let t = ease_out(anim_bool(ui, resp.id, on, 0.2));
        let h = anim_bool(ui, resp.id.with("hover"), resp.hovered(), 0.12);
        let mut track_col = mix(line_strong(), accent(), t);
        track_col = mix(
            track_col,
            if is_dark() {
                Color32::WHITE
            } else {
                Color32::BLACK
            },
            h * 0.07,
        );
        let p = ui.painter();
        p.rect_filled(rect, CornerRadius::same(11), track_col);
        let x = egui::lerp(rect.left() + 11.0..=rect.right() - 11.0, t);
        let knob = if is_dark() {
            mix(
                Color32::from_rgb(214, 214, 220),
                Color32::from_rgb(18, 20, 10),
                t,
            )
        } else {
            Color32::WHITE
        };
        p.circle_filled(
            egui::pos2(x, rect.center().y + 0.8),
            8.4,
            Color32::from_black_alpha(36),
        );
        p.circle_filled(egui::pos2(x, rect.center().y), 8.0, knob);
        if resp.has_focus() {
            p.rect_stroke(
                rect.expand(2.5),
                CornerRadius::same(13),
                Stroke::new(1.5_f32, accent()),
                StrokeKind::Outside,
            );
        }
    }
    resp.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::Checkbox, true, on, ""));
    resp.on_hover_cursor(CursorIcon::PointingHand)
}

fn segmented_width(ui: &Ui, items: &[&str]) -> f32 {
    let widest = items
        .iter()
        .map(|s| text_width(ui, s, f_semi(13.0)))
        .fold(0.0, f32::max);
    (widest + 26.0) * items.len() as f32 + 6.0
}

/// Segmented control with a sliding thumb. Returns the clicked index.
fn segmented(
    ui: &mut Ui,
    id: impl std::hash::Hash,
    items: &[&str],
    selected: Option<usize>,
    enabled: bool,
    width: f32,
) -> Option<usize> {
    let n = items.len().max(1);
    let natural = segmented_width(ui, items);
    let w = if width > 0.0 { width } else { natural }.min(ui.available_width().max(natural));
    let (rect, _) = ui.allocate_exact_size(Vec2::new(w, 34.0), Sense::hover());
    let base = ui.id().with(("seg", id));
    let item_w = (rect.width() - 6.0) / n as f32;
    let p = ui.painter().clone();
    let fade = if enabled { 1.0 } else { 0.5 };
    p.rect_filled(rect, CornerRadius::same(9), track());
    if let Some(sel) = selected {
        let x = ui
            .ctx()
            .animate_value_with_time(base.with("x"), sel as f32, dur(0.22));
        let thumb_rect = Rect::from_min_size(
            egui::pos2(rect.left() + 3.0 + x * item_w, rect.top() + 3.0),
            Vec2::new(item_w, rect.height() - 6.0),
        );
        if !is_dark() {
            p.rect_filled(
                thumb_rect.translate(Vec2::new(0.0, 1.0)),
                CornerRadius::same(7),
                Color32::from_black_alpha(14),
            );
        }
        p.rect(
            thumb_rect,
            CornerRadius::same(7),
            thumb().gamma_multiply(fade),
            Stroke::new(1.0_f32, if is_dark() { thumb() } else { line() }),
            StrokeKind::Inside,
        );
    }
    let mut clicked = None;
    for (i, item) in items.iter().enumerate() {
        let r = Rect::from_min_size(
            egui::pos2(rect.left() + 3.0 + i as f32 * item_w, rect.top() + 3.0),
            Vec2::new(item_w, rect.height() - 6.0),
        );
        let sense = if enabled {
            Sense::click()
        } else {
            Sense::hover()
        };
        let resp = ui.interact(r, base.with(i), sense);
        let is_sel = selected == Some(i);
        let h = anim_bool(ui, base.with(("h", i)), resp.hovered() && enabled, 0.12);
        let col = if is_sel {
            text()
        } else {
            mix(muted(), text(), h)
        };
        p.text(
            r.center(),
            Align2::CENTER_CENTER,
            *item,
            f_semi(13.0),
            col.gamma_multiply(fade),
        );
        if enabled {
            let resp = resp.on_hover_cursor(CursorIcon::PointingHand);
            if resp.clicked() && !is_sel {
                clicked = Some(i);
            }
        }
    }
    clicked
}

/// Thin custom slider. Mutates `value` while dragging.
fn slider(ui: &mut Ui, value: &mut f32, min: f32, max: f32, enabled: bool) -> Response {
    let w = ui.available_width();
    let sense = if enabled {
        Sense::click_and_drag()
    } else {
        Sense::hover()
    };
    let (rect, mut resp) = ui.allocate_exact_size(Vec2::new(w, 26.0), sense);
    let pad = 10.0;
    if enabled {
        if let Some(pos) = resp.interact_pointer_pos() {
            if resp.dragged() || resp.clicked() || resp.is_pointer_button_down_on() {
                let t = ((pos.x - rect.left() - pad) / (rect.width() - pad * 2.0)).clamp(0.0, 1.0);
                let v = (min + t * (max - min)).round();
                if (v - *value).abs() > f32::EPSILON {
                    *value = v;
                    resp.mark_changed();
                }
            }
        }
    }
    let t = ((*value - min) / (max - min)).clamp(0.0, 1.0);
    let shown = ui
        .ctx()
        .animate_value_with_time(resp.id.with("v"), t, dur(0.08));
    let cy = rect.center().y;
    let rail = Rect::from_min_max(
        egui::pos2(rect.left() + pad, cy - 3.0),
        egui::pos2(rect.right() - pad, cy + 3.0),
    );
    let p = ui.painter();
    let fade = if enabled { 1.0 } else { 0.5 };
    p.rect_filled(rail, CornerRadius::same(3), track());
    let kx = rail.left() + rail.width() * shown;
    p.rect_filled(
        Rect::from_min_max(rail.min, egui::pos2(kx, rail.max.y)),
        CornerRadius::same(3),
        accent().gamma_multiply(fade),
    );
    let h = anim_bool(
        ui,
        resp.id.with("h"),
        resp.hovered() || resp.dragged(),
        0.12,
    );
    let rad = 8.0 + 1.5 * h;
    p.circle_filled(
        egui::pos2(kx, cy + 1.0),
        rad + 0.5,
        Color32::from_black_alpha(40),
    );
    p.circle(
        egui::pos2(kx, cy),
        rad,
        if is_dark() {
            Color32::from_rgb(236, 236, 240)
        } else {
            Color32::WHITE
        },
        Stroke::new(1.0_f32, line_strong()),
    );
    if enabled {
        resp.on_hover_cursor(CursorIcon::PointingHand)
    } else {
        resp
    }
}

/// Rounded container that holds rows separated by hairlines.
fn group<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
    let shadow = if is_dark() {
        Shadow::NONE
    } else {
        Shadow {
            offset: [0, 1],
            blur: 4,
            spread: 0,
            color: Color32::from_black_alpha(10),
        }
    };
    Frame::new()
        .fill(surface())
        .stroke(Stroke::new(1.0_f32, line()))
        .corner_radius(CornerRadius::same(12))
        .shadow(shadow)
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 0.0;
            add(ui)
        })
        .inner
}

fn pad<R>(ui: &mut Ui, x: i8, y: i8, add: impl FnOnce(&mut Ui) -> R) -> R {
    Frame::new()
        .inner_margin(Margin::symmetric(x, y))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 6.0;
            add(ui)
        })
        .inner
}

fn divider(ui: &mut Ui) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 1.0), Sense::hover());
    ui.painter().hline(
        (rect.left() + 18.0)..=(rect.right() - 18.0),
        rect.center().y,
        Stroke::new(1.0_f32, line()),
    );
}

/// A settings row: title and description on the left, a control on the right.
fn row(ui: &mut Ui, title: &str, desc: &str, right_w: f32, right: impl FnOnce(&mut Ui)) {
    pad(ui, 18, 14, |ui| {
        let total = ui.available_width();
        let left_w = (total - right_w - 24.0).max(160.0);
        ui.horizontal_top(|ui| {
            let left = ui.allocate_ui_with_layout(
                Vec2::new(left_w, 0.0),
                Layout::top_down(Align::Min),
                |ui| {
                    ui.set_width(left_w);
                    ui.spacing_mut().item_spacing.y = 3.0;
                    strong(ui, title);
                    if !desc.is_empty() {
                        para(ui, desc);
                    }
                },
            );
            let h = left.response.rect.height().max(32.0);
            ui.allocate_ui_with_layout(
                Vec2::new(ui.available_width(), h),
                Layout::right_to_left(Align::Center),
                |ui| {
                    ui.set_min_height(h);
                    right(ui);
                },
            );
        });
    });
}

fn section(ui: &mut Ui, title: &str, sub: &str) {
    ui.add_space(26.0);
    text_label(ui, title, f_semi(15.5), text());
    if !sub.is_empty() {
        ui.add_space(2.0);
        para(ui, sub);
    }
    ui.add_space(10.0);
}

fn page_header(ui: &mut Ui, title: &str, sub: &str, right: impl FnOnce(&mut Ui)) {
    ui.horizontal_top(|ui| {
        let w = (ui.available_width() - 260.0).max(240.0);
        ui.allocate_ui_with_layout(Vec2::new(w, 0.0), Layout::top_down(Align::Min), |ui| {
            ui.set_width(w);
            ui.spacing_mut().item_spacing.y = 4.0;
            text_label(ui, title, f_disp(32.0), text());
            if !sub.is_empty() {
                text_label(ui, sub, f_body(13.5), muted());
            }
        });
        ui.with_layout(Layout::right_to_left(Align::Min), |ui| {
            ui.add_space(0.0);
            right(ui)
        });
    });
}

/// Neutral explanatory callout.
fn note(ui: &mut Ui, s: &str) {
    Frame::new()
        .fill(track())
        .corner_radius(CornerRadius::same(10))
        .inner_margin(Margin::symmetric(14, 11))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            text_label(ui, s, f_body(13.0), muted());
        });
}

fn stat(ui: &mut Ui, label: &str, value: &str) {
    ui.vertical(|ui| {
        ui.spacing_mut().item_spacing.y = 2.0;
        caption(ui, label);
        text_label(ui, value, f_disp(22.0), text());
    });
}

/// Large display numeral with a smaller unit that shares its baseline.
fn big_number(ui: &mut Ui, value: &str, unit: &str, size: f32) {
    let num = ui
        .painter()
        .layout_no_wrap(value.to_owned(), f_disp(size), text());
    let small = ui
        .painter()
        .layout_no_wrap(unit.to_owned(), f_disp(size * 0.4), muted());
    let (rect, _) = ui.allocate_exact_size(
        Vec2::new(num.size().x + 4.0 + small.size().x, num.size().y),
        Sense::hover(),
    );
    // Same family, so the baseline sits at the same fraction of each row height.
    let k = 0.745;
    let unit_top = rect.top() + k * (num.size().y - small.size().y);
    let p = ui.painter();
    p.galley(rect.min, num.clone(), text());
    p.galley(
        egui::pos2(rect.left() + num.size().x + 4.0, unit_top),
        small,
        muted(),
    );
}

/// Status mark used in checklists: filled tick when done, hollow dash when not.
fn mark(ui: &mut Ui, ok: bool) {
    let (r, _) = ui.allocate_exact_size(Vec2::splat(18.0), Sense::hover());
    let p = ui.painter();
    let c = r.center();
    if ok {
        p.rect_filled(r.shrink(1.0), CornerRadius::same(5), accent_soft());
        p.line(
            vec![
                c + Vec2::new(-4.0, 0.2),
                c + Vec2::new(-1.2, 3.0),
                c + Vec2::new(4.2, -3.2),
            ],
            Stroke::new(1.8_f32, accent()),
        );
    } else {
        p.rect_stroke(
            r.shrink(1.5),
            CornerRadius::same(5),
            Stroke::new(1.2_f32, line_strong()),
            StrokeKind::Inside,
        );
        p.line_segment(
            [c + Vec2::new(-3.5, 0.0), c + Vec2::new(3.5, 0.0)],
            Stroke::new(1.6_f32, faint()),
        );
    }
}

/// Animated show/hide section.
fn disclosure(ui: &mut Ui, id: &str, title: &str, add_body: impl FnOnce(&mut Ui)) {
    let id = ui.make_persistent_id(("disclosure", id));
    let mut state =
        egui::collapsing_header::CollapsingState::load_with_default_open(ui.ctx(), id, false);
    let (rect, resp) =
        ui.allocate_exact_size(Vec2::new(ui.available_width(), 30.0), Sense::click());
    let openness = state.openness(ui.ctx());
    let h = anim_bool(ui, id.with("h"), resp.hovered(), 0.12);
    let col = mix(muted(), text(), h);
    let c = egui::pos2(rect.left() + 7.0, rect.center().y);
    let a = openness * std::f32::consts::FRAC_PI_2;
    let rot = |v: Vec2| Vec2::new(v.x * a.cos() - v.y * a.sin(), v.x * a.sin() + v.y * a.cos());
    ui.painter().line(
        vec![
            c + rot(Vec2::new(-2.0, -4.0)),
            c + rot(Vec2::new(2.5, 0.0)),
            c + rot(Vec2::new(-2.0, 4.0)),
        ],
        Stroke::new(1.6_f32, col),
    );
    ui.painter().text(
        egui::pos2(rect.left() + 20.0, rect.center().y),
        Align2::LEFT_CENTER,
        title,
        f_semi(13.5),
        col,
    );
    if resp.on_hover_cursor(CursorIcon::PointingHand).clicked() {
        state.toggle(ui);
    }
    state.show_body_unindented(ui, |ui| {
        ui.add_space(4.0);
        add_body(ui);
        ui.add_space(4.0);
    });
}

fn h_gradient(p: &Painter, rect: Rect, left: Color32, mid: Color32, right: Color32) {
    let mut m = egui::Mesh::default();
    let xm = rect.center().x;
    let cols = [(rect.left(), left), (xm, mid), (rect.right(), right)];
    for (x, c) in cols {
        m.colored_vertex(egui::pos2(x, rect.top()), c);
        m.colored_vertex(egui::pos2(x, rect.bottom()), c);
    }
    for i in 0..2u32 {
        let b = i * 2;
        m.add_triangle(b, b + 1, b + 2);
        m.add_triangle(b + 1, b + 2, b + 3);
    }
    p.add(egui::Shape::mesh(m));
}

fn battery_bar(ui: &mut Ui, frac: f32, color: Color32, charging: bool) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 12.0), Sense::hover());
    let p = ui.painter();
    let cr = CornerRadius::same(6);
    p.rect_filled(rect, cr, track());
    let f = frac.clamp(0.0, 1.0);
    if f > 0.005 {
        let filled = Rect::from_min_size(
            rect.min,
            Vec2::new((rect.width() * f).max(12.0), rect.height()),
        );
        p.rect_filled(filled, cr, color);
        if charging && !reduced() {
            let t = (ui.input(|i| i.time) * 0.45).fract() as f32;
            let band = 90.0;
            let x = filled.left() - band + (filled.width() + band * 2.0) * t;
            let sheen = Rect::from_min_max(
                egui::pos2(x - band / 2.0, filled.top()),
                egui::pos2(x + band / 2.0, filled.bottom()),
            );
            let glow = Color32::from_white_alpha(if is_dark() { 90 } else { 120 });
            h_gradient(
                &p.with_clip_rect(filled),
                sheen,
                Color32::TRANSPARENT,
                glow,
                Color32::TRANSPARENT,
            );
            ui.ctx().request_repaint_after(Duration::from_millis(33));
        }
    }
    // Quarter ticks give the bar an instrument feel without numbers.
    for q in [0.25, 0.5, 0.75] {
        let x = rect.left() + rect.width() * q;
        p.vline(
            x,
            (rect.top() + 3.0)..=(rect.bottom() - 3.0),
            Stroke::new(1.0_f32, alpha(bg(), 140)),
        );
    }
}

fn meter(ui: &mut Ui, frac: f32, color: Color32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 6.0), Sense::hover());
    let shown = ui.ctx().animate_value_with_time(
        ui.id()
            .with(("meter", rect.left() as i32, rect.top() as i32)),
        frac.clamp(0.0, 1.0),
        dur(0.5),
    );
    let p = ui.painter();
    p.rect_filled(rect, CornerRadius::same(3), track());
    if shown > 0.005 {
        p.rect_filled(
            Rect::from_min_size(rect.min, Vec2::new(rect.width() * shown, rect.height())),
            CornerRadius::same(3),
            color,
        );
    }
}

fn sparkline(ui: &mut Ui, history: &[u8], color: Color32, height: f32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), height), Sense::hover());
    let p = ui.painter();
    p.hline(
        rect.x_range(),
        rect.bottom() - 0.5,
        Stroke::new(1.0_f32, line()),
    );
    if history.len() < 2 {
        p.text(
            rect.center(),
            Align2::CENTER_CENTER,
            "Collecting samples…",
            f_body(12.0),
            faint(),
        );
        return;
    }
    let n = (history.len() - 1) as f32;
    let pts: Vec<egui::Pos2> = history
        .iter()
        .enumerate()
        .map(|(i, &v)| {
            egui::pos2(
                rect.left() + rect.width() * (i as f32 / n),
                rect.bottom() - 2.0 - (v.min(100) as f32 / 100.0) * (rect.height() - 6.0),
            )
        })
        .collect();
    let mut mesh = egui::Mesh::default();
    let top = alpha(color, if is_dark() { 70 } else { 55 });
    let bottom = alpha(color, 0);
    for (i, pt) in pts.iter().enumerate() {
        mesh.colored_vertex(*pt, top);
        mesh.colored_vertex(egui::pos2(pt.x, rect.bottom()), bottom);
        if i > 0 {
            let b = (i as u32 - 1) * 2;
            mesh.add_triangle(b, b + 1, b + 2);
            mesh.add_triangle(b + 1, b + 2, b + 3);
        }
    }
    p.add(egui::Shape::mesh(mesh));
    p.add(egui::Shape::line(pts, Stroke::new(1.8_f32, color)));
}

/// Lay out `n` equal-width tiles whose heights match the tallest one.
fn tiles(ui: &mut Ui, id: &str, n: usize, mut add: impl FnMut(usize, &mut Ui)) {
    let gap = 12.0;
    let total = ui.available_width();
    let w = ((total - gap * (n as f32 - 1.0)) / n as f32).floor();
    let key = ui.id().with(("tiles", id));
    let prev: f32 = ui.ctx().data(|d| d.get_temp(key)).unwrap_or(0.0);
    let mut tallest = 0.0f32;
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = gap;
        for i in 0..n {
            ui.allocate_ui_with_layout(Vec2::new(w, 0.0), Layout::top_down(Align::Min), |ui| {
                ui.set_width(w);
                group(ui, |ui| {
                    pad(ui, 18, 16, |ui| {
                        let h = ui.scope(|ui| add(i, ui)).response.rect.height();
                        tallest = tallest.max(h);
                        ui.set_min_height(prev);
                    });
                });
            });
        }
    });
    if (tallest - prev).abs() > 0.5 {
        ui.ctx().data_mut(|d| d.insert_temp(key, tallest));
        ui.ctx().request_repaint();
    }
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
        let prefix: String = s.chars().take(max_chars.saturating_sub(1)).collect();
        format!("{prefix}…")
    }
}

fn duration_str(m: u64) -> String {
    if m >= 60 {
        format!("{} h {:02} min", m / 60, m % 60)
    } else {
        format!("{m} min")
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

/// Friendly label for a control option.
fn option_label(control: &str, v: &str) -> String {
    match (control, v) {
        ("refresh_rate", _) => format!("{v} Hz"),
        ("limit", _) | ("brightness", _) | ("keyboard", _) => format!("{v}%"),
        ("usb", "off") => "Off".into(),
        ("usb", "sleep") => "When asleep".into(),
        ("usb", "always") => "Always".into(),
        ("charge", "normal") => "Standard".into(),
        ("charge", "conservation") => "Conservation".into(),
        ("charge", "rapid") => "Rapid charge".into(),
        (_, "low-power") => "Low power".into(),
        (_, "balanced-performance") => "Balanced+".into(),
        _ => pretty(v),
    }
}

/// Plain-language explanation for each charging option.
fn charge_explainer(control: &str, v: &str) -> (String, &'static str) {
    let title = option_label(control, v);
    let desc = match (control, v) {
        ("charge", "normal") => {
            "Charges all the way to 100%. Pick this when you need maximum runtime every day."
        }
        ("charge", "conservation") => {
            "Stops charging at a firmware-set level (usually 55–80% on Lenovo laptops) and runs from the charger instead. The best choice if you're plugged in most of the day — it greatly slows battery wear."
        }
        ("charge", "rapid") => {
            "Charges faster at a higher current. It produces more heat and a little more wear, so use it when you need to leave soon. Can't be combined with Conservation."
        }
        ("charge_type", "Standard") => "Normal charging speed up to the full capacity.",
        ("charge_type", "Fast") => "Higher charging current. Faster, but warmer.",
        ("charge_type", "Trickle") => "Very slow charging, gentlest on the battery.",
        ("charge_type", "Adaptive") => "Firmware adjusts the charge level to how you use the laptop.",
        ("charge_type", "Long_Life") | ("charge_type", "Long Life") => {
            "Keeps the battery below full to maximise its lifespan."
        }
        ("charge_type", "Custom") => "Uses the start/stop thresholds set in firmware.",
        _ => "Firmware-provided charging mode.",
    };
    (title, desc)
}

/// Which power-profile index (Quiet/Balanced/Performance) a control value maps to.
fn profile_index(value: &str) -> Option<usize> {
    match value {
        "quiet" | "low-power" | "cool" => Some(0),
        "balanced" | "balance" => Some(1),
        "performance" | "high-performance" | "balanced-performance" => Some(2),
        _ => None,
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Page {
    Overview,
    Battery,
    Device,
    Automation,
    #[cfg(windows)]
    EfficiencyMode,
    Tools,
    Settings,
}

impl Page {
    fn key(self) -> &'static str {
        match self {
            Page::Overview => "overview",
            Page::Battery => "battery",
            Page::Device => "device",
            Page::Automation => "automation",
            #[cfg(windows)]
            Page::EfficiencyMode => "efficiency",
            Page::Tools => "tools",
            Page::Settings => "settings",
        }
    }
}

struct Toast {
    msg: String,
    err: bool,
    born: Instant,
    from_engine: bool,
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
    page_started: Instant,
    resolved_dark: bool,
    trigger: usize,
    argument: String,
    control: usize,
    value: usize,
    exiting: bool,
    background: bool,
    prefs: Preferences,
    onboarding: Option<usize>,
    last_step: usize,
    setup: Features,
    setup_startup: bool,
    setup_hotkeys: bool,
    #[cfg(windows)]
    setup_whatsapp: bool,
    brightness_draft: Option<f32>,
    keyboard_draft: Option<f32>,
    boost_hours: usize,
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
    toast: Option<Toast>,
    seen_notice: Option<(bool, String)>,
    #[cfg(feature = "preview-capture")]
    preview_requested: bool,
    #[cfg(feature = "preview-capture")]
    preview_started: Instant,
    #[cfg(windows)]
    win: win::Integration,
}

impl App {
    fn new(cc: &eframe::CreationContext<'_>, background: bool) -> Self {
        let ctx = &cc.egui_ctx;
        install_fonts(ctx);
        let loaded_prefs = Preferences::load();
        REDUCE.with(|v| v.set(loaded_prefs.reduce_motion));
        let dark = resolve_dark(ctx, loaded_prefs.theme);
        apply_theme(ctx, dark);
        ctx.all_styles_mut(|style| {
            style.spacing.item_spacing = Vec2::new(10.0, 8.0);
            style.spacing.interact_size.y = 30.0;
            style.spacing.button_padding = Vec2::new(12.0, 6.0);
            style.spacing.scroll = egui::style::ScrollStyle::floating();
            style
                .text_styles
                .insert(egui::TextStyle::Body, f_body(14.0));
            style
                .text_styles
                .insert(egui::TextStyle::Button, f_semi(13.0));
            style.animation_time = 0.18;
            // No text selection anywhere: clicks on labels should never highlight text.
            style.interaction.selectable_labels = false;
            style.interaction.multi_widget_text_select = false;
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

        let smart_path = prefs::directory().join("smart.tsv");
        let mut setup = crate::smart::Settings::load(&smart_path).features();
        if !smart_path.exists() {
            setup.enabled = true;
        }
        let onboarding = if prefs.onboarded { None } else { Some(0) };
        #[cfg(feature = "preview-capture")]
        let onboarding = match std::env::var("PULSE_PREVIEW_PAGE").as_deref() {
            Ok("welcome") => Some(0),
            Ok("detect") => Some(1),
            Ok("setup") => Some(2),
            Ok(_) => None,
            _ => onboarding,
        };
        #[cfg(feature = "preview-capture")]
        let page = match std::env::var("PULSE_PREVIEW_PAGE").as_deref() {
            Ok("battery") => Page::Battery,
            Ok("hardware" | "device") => Page::Device,
            #[cfg(windows)]
            Ok("efficiency" | "appguard") => Page::EfficiencyMode,
            Ok("tools") => Page::Tools,
            Ok("automation") => Page::Automation,
            Ok("settings") => Page::Settings,
            _ => Page::Overview,
        };
        #[cfg(not(feature = "preview-capture"))]
        let page = Page::Overview;

        Self {
            tx,
            rx,
            snap: Snapshot::initial(),
            page,
            last_page: page,
            page_started: Instant::now(),
            resolved_dark: dark,
            trigger: 0,
            argument: String::new(),
            control: 0,
            value: 0,
            exiting: false,
            background,
            onboarding,
            last_step: onboarding.unwrap_or(0),
            setup,
            setup_startup,
            setup_hotkeys: prefs.hotkeys,
            #[cfg(windows)]
            setup_whatsapp: false,
            brightness_draft: None,
            keyboard_draft: None,
            boost_hours: 1,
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
            toast: None,
            seen_notice: None,
            #[cfg(feature = "preview-capture")]
            preview_requested: false,
            #[cfg(feature = "preview-capture")]
            preview_started: Instant::now(),
            prefs,
            #[cfg(windows)]
            win,
        }
    }

    fn send(&mut self, cmd: Command) {
        if let Err(e) = self.tx.send(cmd) {
            self.flash(true, e.to_string());
        }
    }

    fn flash(&mut self, err: bool, msg: impl Into<String>) {
        self.toast = Some(Toast {
            msg: msg.into(),
            err,
            born: Instant::now(),
            from_engine: false,
        });
    }

    fn set_features(&mut self, f: Features) {
        self.snap.smart.set_features(f);
        self.send(Command::Smart(f));
    }

    fn set_theme_mode(&mut self, ctx: &egui::Context, mode: ThemeMode) {
        self.prefs.theme = mode;
        self.resolved_dark = resolve_dark(ctx, mode);
        apply_theme(ctx, self.resolved_dark);
        if let Err(e) = self.prefs.save() {
            self.flash(true, e);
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
            self.flash(true, format!("Could not save the sign-in preference: {e}"));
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
        let f = self.setup;
        self.set_features(f);
        #[cfg(windows)]
        if self.setup_whatsapp {
            self.send(Command::FixWhatsApp { restart: true });
        }
        self.prefs.onboarded = true;
        self.prefs.start_hidden = true;
        if let Err(e) = self.prefs.save() {
            self.flash(true, e);
            return;
        }
        self.onboarding = None;
        self.page = Page::Overview;
        if background {
            self.hide(ctx);
        }
    }

    fn restart_admin(&mut self, ui: &Ui) {
        #[cfg(windows)]
        match win::restart_elevated() {
            Ok(()) => {
                self.exiting = true;
                ui.ctx().send_viewport_cmd(ViewportCommand::Close);
            }
            Err(e) => self.flash(true, e),
        }
        #[cfg(not(windows))]
        let _ = ui;
    }

    // ───────────────────────── Shell ─────────────────────────

    fn nav_items() -> Vec<(Page, &'static str, IconKind)> {
        vec![
            (Page::Overview, "Overview", IconKind::Home),
            (Page::Battery, "Battery", IconKind::Battery),
            (Page::Device, "Device", IconKind::Chip),
            (Page::Automation, "Automation", IconKind::Bolt),
            #[cfg(windows)]
            (Page::EfficiencyMode, "Efficiency Mode", IconKind::Shield),
            (Page::Tools, "Tools", IconKind::Sliders),
            (Page::Settings, "Settings", IconKind::Gear),
        ]
    }

    fn sidebar(&mut self, ctx: &egui::Context) {
        egui::SidePanel::left("nav")
            .resizable(false)
            .exact_width(214.0)
            .show_separator_line(false)
            .frame(Frame::new().fill(sidebar_bg()).inner_margin(Margin {
                left: 12,
                right: 12,
                top: 22,
                bottom: 18,
            }))
            .show(ctx, |ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                ui.horizontal(|ui| {
                    ui.add_space(8.0);
                    logo(ui, 20.0);
                    ui.add_space(2.0);
                    text_label(ui, "PulseControl", f_disp(19.0), text());
                });
                ui.add_space(26.0);

                let items = Self::nav_items();
                let item_h = 36.0;
                let gap = 2.0;
                let top = ui.cursor().top();
                let left = ui.max_rect().left();
                let width = ui.available_width();
                let sel = items
                    .iter()
                    .position(|(p, _, _)| *p == self.page)
                    .unwrap_or(0);
                let y = ctx.animate_value_with_time(egui::Id::new("nav_y"), sel as f32, dur(0.24));
                let hl = Rect::from_min_size(
                    egui::pos2(left, top + y * (item_h + gap)),
                    Vec2::new(width, item_h),
                );
                ui.painter()
                    .rect_filled(hl, CornerRadius::same(8), nav_highlight());
                ui.painter().rect_filled(
                    Rect::from_min_size(
                        egui::pos2(hl.left(), hl.top() + 10.0),
                        Vec2::new(3.0, item_h - 20.0),
                    ),
                    CornerRadius::same(2),
                    accent(),
                );

                for (i, (page, label, kind)) in items.iter().enumerate() {
                    let (rect, resp) =
                        ui.allocate_exact_size(Vec2::new(width, item_h), Sense::click());
                    let selected = i == sel;
                    let h = anim_bool(ui, resp.id, resp.hovered(), 0.12);
                    let s = anim_bool(ui, resp.id.with("sel"), selected, 0.2);
                    let col = mix(muted(), text(), s.max(h * 0.75));
                    draw_icon(
                        ui.painter(),
                        Rect::from_center_size(
                            egui::pos2(rect.left() + 22.0, rect.center().y),
                            Vec2::splat(16.0),
                        ),
                        *kind,
                        col,
                    );
                    ui.painter().text(
                        egui::pos2(rect.left() + 42.0 + 2.0 * h * (1.0 - s), rect.center().y),
                        Align2::LEFT_CENTER,
                        *label,
                        f_semi(13.5),
                        col,
                    );
                    if resp.on_hover_cursor(CursorIcon::PointingHand).clicked() {
                        self.page = *page;
                    }
                    ui.add_space(gap);
                }

                ui.with_layout(Layout::bottom_up(Align::Min), |ui| {
                    ui.spacing_mut().item_spacing.y = 3.0;
                    let st = &self.snap.status;
                    let power = match st.ac {
                        Some(true) => "Plugged in",
                        Some(false) => "On battery",
                        None => "Power unknown",
                    };
                    let line_s = match st.battery {
                        Some(b) => format!("{b}% · {power}"),
                        None => power.to_string(),
                    };
                    ui.horizontal(|ui| {
                        ui.add_space(8.0);
                        caption(ui, truncate_str(&st.model, 28));
                    });
                    ui.horizontal(|ui| {
                        ui.add_space(8.0);
                        text_label(ui, line_s, f_semi(12.5), muted());
                    });
                });
            });
    }

    fn toasts(&mut self, ctx: &egui::Context) {
        let Some(t) = &self.toast else { return };
        let life = if t.err { 8.0 } else { 4.5 };
        let age = t.born.elapsed().as_secs_f32();
        if age > life {
            let from_engine = t.from_engine;
            self.toast = None;
            if from_engine {
                self.send(Command::ClearNotice);
            }
            return;
        }
        let appear = if reduced() { 1.0 } else { ease_out(age / 0.28) };
        let leave = if reduced() {
            1.0
        } else {
            ((life - age) / 0.3).clamp(0.0, 1.0)
        };
        let vis = appear.min(leave);
        if vis < 1.0 {
            ctx.request_repaint();
        } else {
            ctx.request_repaint_after(Duration::from_secs_f32((life - age - 0.3).max(0.05)));
        }
        let msg = t.msg.clone();
        let err = t.err;
        let mut dismiss = false;
        egui::Area::new(egui::Id::new("toast"))
            .anchor(
                Align2::RIGHT_BOTTOM,
                Vec2::new(-22.0, -22.0 + (1.0 - vis) * 18.0),
            )
            .order(egui::Order::Foreground)
            .interactable(true)
            .show(ctx, |ui| {
                ui.multiply_opacity(vis);
                let resp = Frame::new()
                    .fill(surface())
                    .stroke(Stroke::new(1.0_f32, line_strong()))
                    .corner_radius(CornerRadius::same(10))
                    .shadow(Shadow {
                        offset: [0, 8],
                        blur: 24,
                        spread: 0,
                        color: Color32::from_black_alpha(if is_dark() { 110 } else { 30 }),
                    })
                    .inner_margin(Margin {
                        left: 18,
                        right: 16,
                        top: 12,
                        bottom: 12,
                    })
                    .show(ui, |ui| {
                        ui.set_max_width(360.0);
                        ui.spacing_mut().item_spacing.y = 2.0;
                        text_label(
                            ui,
                            if err { "Something went wrong" } else { "Done" },
                            f_semi(13.0),
                            if err { bad() } else { accent() },
                        );
                        text_label(ui, msg, f_body(13.0), text());
                    })
                    .response;
                let bar = Rect::from_min_size(
                    resp.rect.min + Vec2::new(7.0, 12.0),
                    Vec2::new(3.0, resp.rect.height() - 24.0),
                );
                ui.painter().rect_filled(
                    bar,
                    CornerRadius::same(2),
                    if err { bad() } else { accent() },
                );
                if ui
                    .interact(resp.rect, egui::Id::new("toast_click"), Sense::click())
                    .on_hover_text("Dismiss")
                    .clicked()
                {
                    dismiss = true;
                }
            });
        if dismiss {
            if let Some(t) = self.toast.take() {
                if t.from_engine {
                    self.send(Command::ClearNotice);
                }
            }
        }
    }

    /// Thin indeterminate progress line across the top of the content area.
    fn busy_line(&self, ui: &Ui, rect: Rect) {
        if !self.snap.busy {
            return;
        }
        let p = ui.painter();
        let line_rect = Rect::from_min_size(rect.min, Vec2::new(rect.width(), 2.0));
        if reduced() {
            p.rect_filled(line_rect, CornerRadius::ZERO, alpha(accent(), 120));
            return;
        }
        let t = (ui.input(|i| i.time) * 0.8).fract() as f32;
        let seg = rect.width() * 0.3;
        let x = rect.left() - seg + (rect.width() + seg) * ease_out(t);
        let r = Rect::from_min_max(
            egui::pos2(x.max(rect.left()), rect.top()),
            egui::pos2((x + seg).min(rect.right()), rect.top() + 2.0),
        );
        h_gradient(p, r, alpha(accent(), 0), accent(), alpha(accent(), 0));
        ui.ctx().request_repaint();
    }

    fn onboarding_ui(&mut self, ctx: &egui::Context) {
        let step = self.onboarding.unwrap_or(0);
        if step != self.last_step {
            self.last_step = step;
            self.page_started = Instant::now();
        }
        let t = if reduced() {
            1.0
        } else {
            ease_out(self.page_started.elapsed().as_secs_f32() / 0.35)
        };
        if t < 1.0 {
            ctx.request_repaint();
        }
        egui::CentralPanel::default()
            .frame(Frame::new().fill(bg()).inner_margin(Margin::symmetric(32, 22)))
            .show(ctx, |ui| {
                egui::ScrollArea::vertical().show(ui, |ui| {
                    let width = ui.available_width().min(620.0);
                    let side = ((ui.available_width() - width) / 2.0).max(0.0);
                    ui.horizontal_top(|ui| {
                        ui.add_space(side);
                        ui.allocate_ui_with_layout(
                            Vec2::new(width, 0.0),
                            Layout::top_down(Align::Min),
                            |ui| {
                                ui.set_width(width);
                                ui.horizontal(|ui| {
                                    logo(ui, 22.0);
                                    text_label(ui, "PulseControl", f_disp(20.0), text());
                                });
                                ui.add_space(20.0);
                                // Progress: three bars that fill as you go.
                                let (r, _) = ui.allocate_exact_size(
                                    Vec2::new(width, 4.0),
                                    Sense::hover(),
                                );
                                let seg_w = (width - 16.0) / 3.0;
                                let fill = ui.ctx().animate_value_with_time(
                                    egui::Id::new("setup_progress"),
                                    step as f32 + 1.0,
                                    dur(0.35),
                                );
                                for i in 0..3 {
                                    let sr = Rect::from_min_size(
                                        egui::pos2(r.left() + i as f32 * (seg_w + 8.0), r.top()),
                                        Vec2::new(seg_w, 4.0),
                                    );
                                    ui.painter().rect_filled(sr, CornerRadius::same(2), line());
                                    let f = (fill - i as f32).clamp(0.0, 1.0);
                                    if f > 0.0 {
                                        let mut fr = sr;
                                        fr.set_width(seg_w * f);
                                        ui.painter().rect_filled(
                                            fr,
                                            CornerRadius::same(2),
                                            accent(),
                                        );
                                    }
                                }
                                ui.add_space(8.0);
                                caption(ui, format!("Step {} of 3", step + 1));
                                ui.add_space(16.0 + (1.0 - t) * 14.0);
                                ui.multiply_opacity(t);
                                match step {
                                    0 => self.setup_welcome(ui),
                                    1 => self.setup_detect(ui),
                                    _ => self.setup_choices(ui),
                                }
                                ui.add_space(18.0);
                                ui.horizontal(|ui| {
                                    if step > 0 && button(ui, "Back", Btn::Ghost).clicked() {
                                        self.onboarding = Some(step - 1);
                                    }
                                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                        if step < 2 {
                                            if button_ex(ui, "Continue", Btn::Primary, true, 120.0)
                                                .clicked()
                                            {
                                                self.onboarding = Some(step + 1);
                                            }
                                        } else {
                                            if button(ui, "Finish and run in background", Btn::Primary)
                                                .clicked()
                                            {
                                                self.finish_setup(ctx, true);
                                            }
                                            if button(ui, "Finish and open", Btn::Secondary)
                                                .clicked()
                                            {
                                                self.finish_setup(ctx, false);
                                            }
                                        }
                                    });
                                });
                                ui.add_space(30.0);
                                caption(
                                    ui,
                                    "Runs entirely on this computer. No account, no cloud, no telemetry.",
                                );
                            },
                        );
                    });
                });
            });
    }

    fn setup_welcome(&mut self, ui: &mut Ui) {
        ui.spacing_mut().item_spacing.y = 10.0;
        text_label(
            ui,
            "Your laptop, tuned to how you actually use it.",
            f_disp(30.0),
            text(),
        );
        text_label(
            ui,
            "PulseControl looks after battery health, switches power modes for you and keeps the apps you rely on responsive. Everything is optional and you can change it later.",
            f_body(14.5),
            muted(),
        );
        ui.add_space(10.0);
        let mut points: Vec<(&str, &str)> = vec![
            (
                "Battery that lasts for years",
                "Holds the charge lower while you're plugged in, and tops up to 100% when you need it.",
            ),
            (
                "Power modes that follow you",
                "Quiet on battery, Balanced at the desk, Performance when the work gets heavy.",
            ),
        ];
        #[cfg(windows)]
        points.push((
            "Apps that stay awake",
            "Stops Windows Efficiency Mode from delaying WhatsApp messages and calls.",
        ));
        #[cfg(not(windows))]
        points.push((
            "Handy everyday tools",
            "Keep awake, quick scenes and simple automation rules.",
        ));
        group(ui, |ui| {
            for (i, (title, desc)) in points.iter().enumerate() {
                if i > 0 {
                    divider(ui);
                }
                pad(ui, 18, 14, |ui| {
                    ui.spacing_mut().item_spacing.y = 3.0;
                    strong(ui, *title);
                    para(ui, *desc);
                });
            }
        });
    }

    fn setup_detect(&mut self, ui: &mut Ui) {
        ui.spacing_mut().item_spacing.y = 10.0;
        text_label(ui, "Here's what we found", f_disp(30.0), text());
        text_label(ui, &self.snap.status.model, f_body(14.5), muted());
        ui.add_space(6.0);
        if self.snap.busy {
            group(ui, |ui| {
                pad(ui, 18, 18, |ui| {
                    ui.horizontal(|ui| {
                        ui.spinner();
                        para(ui, "Checking what your hardware supports…");
                    });
                });
            });
            return;
        }
        let controls = self.snap.controls.clone();
        group(ui, |ui| {
            if controls.is_empty() {
                pad(ui, 18, 16, |ui| {
                    strong(ui, "No adjustable controls detected");
                    para(
                        ui,
                        "PulseControl can still show battery information and run its tools. Running as administrator may unlock more.",
                    );
                });
            }
            for (i, c) in controls.iter().enumerate() {
                if i > 0 {
                    divider(ui);
                }
                let v = option_label(c.id, &c.value);
                row(ui, c.label, "", 160.0, |ui| {
                    text_label(ui, v, f_semi(13.0), muted());
                });
            }
        });
        ui.add_space(6.0);
        if button(ui, "Scan again", Btn::Secondary).clicked() {
            self.send(Command::Scan);
        }
    }

    fn setup_choices(&mut self, ui: &mut Ui) {
        ui.spacing_mut().item_spacing.y = 10.0;
        text_label(ui, "Choose what PulseControl handles", f_disp(30.0), text());
        text_label(
            ui,
            "Smart Mode only changes the things you switch on here.",
            f_body(14.5),
            muted(),
        );
        ui.add_space(6.0);
        let mut f = self.setup;
        group(ui, |ui| {
            row(
                ui,
                "Smart power modes",
                "Quiet on battery, Balanced when plugged in, Performance under sustained load.",
                50.0,
                |ui| {
                    if toggle(ui, f.power).clicked() {
                        f.power = !f.power;
                    }
                },
            );
            divider(ui);
            row(
                ui,
                "Battery care",
                "Switches to Conservation charging after 15 minutes on the charger.",
                50.0,
                |ui| {
                    if toggle(ui, f.battery).clicked() {
                        f.battery = !f.battery;
                    }
                },
            );
            divider(ui);
            row(
                ui,
                "Predictive full charge",
                "Learns when you usually unplug and charges to 100% just before.",
                50.0,
                |ui| {
                    if toggle(ui, f.prepare).clicked() {
                        f.prepare = !f.prepare;
                    }
                },
            );
        });
        f.enabled = f.power || f.battery || f.display;
        self.setup = f;
        ui.add_space(4.0);
        group(ui, |ui| {
            let mut startup = self.setup_startup;
            row(
                ui,
                "Start when I sign in",
                "Runs quietly in the background after you sign in.",
                50.0,
                |ui| {
                    if toggle(ui, startup).clicked() {
                        startup = !startup;
                    }
                },
            );
            self.setup_startup = startup;
            #[cfg(windows)]
            {
                divider(ui);
                let mut hk = self.setup_hotkeys;
                row(
                    ui,
                    "Keyboard shortcuts",
                    "Ctrl + Alt + 1, 2 or 3 switches between Quiet, Balanced and Performance.",
                    50.0,
                    |ui| {
                        if toggle(ui, hk).clicked() {
                            hk = !hk;
                        }
                    },
                );
                self.setup_hotkeys = hk;
                divider(ui);
                let mut wa = self.setup_whatsapp;
                row(
                    ui,
                    "Fix WhatsApp delays",
                    "Stops Windows from throttling WhatsApp in the background. Asks for administrator permission once.",
                    50.0,
                    |ui| {
                        if toggle(ui, wa).clicked() {
                            wa = !wa;
                        }
                    },
                );
                self.setup_whatsapp = wa;
            }
        });
    }
}

// ───────────────────────── Pages ─────────────────────────

impl App {
    fn profile_control(&self) -> Option<crate::hardware::Control> {
        self.snap
            .controls
            .iter()
            .find(|c| c.id == "power")
            .or_else(|| self.snap.controls.iter().find(|c| c.id == "thermal"))
            .cloned()
    }

    fn smart_summary(&self) -> String {
        let s = &self.snap.smart;
        if !s.enabled {
            return "Off. PulseControl won't change settings on its own.".into();
        }
        let mut parts = vec![];
        if s.power {
            parts.push("power mode");
        }
        if s.battery {
            parts.push(if s.prepare {
                "battery care with predictive charging"
            } else {
                "battery care"
            });
        }
        if s.display {
            parts.push("refresh rate");
        }
        if parts.is_empty() {
            "On, but every feature is switched off.".into()
        } else {
            format!("Managing {}.", parts.join(", "))
        }
    }

    fn hold_note(&mut self, ui: &mut Ui) {
        if self.snap.hold.is_empty() || !self.snap.smart.enabled {
            return;
        }
        ui.add_space(10.0);
        let hold = self.snap.hold.clone();
        Frame::new()
            .fill(track())
            .corner_radius(CornerRadius::same(10))
            .inner_margin(Margin::symmetric(14, 8))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    para(
                        ui,
                        format!(
                            "Smart Mode is paused because you changed a setting yourself ({}).",
                            hold.trim_start_matches("Manual override · ")
                        ),
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if button(ui, "Resume now", Btn::Secondary).clicked() {
                            self.send(Command::ResumeSmart);
                        }
                    });
                });
            });
    }

    fn overview(&mut self, ui: &mut Ui) {
        let st = self.snap.status.clone();
        let tel = self.snap.battery_health.clone();
        page_header(ui, "Overview", &st.model, |ui| {
            if button(ui, "Rescan", Btn::Ghost).clicked() {
                self.send(Command::Scan);
            }
        });
        ui.add_space(18.0);

        // ── Battery hero ──
        let pct = st.battery.unwrap_or(0) as f32;
        let shown = ui
            .ctx()
            .animate_value_with_time(egui::Id::new("hero_pct"), pct, dur(0.9));
        let rate_w = tel.rate_mw.map(|mw| mw as f32 / 1000.0);
        let charging = st.ac == Some(true) && rate_w.is_some_and(|w| w > 0.3);
        let charge_ctl = self
            .snap
            .controls
            .iter()
            .find(|c| c.id == "charge" || c.id == "limit" || c.id == "charge_type")
            .cloned();
        let status_line = match st.ac {
            Some(true) => {
                if charging {
                    let w = rate_w.unwrap_or(0.0);
                    let to_full = match (tel.full_mwh, tel.remaining_mwh, tel.rate_mw) {
                        (Some(f), Some(r), Some(rate)) if rate > 300 && f > r => {
                            Some(((f - r) as f32 / rate as f32 * 60.0) as u64)
                        }
                        _ => None,
                    };
                    match to_full {
                        Some(m) if m > 0 => {
                            format!("Charging at {w:.1} W · full in about {}", duration_str(m))
                        }
                        _ => format!("Charging at {w:.1} W"),
                    }
                } else if charge_ctl
                    .as_ref()
                    .is_some_and(|c| c.value == "conservation")
                {
                    "Plugged in · holding the charge to protect the battery".into()
                } else if st.battery.is_some_and(|b| b >= 99) {
                    "Plugged in · fully charged".into()
                } else {
                    "Plugged in · not charging right now".into()
                }
            }
            Some(false) => {
                let mut s = "On battery".to_string();
                if let Some(w) = rate_w {
                    s.push_str(&format!(" · using {:.1} W", w.abs()));
                }
                if let Some(m) = tel.time_remaining_min {
                    s.push_str(&format!(" · about {} left", duration_str(m as u64)));
                }
                s
            }
            None => "Waiting for battery information…".into(),
        };
        let bar_col = match st.battery {
            Some(b) if b <= 10 && st.ac != Some(true) => bad(),
            Some(b) if b <= 20 && st.ac != Some(true) => warn(),
            _ => accent(),
        };

        group(ui, |ui| {
            pad(ui, 24, 22, |ui| {
                ui.horizontal_top(|ui| {
                    let stats_w = 330.0;
                    let left_w = (ui.available_width() - stats_w).max(260.0);
                    ui.allocate_ui_with_layout(
                        Vec2::new(left_w, 0.0),
                        Layout::top_down(Align::Min),
                        |ui| {
                            ui.set_width(left_w);
                            ui.spacing_mut().item_spacing.y = 0.0;
                            caption(ui, "Battery");
                            big_number(
                                ui,
                                &if st.battery.is_some() {
                                    format!("{:.0}", shown)
                                } else {
                                    "—".into()
                                },
                                "%",
                                78.0,
                            );
                            text_label(ui, &status_line, f_body(14.0), text());
                        },
                    );
                    let stats = [
                        (
                            "Health",
                            tel.health_pct
                                .map(|h| format!("{h}%"))
                                .unwrap_or("—".into()),
                        ),
                        (
                            "Cycles",
                            tel.cycle_count.map(|c| c.to_string()).unwrap_or("—".into()),
                        ),
                        (
                            "Stored",
                            tel.remaining_mwh
                                .map(|v| format!("{:.1} Wh", v as f32 / 1000.0))
                                .unwrap_or("—".into()),
                        ),
                    ];
                    ui.add_space(ui.available_width() - stats_w);
                    ui.spacing_mut().item_spacing.x = 0.0;
                    for (l, v) in stats {
                        ui.allocate_ui_with_layout(
                            Vec2::new(stats_w / 3.0, 0.0),
                            Layout::top_down(Align::Min),
                            |ui| {
                                ui.set_width(stats_w / 3.0);
                                stat(ui, l, &v);
                            },
                        );
                    }
                });
                ui.add_space(18.0);
                battery_bar(ui, shown / 100.0, bar_col, charging);
                ui.add_space(14.0);
                ui.horizontal(|ui| {
                    let mode = match &charge_ctl {
                        Some(c) if c.id == "limit" => format!("Charge limit {}%", c.value),
                        Some(c) => format!("{} charging", option_label(c.id, &c.value)),
                        None => "Charging controls not available".into(),
                    };
                    let care = if self.snap.smart.enabled && self.snap.smart.battery {
                        " · Smart battery care on"
                    } else {
                        ""
                    };
                    para(ui, format!("{mode}{care}"));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if button(ui, "Battery settings", Btn::Ghost).clicked() {
                            self.page = Page::Battery;
                        }
                    });
                });
            });
        });

        // ── Power mode ──
        section(
            ui,
            "Power mode",
            "How hard the processor and fans are allowed to work.",
        );
        let profile = self.profile_control();
        let busy = self.snap.busy;
        group(ui, |ui| {
            pad(ui, 18, 16, |ui| match &profile {
                Some(c) => {
                    let idx = profile_index(&c.value);
                    let w = ui.available_width();
                    if let Some(i) = segmented(
                        ui,
                        "power_mode",
                        &["Quiet", "Balanced", "Performance"],
                        idx,
                        !busy,
                        w,
                    ) {
                        self.send(Command::Profile(
                            ["quiet", "balanced", "performance"][i].into(),
                        ));
                    }
                    ui.add_space(4.0);
                    para(
                        ui,
                        match idx {
                            Some(0) => "Lower clock speeds and quieter fans. Longest battery life, ideal for reading, writing and calls.",
                            Some(2) => "Maximum sustained speed with fans allowed to spin up. Best for compiling, gaming and exports on the charger.",
                            _ => "Full speed when you need it, efficient when you don't. The right choice most of the time.",
                        },
                    );
                    if self.snap.smart.enabled && self.snap.smart.power {
                        caption(
                            ui,
                            "Smart Mode picks this for you. Choosing a mode yourself pauses Smart Mode for one hour.",
                        );
                    }
                    #[cfg(windows)]
                    if self.win.enabled {
                        caption(ui, "Shortcut: Ctrl + Alt + 1, 2 or 3.");
                    }
                }
                None => {
                    strong(ui, "Power modes aren't available on this device");
                    para(
                        ui,
                        "No compatible Windows power overlay or firmware thermal profile was found.",
                    );
                }
            });
        });
        self.hold_note(ui);

        // ── Quick controls ──
        section(ui, "Quick controls", "");
        let smart_on = self.snap.smart.enabled;
        let summary = self.smart_summary();
        let awake = self.snap.awake.clone();
        group(ui, |ui| {
            row(ui, "Smart Mode", &summary, 150.0, |ui| {
                if toggle(ui, smart_on).clicked() {
                    let mut f = self.snap.smart.features();
                    f.enabled = !f.enabled;
                    self.set_features(f);
                }
                if button(ui, "Customize", Btn::Ghost).clicked() {
                    self.page = Page::Automation;
                }
            });
            divider(ui);
            let awake_on = awake.mode != AwakeMode::Off;
            let awake_desc = if awake_on {
                awake.label.clone()
            } else {
                "Stops the laptop from sleeping or dimming. Turns on for one hour.".into()
            };
            row(ui, "Keep awake", &awake_desc, 150.0, |ui| {
                if toggle(ui, awake_on).clicked() {
                    if awake_on {
                        self.send(Command::SetAwake(AwakeMode::Off, None));
                    } else {
                        self.send(Command::SetAwake(self.awake_mode, Some(60)));
                    }
                }
                if button(ui, "Options", Btn::Ghost).clicked() {
                    self.page = Page::Tools;
                }
            });
            #[cfg(windows)]
            {
                divider(ui);
                let wa = self.snap.whatsapp_status.clone();
                let desc = if wa.is_protected_fully {
                    "Fixed. Windows won't throttle WhatsApp in the background."
                } else {
                    "Windows may delay WhatsApp messages and calls when it's in the background."
                };
                row(ui, "WhatsApp responsiveness", desc, 190.0, |ui| {
                    if button(ui, "Details", Btn::Ghost).clicked() {
                        self.page = Page::EfficiencyMode;
                    }
                    if !wa.is_protected_fully
                        && button_ex(ui, "Fix now", Btn::Primary, !busy, 0.0).clicked()
                    {
                        self.send(Command::FixWhatsApp { restart: true });
                    }
                });
            }
        });

        // ── Live activity ──
        section(ui, "Live activity", "");
        let cpu = self.snap.insight.cpu;
        let cpu_hist = self.snap.cpu_history.clone();
        let ram_hist = self.snap.ram_history.clone();
        let mem = self.snap.memory.clone();
        let mut trim = false;
        tiles(ui, "activity", 2, |i, ui| {
            ui.spacing_mut().item_spacing.y = 4.0;
            if i == 0 {
                caption(ui, "Processor");
                text_label(
                    ui,
                    cpu.map(|c| format!("{c}%")).unwrap_or("—".into()),
                    f_disp(28.0),
                    text(),
                );
                ui.add_space(6.0);
                sparkline(ui, &cpu_hist, accent(), 54.0);
            } else {
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 4.0;
                        caption(ui, "Memory");
                        text_label(
                            ui,
                            if mem.total_mb > 0 {
                                format!(
                                    "{:.1} of {:.0} GB",
                                    mem.used_mb as f32 / 1024.0,
                                    (mem.total_mb as f32 / 1024.0).round()
                                )
                            } else {
                                "—".into()
                            },
                            f_disp(28.0),
                            text(),
                        );
                    });
                    ui.with_layout(Layout::right_to_left(Align::Min), |ui| {
                        if button(ui, "Free up", Btn::Ghost).clicked() {
                            trim = true;
                        }
                    });
                });
                ui.add_space(6.0);
                sparkline(
                    ui,
                    &ram_hist,
                    if mem.percent >= 85 { warn() } else { muted() },
                    54.0,
                );
            }
        });
        if trim {
            self.send(Command::TrimMemory);
        }
    }

    fn battery(&mut self, ui: &mut Ui) {
        let tel = self.snap.battery_health.clone();
        let busy = self.snap.busy;
        page_header(
            ui,
            "Battery",
            "How your laptop charges, and how to keep the battery healthy for years.",
            |_| {},
        );

        // ── Charging mode ──
        section(
            ui,
            "Charging mode",
            "What happens while the charger is connected.",
        );
        let controls = self.snap.controls.clone();
        let charge = controls.iter().find(|c| c.id == "charge").cloned();
        let ctype = controls.iter().find(|c| c.id == "charge_type").cloned();
        let limit = controls.iter().find(|c| c.id == "limit").cloned();
        let mut any = false;
        for c in [charge.clone(), ctype].into_iter().flatten() {
            any = true;
            group(ui, |ui| {
                for (i, opt) in c.options.iter().enumerate() {
                    if i > 0 {
                        divider(ui);
                    }
                    let (title, desc) = charge_explainer(c.id, opt);
                    let selected = c.value == *opt;
                    if self.choice_row(ui, (c.id, i), &title, desc, selected, !busy) {
                        self.send(Command::Set(c.id.into(), opt.clone()));
                    }
                }
            });
        }
        if let Some(c) = &limit {
            any = true;
            if charge.is_some() {
                ui.add_space(12.0);
            }
            group(ui, |ui| {
                pad(ui, 18, 16, |ui| {
                    ui.horizontal(|ui| {
                        strong(ui, "Stop charging at");
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            text_label(ui, format!("{}%", c.value), f_disp(22.0), text());
                        });
                    });
                    let labels: Vec<String> = c.options.iter().map(|o| format!("{o}%")).collect();
                    let refs: Vec<&str> = labels.iter().map(String::as_str).collect();
                    let sel = c.options.iter().position(|o| *o == c.value);
                    let w = ui.available_width();
                    if let Some(i) = segmented(ui, "limit", &refs, sel, !busy, w) {
                        self.send(Command::Set("limit".into(), c.options[i].clone()));
                    }
                    para(
                        ui,
                        "The battery stops charging at this level and the laptop runs from the charger. 80% is a good everyday balance; 60% is gentlest if you're almost always plugged in; 100% gives the most runtime.",
                    );
                });
            });
        }
        if !any {
            group(ui, |ui| {
                pad(ui, 18, 16, |ui| {
                    strong(ui, "No charging controls found");
                    para(
                        ui,
                        "Your firmware doesn't expose charge modes or limits to PulseControl. On Lenovo laptops this usually needs the Lenovo energy driver; on Linux, a kernel driver that provides charge_control_end_threshold.",
                    );
                });
            });
        }
        if self.snap.smart.enabled && self.snap.smart.battery && any {
            ui.add_space(10.0);
            note(
                ui,
                "Smart battery care is choosing between these for you. Picking one yourself pauses Smart Mode for one hour.",
            );
        }
        self.hold_note(ui);

        // ── Full charge window ──
        section(
            ui,
            "Need a full battery?",
            "Charge to 100% once, then go back to your current mode automatically.",
        );
        let boost_avail = crate::boost::Boost::new(&controls, 2).is_some();
        let boosting = !self.snap.boost.is_empty();
        let already_full = charge.as_ref().is_some_and(|c| c.value == "normal")
            || limit.as_ref().is_some_and(|c| c.value == "100");
        group(ui, |ui| {
            if boosting {
                let label = self.snap.boost.clone();
                row(ui, "Full charge in progress", &label, 120.0, |ui| {
                    if button(ui, "Stop", Btn::Secondary).clicked() {
                        self.send(Command::EndBoost);
                    }
                });
            } else {
                let desc = if !boost_avail {
                    "Needs a charge mode or charge limit control, which this device doesn't provide."
                } else if already_full {
                    "You're already charging to 100%, so there's nothing to override."
                } else {
                    "Useful before a trip. Your current mode comes back by itself when the time is up."
                };
                let items = ["1 hour", "2 hours", "4 hours"];
                let seg_w = segmented_width(ui, &items);
                row(ui, "Charge to full for", desc, seg_w + 90.0, |ui| {
                    let enabled = boost_avail && !already_full && !busy;
                    if button_ex(ui, "Start", Btn::Primary, enabled, 0.0).clicked() {
                        let hours = [1, 2, 4][self.boost_hours.min(2)];
                        self.send(Command::ChargeBoost(hours));
                    }
                    if let Some(i) = segmented(
                        ui,
                        "boost_hours",
                        &items,
                        Some(self.boost_hours.min(2)),
                        enabled,
                        0.0,
                    ) {
                        self.boost_hours = i;
                    }
                });
            }
        });

        // ── Smart battery care ──
        section(
            ui,
            "Smart battery care",
            "Let PulseControl decide when to hold back and when to fill up.",
        );
        let mut f = self.snap.smart.features();
        let before = f;
        let samples = self.snap.smart.samples;
        let avg = self.snap.smart.average_minutes;
        group(ui, |ui| {
            row(
                ui,
                "Battery care",
                "After 15 minutes on the charger with at least 50% battery, switch to Conservation (or an 80% limit) to slow wear.",
                50.0,
                |ui| {
                    let on = f.enabled && f.battery;
                    if toggle(ui, on).clicked() {
                        f.battery = !on;
                        if f.battery {
                            f.enabled = true;
                        }
                    }
                },
            );
            divider(ui);
            let learned = if samples == 0 {
                "No charging sessions learned yet.".to_string()
            } else {
                format!(
                    "{samples} session{} learned, you usually unplug after {}.",
                    if samples == 1 { "" } else { "s" },
                    duration_str(avg as u64)
                )
            };
            let plugged = self
                .snap
                .insight
                .connected_minutes
                .map(|m| format!(" Plugged in for {} so far.", duration_str(m)))
                .unwrap_or_default();
            let desc = format!(
                "Learns how long you usually stay plugged in and charges to 100% shortly before you leave. Starts working after 3 sessions. {learned}{plugged}"
            );
            row(ui, "Predictive full charge", &desc, 50.0, |ui| {
                let on = f.enabled && f.battery && f.prepare;
                let r = ui
                    .add_enabled_ui(f.enabled && f.battery, |ui| toggle(ui, on))
                    .inner;
                if r.clicked() {
                    f.prepare = !on;
                }
            });
        });
        if f != before {
            self.set_features(f);
        }

        // ── Health ──
        section(ui, "Health", "");
        group(ui, |ui| {
            pad(ui, 22, 18, |ui| {
                let wh = |v: Option<u32>| {
                    v.map(|x| format!("{:.1} Wh", x as f32 / 1000.0))
                        .unwrap_or("—".into())
                };
                let grid = [
                    (
                        "Health",
                        tel.health_pct
                            .map(|h| format!("{h}%"))
                            .unwrap_or("—".into()),
                    ),
                    (
                        "Charge cycles",
                        tel.cycle_count.map(|c| c.to_string()).unwrap_or("—".into()),
                    ),
                    ("Full capacity", wh(tel.full_mwh)),
                    ("Design capacity", wh(tel.design_mwh)),
                    (
                        "Voltage",
                        tel.voltage_mv
                            .map(|v| format!("{:.2} V", v as f32 / 1000.0))
                            .unwrap_or("—".into()),
                    ),
                    (
                        "Power now",
                        tel.rate_mw
                            .map(|r| format!("{:+.1} W", r as f32 / 1000.0))
                            .unwrap_or("—".into()),
                    ),
                ];
                for chunk in grid.chunks(3) {
                    ui.columns(3, |cols| {
                        for (i, (l, v)) in chunk.iter().enumerate() {
                            stat(&mut cols[i], l, v);
                        }
                    });
                    ui.add_space(10.0);
                }
                if let Some(h) = tel.health_pct {
                    meter(
                        ui,
                        h as f32 / 100.0,
                        if h >= 80 { accent() } else { warn() },
                    );
                    ui.add_space(4.0);
                }
                para(
                    ui,
                    "Health compares what the battery holds today with what it held new. Below about 80% you'll notice shorter runtime; that's normal after several hundred cycles.",
                );
            });
        });
        ui.add_space(12.0);
        disclosure(ui, "why_limit", "Why limit charging at all?", |ui| {
            para(
                ui,
                "Lithium-ion batteries wear fastest when they sit full and warm. A laptop that stays plugged in at 100% all day can lose a noticeable part of its capacity within a year or two.",
            );
            ui.add_space(4.0);
            para(
                ui,
                "Holding it around 60–80% while you're at a desk, and topping up to 100% only before you need the runtime, keeps the battery healthy for far longer. That's exactly what Conservation mode, the charge limit and Smart battery care do.",
            );
        });
    }

    /// Selectable list row with a radio mark. Returns true when clicked.
    fn choice_row(
        &mut self,
        ui: &mut Ui,
        id: impl std::hash::Hash,
        title: &str,
        desc: &str,
        selected: bool,
        enabled: bool,
    ) -> bool {
        let id = ui.id().with(("choice", id));
        let bg_slot = ui.painter().add(egui::Shape::Noop);
        let s = anim_bool(ui, id.with("s"), selected, 0.22);
        let ir = Frame::new()
            .inner_margin(Margin::symmetric(18, 14))
            .show(ui, |ui| {
                let w = ui.available_width();
                ui.set_width(w);
                ui.horizontal_top(|ui| {
                    let (r, _) = ui.allocate_exact_size(Vec2::splat(20.0), Sense::hover());
                    let c = r.center() + Vec2::new(0.0, 1.0);
                    ui.painter().circle_stroke(
                        c,
                        8.0,
                        Stroke::new(1.5_f32, mix(line_strong(), accent(), s)),
                    );
                    if s > 0.01 {
                        ui.painter().circle_filled(c, 4.5 * ease_out(s), accent());
                    }
                    ui.allocate_ui_with_layout(
                        Vec2::new(w - 32.0, 0.0),
                        Layout::top_down(Align::Min),
                        |ui| {
                            ui.set_width(w - 32.0);
                            ui.spacing_mut().item_spacing.y = 3.0;
                            text_label(
                                ui,
                                title,
                                f_semi(14.0),
                                if selected {
                                    text()
                                } else {
                                    mix(muted(), text(), 0.6)
                                },
                            );
                            para(ui, desc);
                        },
                    );
                });
            });
        let row_rect = ir.response.rect;
        let clickable = enabled && !selected;
        let sense = if clickable {
            Sense::click()
        } else {
            Sense::hover()
        };
        let r = ui.interact(row_rect, id, sense);
        let h = anim_bool(ui, id.with("h"), r.hovered() && clickable, 0.12);
        let fill = mix(
            mix(Color32::TRANSPARENT, accent_soft(), s * 0.8),
            raised(),
            h * 0.8,
        );
        if fill.a() > 0 {
            ui.painter().set(
                bg_slot,
                egui::Shape::rect_filled(row_rect.shrink(4.0), CornerRadius::same(9), fill),
            );
        }
        if clickable {
            r.on_hover_cursor(CursorIcon::PointingHand).clicked()
        } else {
            false
        }
    }
}

impl App {
    fn device(&mut self, ui: &mut Ui) {
        let busy = self.snap.busy;
        page_header(
            ui,
            "Device",
            "Display and hardware settings your firmware lets PulseControl change.",
            |ui| {
                if button(ui, "Rescan", Btn::Ghost).clicked() {
                    self.send(Command::Scan);
                }
            },
        );
        let controls = self.snap.controls.clone();
        let has_power = controls.iter().any(|c| c.id == "power");

        // ── Display ──
        let brightness = controls.iter().find(|c| c.id == "brightness").cloned();
        let refresh = controls.iter().find(|c| c.id == "refresh_rate").cloned();
        if brightness.is_some() || refresh.is_some() {
            section(ui, "Display", "");
            group(ui, |ui| {
                if let Some(c) = &brightness {
                    let current = c.value.parse::<f32>().unwrap_or(75.0).clamp(5.0, 100.0);
                    let mut v = self.brightness_draft.unwrap_or(current);
                    pad(ui, 18, 16, |ui| {
                        ui.horizontal(|ui| {
                            strong(ui, "Brightness");
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                text_label(ui, format!("{v:.0}%"), f_disp(20.0), text());
                            });
                        });
                        let r = slider(ui, &mut v, 5.0, 100.0, !busy);
                        if r.changed() {
                            self.brightness_draft = Some(v);
                        }
                        if r.drag_stopped() || (r.clicked() && !r.dragged()) {
                            self.brightness_draft = None;
                            self.send(Command::Set("brightness".into(), format!("{v:.0}")));
                        }
                        caption(
                            ui,
                            "Built-in screen only. External monitors use their own buttons.",
                        );
                    });
                }
                if let Some(c) = &refresh {
                    if brightness.is_some() {
                        divider(ui);
                    }
                    let labels: Vec<String> = c.options.iter().map(|o| format!("{o} Hz")).collect();
                    let refs: Vec<&str> = labels.iter().map(String::as_str).collect();
                    let w = segmented_width(ui, &refs);
                    let sel = c.options.iter().position(|o| *o == c.value);
                    let mut desc =
                        "Higher feels smoother when scrolling; lower saves battery.".to_string();
                    if self.snap.smart.enabled && self.snap.smart.display {
                        desc.push_str(" Smart Mode adjusts this automatically.");
                    }
                    row(ui, "Refresh rate", &desc, w, |ui| {
                        if let Some(i) = segmented(ui, "refresh", &refs, sel, !busy, 0.0) {
                            self.send(Command::Set("refresh_rate".into(), c.options[i].clone()));
                        }
                    });
                }
            });
        }

        // ── Everything else ──
        let others: Vec<_> = controls
            .iter()
            .filter(|c| {
                !matches!(
                    c.id,
                    "brightness" | "refresh_rate" | "power" | "charge" | "limit" | "charge_type"
                ) && !(c.id == "thermal" && !has_power)
            })
            .cloned()
            .collect();
        if !others.is_empty() {
            section(ui, "Hardware", "");
            group(ui, |ui| {
                for (i, c) in others.iter().enumerate() {
                    if i > 0 {
                        divider(ui);
                    }
                    if c.id == "keyboard" {
                        let current = c.value.parse::<f32>().unwrap_or(0.0).clamp(0.0, 100.0);
                        let mut v = self.keyboard_draft.unwrap_or(current);
                        pad(ui, 18, 16, |ui| {
                            ui.horizontal(|ui| {
                                strong(ui, c.label);
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    text_label(ui, format!("{v:.0}%"), f_disp(20.0), text());
                                });
                            });
                            let r = slider(ui, &mut v, 0.0, 100.0, !busy);
                            if r.changed() {
                                self.keyboard_draft = Some(v);
                            }
                            if r.drag_stopped() || (r.clicked() && !r.dragged()) {
                                self.keyboard_draft = None;
                                self.send(Command::Set("keyboard".into(), format!("{v:.0}")));
                            }
                        });
                        continue;
                    }
                    let (title, desc) = match c.id {
                        "usb" => (
                            "Always-on USB",
                            "Lets a USB port charge your phone while the laptop sleeps or is switched off. Uses a little battery.",
                        ),
                        "thermal" => (
                            "Fan & thermal profile",
                            "Firmware fan behaviour. Performance requires the charger.",
                        ),
                        _ => (c.label, c.detail),
                    };
                    let labels: Vec<String> =
                        c.options.iter().map(|o| option_label(c.id, o)).collect();
                    let refs: Vec<&str> = labels.iter().map(String::as_str).collect();
                    let w = segmented_width(ui, &refs);
                    let sel = c.options.iter().position(|o| *o == c.value);
                    row(ui, title, desc, w, |ui| {
                        if let Some(i) = segmented(ui, ("ctl", c.id), &refs, sel, !busy, 0.0) {
                            self.send(Command::Set(c.id.into(), c.options[i].clone()));
                        }
                    });
                }
            });
        }

        if controls.is_empty() && !busy {
            section(ui, "Nothing to adjust yet", "");
        }
        section(ui, "Missing something?", "");
        group(ui, |ui| {
            row(
                ui,
                "Check what's supported",
                "Some vendor features need administrator rights or model-specific drivers. Diagnostics shows exactly what PulseControl can see.",
                260.0,
                |ui| {
                    #[cfg(windows)]
                    if !self.snap.is_elevated
                        && button(ui, "Restart as admin", Btn::Ghost).clicked()
                    {
                        self.restart_admin(ui);
                    }
                    if button(ui, "Run diagnostics", Btn::Secondary).clicked() {
                        self.page = Page::Settings;
                        self.send(Command::Diagnostics);
                    }
                },
            );
        });
    }

    fn automation(&mut self, ui: &mut Ui) {
        page_header(
            ui,
            "Automation",
            "Let PulseControl adapt to you, or set up your own rules.",
            |_| {},
        );

        // ── Smart Mode ──
        section(
            ui,
            "Smart Mode",
            "Choose exactly what Smart Mode may change. Everything is decided on this computer.",
        );
        let mut f = self.snap.smart.features();
        let before = f;
        let reason = if !f.enabled {
            "Off. Nothing below will change unless you turn this on.".to_string()
        } else if self.snap.paused {
            "Automation is paused.".into()
        } else if !self.snap.hold.is_empty() {
            format!(
                "Paused · {}",
                self.snap.hold.trim_start_matches("Manual override · ")
            )
        } else if self.snap.insight.reason.is_empty() {
            "Starting…".into()
        } else {
            format!("Right now: {}", self.snap.insight.reason)
        };
        let has_refresh = self.snap.controls.iter().any(|c| c.id == "refresh_rate");
        let has_profile = self.profile_control().is_some();
        let has_charge = self
            .snap
            .controls
            .iter()
            .any(|c| c.id == "charge" || c.id == "limit");
        group(ui, |ui| {
            row(ui, "Smart Mode", &reason, 50.0, |ui| {
                if toggle(ui, f.enabled).clicked() {
                    f.enabled = !f.enabled;
                }
            });
            divider(ui);
            let master = f.enabled;
            ui.scope(|ui| {
                if !master {
                    ui.multiply_opacity(0.55);
                }
                let feature = |ui: &mut Ui, title: &str, desc: &str, on: &mut bool, avail: bool| {
                    let d = if avail {
                        desc.to_string()
                    } else {
                        format!("{desc} Not supported on this device.")
                    };
                    row(ui, title, &d, 50.0, |ui| {
                        let r = ui.add_enabled_ui(avail, |ui| toggle(ui, *on)).inner;
                        if r.clicked() {
                            *on = !*on;
                        }
                    });
                };
                feature(
                    ui,
                    "Power mode",
                    "Quiet on battery, Balanced when plugged in, Performance when the processor stays busy on the charger.",
                    &mut f.power,
                    has_profile,
                );
                divider(ui);
                feature(
                    ui,
                    "Battery care",
                    "Holds the charge lower (Conservation or 80%) once you've been plugged in for 15 minutes.",
                    &mut f.battery,
                    has_charge,
                );
                divider(ui);
                let mut prep = f.prepare;
                feature(
                    ui,
                    "Predictive full charge",
                    "Charges to 100% shortly before the time you usually unplug. Needs Battery care.",
                    &mut prep,
                    has_charge && f.battery,
                );
                f.prepare = prep;
                divider(ui);
                feature(
                    ui,
                    "Refresh rate",
                    "Lowest refresh rate on battery, highest when plugged in.",
                    &mut f.display,
                    has_refresh,
                );
            });
            divider(ui);
            let hold = !self.snap.hold.is_empty();
            row(
                ui,
                "Take a break",
                "Stop Smart Mode for a while, for example while gaming on battery. Changing a setting yourself also pauses it for an hour.",
                230.0,
                |ui| {
                    if hold {
                        if button(ui, "Resume", Btn::Secondary).clicked() {
                            self.send(Command::ResumeSmart);
                        }
                    } else {
                        if button_ex(ui, "4 hours", Btn::Secondary, f.enabled, 0.0).clicked() {
                            self.send(Command::PauseSmart(240));
                        }
                        if button_ex(ui, "1 hour", Btn::Secondary, f.enabled, 0.0).clicked() {
                            self.send(Command::PauseSmart(60));
                        }
                    }
                },
            );
        });
        if f != before {
            self.set_features(f);
        }

        // ── Rules ──
        section(
            ui,
            "Rules",
            "Rules win over Smart Mode. If two rules change the same setting, the higher one wins.",
        );
        let mut rules = self.snap.rules.clone();
        let controls = self.snap.controls.clone();
        let mut edited = false;
        let mut remove = None;
        let mut swap = None;
        let len = rules.len();
        group(ui, |ui| {
            let paused = self.snap.paused;
            row(
                ui,
                "Run rules",
                if paused {
                    "Paused. Neither rules nor Smart Mode will change anything."
                } else {
                    "Rules are checked every few seconds."
                },
                50.0,
                |ui| {
                    if toggle(ui, !paused).clicked() {
                        self.send(Command::Pause(!paused));
                    }
                },
            );
            for (i, r) in rules.iter_mut().enumerate() {
                divider(ui);
                let cond = match r.trigger.as_str() {
                    "ac" => "When plugged in".to_string(),
                    "battery" => "When on battery".to_string(),
                    "below" => format!("When battery is at or below {}%", r.argument),
                    "above" => format!("When battery is at or above {}%", r.argument),
                    "process" => format!("While {} is running", r.argument),
                    "absent" => format!("While {} is not running", r.argument),
                    _ => format!("{} {}", pretty(&r.trigger), r.argument),
                };
                let ctl_label = controls
                    .iter()
                    .find(|c| c.id == r.control)
                    .map(|c| c.label.to_string())
                    .unwrap_or_else(|| pretty(&r.control));
                let action = format!(
                    "Set {} to {}",
                    ctl_label,
                    option_label(&r.control, &r.value)
                );
                row(ui, &cond, &action, 230.0, |ui| {
                    if button(ui, "Remove", Btn::Ghost).clicked() {
                        remove = Some(i);
                    }
                    if button_ex(ui, "Down", Btn::Ghost, i + 1 < len, 0.0).clicked() {
                        swap = Some((i, i + 1));
                    }
                    if button_ex(ui, "Up", Btn::Ghost, i > 0, 0.0).clicked() {
                        swap = Some((i - 1, i));
                    }
                    if toggle(ui, r.enabled).clicked() {
                        r.enabled = !r.enabled;
                        edited = true;
                    }
                });
            }
        });
        if let Some(i) = remove {
            rules.remove(i);
            edited = true;
        }
        if let Some((a, b)) = swap {
            if b < rules.len() {
                rules.swap(a, b);
                edited = true;
            }
        }
        if edited {
            self.send(Command::Rules(rules));
        }

        // ── Rule builder ──
        ui.add_space(12.0);
        group(ui, |ui| {
            pad(ui, 18, 16, |ui| {
                strong(ui, "New rule");
                ui.add_space(4.0);
                let ts = [
                    ("ac", "When plugged in"),
                    ("battery", "When on battery"),
                    ("below", "When battery is at or below"),
                    ("above", "When battery is at or above"),
                    ("process", "While an app is running"),
                    ("absent", "While an app is not running"),
                ];
                self.trigger = self.trigger.min(ts.len() - 1);
                if controls.is_empty() {
                    para(
                        ui,
                        "Rules need at least one adjustable setting, and none were detected.",
                    );
                    return;
                }
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = Vec2::new(8.0, 8.0);
                    egui::ComboBox::from_id_salt("trigger")
                        .width(230.0)
                        .selected_text(ts[self.trigger].1)
                        .show_ui(ui, |ui| {
                            for (i, t) in ts.iter().enumerate() {
                                ui.selectable_value(&mut self.trigger, i, t.1);
                            }
                        });
                    if self.trigger == 2 || self.trigger == 3 {
                        ui.add(
                            egui::TextEdit::singleline(&mut self.argument)
                                .hint_text("e.g. 30")
                                .desired_width(60.0)
                                .margin(Margin::symmetric(8, 6)),
                        );
                        para(ui, "%");
                    } else if self.trigger >= 4 {
                        ui.add(
                            egui::TextEdit::singleline(&mut self.argument)
                                .hint_text("app.exe")
                                .desired_width(150.0)
                                .margin(Margin::symmetric(8, 6)),
                        );
                        egui::ComboBox::from_id_salt("rule_pick_running")
                            .selected_text("Running apps")
                            .width(140.0)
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
                    }
                });
                self.control = self.control.min(controls.len() - 1);
                let prev = self.control;
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = Vec2::new(8.0, 8.0);
                    para(ui, "set");
                    egui::ComboBox::from_id_salt("control")
                        .width(230.0)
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
                    if !c.options.is_empty() {
                        self.value = self.value.min(c.options.len() - 1);
                        para(ui, "to");
                        egui::ComboBox::from_id_salt("value")
                            .width(140.0)
                            .selected_text(option_label(c.id, &c.options[self.value]))
                            .show_ui(ui, |ui| {
                                for (i, v) in c.options.iter().enumerate() {
                                    ui.selectable_value(&mut self.value, i, option_label(c.id, v));
                                }
                            });
                    }
                });
                ui.add_space(6.0);
                let c = controls[self.control].clone();
                if !c.options.is_empty() && button(ui, "Add rule", Btn::Primary).clicked() {
                    let arg = if self.trigger >= 2 {
                        self.argument.trim().to_string()
                    } else {
                        String::new()
                    };
                    if arg.contains(['\t', '\r', '\n']) {
                        self.flash(
                            true,
                            "That rule value contains characters that can't be saved.",
                        );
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
                        self.argument.clear();
                    } else if self.trigger == 2 || self.trigger == 3 {
                        self.flash(true, "Enter a battery percentage between 0 and 100.");
                    } else {
                        self.flash(
                            true,
                            "Enter an app's executable name, for example code.exe.",
                        );
                    }
                }
            });
        });
    }

    #[cfg(windows)]
    fn efficiency_mode(&mut self, ui: &mut Ui) {
        let busy = self.snap.busy;
        page_header(
            ui,
            "Efficiency Mode",
            "Stop Windows from slowing down apps that need to react in the background.",
            |ui| {
                if button(ui, "Refresh", Btn::Ghost).clicked() {
                    self.send(Command::RefreshAppGuard);
                }
            },
        );

        // ── WhatsApp ──
        section(ui, "WhatsApp Desktop", "");
        let wa = self.snap.whatsapp_status.clone();
        let any_layer = wa.ifeo_active || wa.webview2_flags_active || wa.uwp_bg_active;
        group(ui, |ui| {
            Frame::new().inner_margin(Margin {
                left: 22,
                right: 22,
                top: 20,
                bottom: 2,
            }).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.spacing_mut().item_spacing.y = 6.0;
                ui.horizontal(|ui| {
                    icon(ui, IconKind::WhatsApp, 26.0, wa_green());
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 2.0;
                        text_label(ui, "Keep WhatsApp responsive", f_semi(16.0), text());
                        let (s, c) = if wa.is_protected_fully {
                            ("Fixed — messages, notifications and calls arrive on time.", accent())
                        } else if any_layer {
                            ("Partly fixed — re-apply to finish the remaining steps.", warn())
                        } else {
                            ("Not fixed — Windows may hold back messages while WhatsApp is in the background.", warn())
                        };
                        text_label(ui, s, f_body(13.0), c);
                    });
                });
                ui.add_space(10.0);
                strong(ui, "Why this happens");
                para(
                    ui,
                    "To save power, Windows 11 puts background apps into Efficiency Mode (EcoQoS). WhatsApp Desktop and the browser engine inside it (WebView2) get throttled as soon as the window is minimised or covered. The result: messages arrive late, notifications show up only when you open the app, and incoming calls can be missed.",
                );
                ui.add_space(8.0);
                strong(ui, "What the fix changes");
            });
            let layers = [
                (
                    wa.live_guard_enabled,
                    "Lifts throttling right now",
                    format!(
                        "Takes the running WhatsApp processes out of Efficiency Mode and keeps them out ({} app, {} WebView2 process{}).",
                        wa.running_count,
                        wa.webview2_count,
                        if wa.webview2_count == 1 { "" } else { "es" }
                    ),
                ),
                (
                    wa.ifeo_active,
                    "Makes it permanent",
                    "A Windows policy (Image File Execution Options) that tells Windows never to apply Efficiency Mode to WhatsApp — survives restarts and updates.".to_string(),
                ),
                (
                    wa.webview2_flags_active,
                    "Stops the browser engine from sleeping",
                    "Turns off WebView2's own background timer and hidden-window throttling for WhatsApp.".to_string(),
                ),
                (
                    wa.uwp_bg_active || wa.installed_pfns.is_empty(),
                    "Allows background activity",
                    if wa.installed_pfns.is_empty() {
                        "Store-app background permission — not needed for this installation.".to_string()
                    } else {
                        "Lets the Microsoft Store version run in the background, even in Battery Saver.".to_string()
                    },
                ),
            ];
            for (ok, title, desc) in layers {
                pad(ui, 22, 6, |ui| {
                    ui.horizontal_top(|ui| {
                        mark(ui, ok);
                        ui.vertical(|ui| {
                            ui.spacing_mut().item_spacing.y = 2.0;
                            text_label(ui, title, f_semi(13.5), text());
                            para(ui, desc);
                        });
                    });
                });
            }
            ui.add_space(8.0);
            divider(ui);
            let mut restart = self.wa_restart;
            row(
                ui,
                "Restart WhatsApp after applying",
                "Needed for the change to take effect immediately. Your chats aren't affected.",
                50.0,
                |ui| {
                    if toggle(ui, restart).clicked() {
                        restart = !restart;
                    }
                },
            );
            self.wa_restart = restart;
            divider(ui);
            pad(ui, 18, 14, |ui| {
                ui.horizontal(|ui| {
                    let label = if wa.is_protected_fully {
                        "Apply again"
                    } else {
                        "Fix WhatsApp"
                    };
                    if button_ex(ui, label, Btn::Primary, !busy, 140.0).clicked() {
                        self.send(Command::FixWhatsApp {
                            restart: self.wa_restart,
                        });
                    }
                    if any_layer && button_ex(ui, "Undo fix", Btn::Ghost, !busy, 0.0).clicked() {
                        self.send(Command::RevertWhatsApp);
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        caption(ui, "Windows asks for administrator permission once.");
                    });
                });
            });
        });

        // ── Other apps ──
        section(
            ui,
            "Other apps",
            "The same protection works for any app — chat, music, calls or anything that misbehaves in the background.",
        );
        let apps = self.snap.protected_apps.clone();
        let statuses = self.snap.app_guard_statuses.clone();
        let others: Vec<_> = apps
            .iter()
            .enumerate()
            .filter(|(_, a)| !a.package_pattern.eq_ignore_ascii_case("whatsapp"))
            .collect();
        if !others.is_empty() {
            group(ui, |ui| {
                for (n, (idx, app)) in others.iter().enumerate() {
                    if n > 0 {
                        divider(ui);
                    }
                    let st = statuses
                        .get(*idx)
                        .filter(|s| s.name == app.name)
                        .or_else(|| statuses.iter().find(|s| s.name == app.name));
                    let running = st.map(|s| s.running_count).unwrap_or(0);
                    let webviews = st.map(|s| s.webview2_count).unwrap_or(0);
                    let permanent = st.is_some_and(|s| s.ifeo_active);
                    let mut bits = vec![app.executables.join(", ")];
                    bits.push(match (running, webviews) {
                        (0, _) => "not running".into(),
                        (r, 0) => format!("running ({r})"),
                        (r, w) => format!("running ({r} + {w} WebView2)"),
                    });
                    if st.is_some_and(|s| s.webview2_flags_active) {
                        bits.push("WebView2 throttling off".into());
                    }
                    if st.is_some_and(|s| s.uwp_bg_active) {
                        bits.push("background allowed".into());
                    }
                    if permanent {
                        bits.push("permanent".into());
                    }
                    if app.priority != "normal" {
                        bits.push(format!("{} priority", pretty(&app.priority).to_lowercase()));
                    }
                    let desc = bits.join(" · ");
                    let live = app.live_guard;
                    let name = app.name.clone();
                    row(ui, &app.name, &desc, 300.0, |ui| {
                        if button(ui, "Remove", Btn::Ghost).clicked() {
                            self.send(Command::RemoveProtectedApp {
                                name: name.clone(),
                                remove_policy: permanent,
                            });
                        }
                        if permanent {
                            if button(ui, "Make temporary", Btn::Ghost).clicked() {
                                self.send(Command::RemoveAppPermanentPolicy(name.clone()));
                            }
                        } else if button(ui, "Make permanent", Btn::Ghost).clicked() {
                            self.send(Command::ApplyAppPermanentPolicy(name.clone()));
                        }
                        if toggle(ui, live)
                            .on_hover_text(
                                "Keep this app out of Efficiency Mode while PulseControl runs",
                            )
                            .clicked()
                        {
                            self.send(Command::ToggleAppLiveGuard {
                                name: name.clone(),
                                enabled: !live,
                            });
                        }
                    });
                }
            });
            ui.add_space(12.0);
        }

        group(ui, |ui| {
            pad(ui, 18, 16, |ui| {
                strong(ui, "Add an app");
                para(ui, "Start with a common one:");
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = Vec2::new(6.0, 6.0);
                    for preset in ecoguard::presets() {
                        let added = apps
                            .iter()
                            .any(|a| a.name.eq_ignore_ascii_case(&preset.name));
                        let label = if added {
                            format!("{} added", preset.name)
                        } else {
                            format!("+ {}", preset.name)
                        };
                        if button_ex(ui, &label, Btn::Secondary, !added && !busy, 0.0).clicked() {
                            self.send(Command::AddProtectedApp {
                                app: preset,
                                apply_permanent: false,
                            });
                        }
                    }
                });
                ui.add_space(8.0);
                para(ui, "…or pick anything that's running right now:");
                ui.add(
                    egui::TextEdit::singleline(&mut self.app_search)
                        .hint_text("Search running apps")
                        .desired_width(f32::INFINITY)
                        .margin(Margin::symmetric(10, 7)),
                );
                let q = self.app_search.trim().to_ascii_lowercase();
                let running = self.snap.running_apps.clone();
                Frame::new()
                    .fill(track())
                    .corner_radius(CornerRadius::same(8))
                    .inner_margin(Margin::same(4))
                    .show(ui, |ui| {
                        egui::ScrollArea::vertical()
                            .id_salt("running_apps")
                            .max_height(180.0)
                            .show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                ui.spacing_mut().item_spacing.y = 0.0;
                                let mut shown = 0;
                                for item in &running {
                                    if !q.is_empty() && !item.exe.contains(&q) {
                                        continue;
                                    }
                                    shown += 1;
                                    let selected =
                                        self.app_exe.trim().eq_ignore_ascii_case(&item.exe);
                                    let (r, resp) = ui.allocate_exact_size(
                                        Vec2::new(ui.available_width(), 30.0),
                                        Sense::click(),
                                    );
                                    let h = anim_bool(ui, resp.id, resp.hovered(), 0.1);
                                    let fill = if selected {
                                        surface()
                                    } else {
                                        mix(Color32::TRANSPARENT, surface(), h * 0.7)
                                    };
                                    ui.painter().rect_filled(r, CornerRadius::same(6), fill);
                                    ui.painter().text(
                                        egui::pos2(r.left() + 10.0, r.center().y),
                                        Align2::LEFT_CENTER,
                                        &item.exe,
                                        f_body(13.0),
                                        if selected { text() } else { muted() },
                                    );
                                    if item.count > 1 {
                                        ui.painter().text(
                                            egui::pos2(r.right() - 10.0, r.center().y),
                                            Align2::RIGHT_CENTER,
                                            format!("{} processes", item.count),
                                            f_body(12.0),
                                            faint(),
                                        );
                                    }
                                    if resp.on_hover_cursor(CursorIcon::PointingHand).clicked() {
                                        self.app_exe = item.exe.clone();
                                        self.app_name = nice_display_name(&item.exe);
                                    }
                                }
                                if shown == 0 {
                                    pad(ui, 8, 8, |ui| {
                                        para(ui, "No running app matches that search.");
                                    });
                                }
                            });
                    });
                ui.add_space(8.0);
                ui.columns(2, |cols| {
                    cols[0].spacing_mut().item_spacing.y = 4.0;
                    caption(&mut cols[0], "Name");
                    cols[0].add(
                        egui::TextEdit::singleline(&mut self.app_name)
                            .hint_text("e.g. OBS Studio")
                            .desired_width(f32::INFINITY)
                            .margin(Margin::symmetric(10, 7)),
                    );
                    cols[1].spacing_mut().item_spacing.y = 4.0;
                    caption(&mut cols[1], "Program file(s), comma separated");
                    cols[1].add(
                        egui::TextEdit::singleline(&mut self.app_exe)
                            .hint_text("e.g. obs64.exe")
                            .desired_width(f32::INFINITY)
                            .margin(Margin::symmetric(10, 7)),
                    );
                });
                ui.add_space(4.0);
                disclosure(ui, "add_app_advanced", "Advanced options", |ui| {
                    ui.spacing_mut().item_spacing.y = 8.0;
                    ui.horizontal(|ui| {
                        para(ui, "CPU priority");
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if let Some(i) = segmented(
                                ui,
                                "app_prio",
                                &["Normal", "Above normal", "High"],
                                Some(self.app_priority),
                                true,
                                0.0,
                            ) {
                                self.app_priority = i;
                            }
                        });
                    });
                    for (val, label) in [
                        (
                            &mut self.app_live,
                            "Keep it out of Efficiency Mode while PulseControl runs",
                        ),
                        (
                            &mut self.app_webview2,
                            "Also cover its WebView2 browser processes",
                        ),
                        (
                            &mut self.app_permanent,
                            "Make it permanent with a Windows policy (asks for admin)",
                        ),
                    ] {
                        ui.horizontal(|ui| {
                            para(ui, label);
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if toggle(ui, *val).clicked() {
                                    *val = !*val;
                                }
                            });
                        });
                    }
                    ui.horizontal(|ui| {
                        para(ui, "Store package keyword (optional)");
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            ui.add(
                                egui::TextEdit::singleline(&mut self.app_pattern)
                                    .hint_text("e.g. MSTeams")
                                    .desired_width(180.0)
                                    .margin(Margin::symmetric(10, 6)),
                            );
                        });
                    });
                });
                ui.add_space(6.0);
                if button_ex(ui, "Add app", Btn::Primary, !busy, 120.0).clicked() {
                    let exes = ecoguard::normalize_exe_list(&self.app_exe);
                    if exes.is_empty() {
                        self.flash(true, "Enter a program file name, for example discord.exe.");
                    } else {
                        let name = if self.app_name.trim().is_empty() {
                            nice_display_name(&exes[0])
                        } else {
                            self.app_name.trim().to_string()
                        };
                        let app = ProtectedApp {
                            name,
                            executables: exes,
                            package_pattern: self.app_pattern.trim().to_string(),
                            include_webview2: self.app_webview2,
                            priority: ["normal", "above_normal", "high"][self.app_priority.min(2)]
                                .to_string(),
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
    }

    fn tools(&mut self, ui: &mut Ui) {
        let busy = self.snap.busy;
        page_header(
            ui,
            "Tools",
            "Small things that make a laptop nicer to live with.",
            |_| {},
        );

        // ── Keep awake ──
        section(
            ui,
            "Keep awake",
            "Stop the laptop from sleeping during downloads, presentations or long calls.",
        );
        let awake = self.snap.awake.clone();
        let awake_on = awake.mode != AwakeMode::Off;
        group(ui, |ui| {
            let modes = ["Screen stays on", "System only"];
            let w = segmented_width(ui, &modes);
            row(
                ui,
                "What stays awake",
                "“System only” lets the screen turn off but keeps downloads and music running.",
                w,
                |ui| {
                    let sel = if self.awake_mode == AwakeMode::SystemOnly {
                        1
                    } else {
                        0
                    };
                    if let Some(i) = segmented(ui, "awake_mode", &modes, Some(sel), true, 0.0) {
                        self.awake_mode = if i == 1 {
                            AwakeMode::SystemOnly
                        } else {
                            AwakeMode::KeepDisplayOn
                        };
                        if awake_on {
                            self.send(Command::SetAwake(self.awake_mode, None));
                        }
                    }
                },
            );
            divider(ui);
            let durations = ["Off", "30 min", "1 hour", "2 hours", "Until I stop it"];
            let w = segmented_width(ui, &durations);
            let desc = if awake_on {
                awake.label.clone()
            } else {
                "Your normal sleep settings apply.".into()
            };
            row(ui, "For how long", &desc, w, |ui| {
                let sel = match (awake_on, awake.deadline) {
                    (false, _) => Some(0),
                    (true, None) => Some(4),
                    _ => None,
                };
                if let Some(i) = segmented(ui, "awake_dur", &durations, sel, true, 0.0) {
                    let cmd = match i {
                        0 => Command::SetAwake(AwakeMode::Off, None),
                        1 => Command::SetAwake(self.awake_mode, Some(30)),
                        2 => Command::SetAwake(self.awake_mode, Some(60)),
                        3 => Command::SetAwake(self.awake_mode, Some(120)),
                        _ => Command::SetAwake(self.awake_mode, None),
                    };
                    self.send(cmd);
                }
            });
        });

        // ── Memory ──
        section(ui, "Memory", "");
        let mem = self.snap.memory.clone();
        group(ui, |ui| {
            pad(ui, 18, 16, |ui| {
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 2.0;
                        text_label(
                            ui,
                            if mem.total_mb > 0 {
                                format!(
                                    "{:.1} GB of {:.0} GB in use",
                                    mem.used_mb as f32 / 1024.0,
                                    (mem.total_mb as f32 / 1024.0).round()
                                )
                            } else {
                                "Memory information unavailable".into()
                            },
                            f_semi(14.0),
                            text(),
                        );
                        para(
                            ui,
                            format!("{:.1} GB available", mem.available_mb as f32 / 1024.0),
                        );
                    });
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if button_ex(ui, "Free up memory", Btn::Secondary, !busy, 0.0).clicked() {
                            self.send(Command::TrimMemory);
                        }
                    });
                });
                ui.add_space(4.0);
                meter(
                    ui,
                    mem.percent as f32 / 100.0,
                    if mem.percent >= 85 { warn() } else { accent() },
                );
                caption(
                    ui,
                    "Asks idle apps to hand back memory they aren't using. Nothing is closed and no data is lost.",
                );
            });
        });

        // ── Scenes ──
        section(ui, "Scenes", "Change several settings at once.");
        let scenes = [
            (
                "desk",
                "At the desk",
                "Balanced power, battery held at Conservation (or 80%), keep awake off.",
            ),
            (
                "battery_saver",
                "On the go",
                "Quiet power, 40% brightness and the lowest refresh rate.",
            ),
            (
                "presentation",
                "Presenting",
                "Balanced power, 85% brightness and the screen kept on for 2 hours.",
            ),
            (
                "heavy_work",
                "Heavy work",
                if cfg!(windows) {
                    "Performance power, highest refresh rate and Efficiency Mode lifted for your apps."
                } else {
                    "Performance power and the highest refresh rate."
                },
            ),
        ];
        group(ui, |ui| {
            for (i, (id, name, desc)) in scenes.iter().enumerate() {
                if i > 0 {
                    divider(ui);
                }
                row(ui, name, desc, 90.0, |ui| {
                    if button_ex(ui, "Apply", Btn::Secondary, !busy, 72.0).clicked() {
                        self.send(Command::ApplyScene((*id).into()));
                    }
                });
            }
        });

        // ── Utilities ──
        section(ui, "Utilities", "");
        group(ui, |ui| {
            if let Some(gm) = self.snap.game_mode {
                row(
                    ui,
                    "Windows Game Mode",
                    "Reduces background activity while you play for steadier frame rates.",
                    50.0,
                    |ui| {
                        if toggle(ui, gm).clicked() {
                            self.send(Command::SetGameMode(!gm));
                        }
                    },
                );
                divider(ui);
            }
            row(
                ui,
                "Battery report",
                "A detailed history of capacity, usage and charge cycles.",
                110.0,
                |ui| {
                    if button(ui, "Create", Btn::Secondary).clicked() {
                        self.send(Command::RunQuickAction(QuickAction::BatteryReport));
                    }
                },
            );
            divider(ui);
            row(
                ui,
                "Clear DNS cache",
                "Can fix websites that won't load after a network change.",
                110.0,
                |ui| {
                    if button(ui, "Clear", Btn::Secondary).clicked() {
                        self.send(Command::RunQuickAction(QuickAction::FlushDns));
                    }
                },
            );
            #[cfg(windows)]
            {
                divider(ui);
                row(
                    ui,
                    "Restart Windows Explorer",
                    "Fixes a frozen taskbar or Start menu without signing out.",
                    110.0,
                    |ui| {
                        if button(ui, "Restart", Btn::Secondary).clicked() {
                            self.send(Command::RunQuickAction(QuickAction::RestartExplorer));
                        }
                    },
                );
            }
        });
    }

    fn settings(&mut self, ui: &mut Ui) {
        page_header(ui, "Settings", "", |_| {});

        section(ui, "Appearance", "");
        group(ui, |ui| {
            let items = ["System", "Light", "Dark"];
            let w = segmented_width(ui, &items);
            row(ui, "Theme", "Follow your system or pick one.", w, |ui| {
                let sel = match self.prefs.theme {
                    ThemeMode::System => 0,
                    ThemeMode::Light => 1,
                    ThemeMode::Dark => 2,
                };
                if let Some(i) = segmented(ui, "theme", &items, Some(sel), true, 0.0) {
                    let m = [ThemeMode::System, ThemeMode::Light, ThemeMode::Dark][i];
                    self.set_theme_mode(ui.ctx(), m);
                }
            });
            divider(ui);
            let reduce = self.prefs.reduce_motion;
            row(
                ui,
                "Reduce motion",
                "Turns off sliding, fading and the charging shimmer.",
                50.0,
                |ui| {
                    if toggle(ui, reduce).clicked() {
                        self.prefs.reduce_motion = !reduce;
                        REDUCE.with(|v| v.set(!reduce));
                        if let Err(e) = self.prefs.save() {
                            self.flash(true, e);
                        }
                    }
                },
            );
        });

        section(ui, "Startup", "");
        group(ui, |ui| {
            #[cfg(windows)]
            {
                let start = self.win.startup;
                let desc = if self.win.tray.is_some() {
                    "Closing the window keeps PulseControl in the system tray, where right-click gives quick controls."
                } else {
                    "Closing the window minimises PulseControl so automation keeps running."
                };
                let desc = if self.win.tray_error.is_empty() {
                    desc.to_string()
                } else {
                    format!("{desc} (Tray icon unavailable: {})", self.win.tray_error)
                };
                row(ui, "Start when I sign in", &desc, 50.0, |ui| {
                    if toggle(ui, start).clicked() {
                        match win::set_startup(!start) {
                            Ok(()) => self.win.startup = !start,
                            Err(e) => self.flash(true, e),
                        }
                    }
                });
                divider(ui);
                let enabled = self.win.enabled;
                let mut desc =
                    "Ctrl + Alt + 1 Quiet · Ctrl + Alt + 2 Balanced · Ctrl + Alt + 3 Performance"
                        .to_string();
                if !self.win.error.is_empty() {
                    desc = format!("{desc}\n{}", self.win.error);
                }
                row(ui, "Keyboard shortcuts", &desc, 50.0, |ui| {
                    if toggle(ui, enabled).clicked() {
                        self.win.hotkeys(!enabled);
                        self.prefs.hotkeys = self.win.enabled;
                        if let Err(e) = self.prefs.save() {
                            self.flash(true, e);
                        }
                    }
                });
            }
            #[cfg(not(windows))]
            {
                let on = prefs::startup_enabled();
                row(
                    ui,
                    "Start when I sign in",
                    "Closing the window minimises PulseControl so automation keeps running. Bind desktop shortcuts to `pulsecontrol set CONTROL VALUE`.",
                    50.0,
                    |ui| {
                        if toggle(ui, on).clicked() {
                            if let Err(e) = prefs::set_startup(!on) {
                                self.flash(true, e);
                            }
                        }
                    },
                );
            }
        });

        section(ui, "Privacy", "");
        let samples = self.snap.smart.samples;
        let avg = self.snap.smart.average_minutes;
        group(ui, |ui| {
            let desc = format!(
                "Smart Mode keeps only an average of how long you stay plugged in ({samples} sessions{}). It never leaves this computer.",
                if samples > 0 {
                    format!(", about {}", duration_str(avg as u64))
                } else {
                    String::new()
                }
            );
            row(ui, "Learned charging habits", &desc, 90.0, |ui| {
                if button(ui, "Forget", Btn::Secondary).clicked() {
                    self.send(Command::ResetLearning);
                }
            });
            divider(ui);
            row(
                ui,
                "Setup assistant",
                "Walk through the first-run choices again.",
                90.0,
                |ui| {
                    if button(ui, "Open", Btn::Secondary).clicked() {
                        self.setup = self.snap.smart.features();
                        self.onboarding = Some(0);
                    }
                },
            );
        });

        section(ui, "Diagnostics", "");
        let busy = self.snap.busy;
        group(ui, |ui| {
            row(
                ui,
                "Hardware check",
                "Lists every interface PulseControl probes and what it found.",
                260.0,
                |ui| {
                    if !self.snap.diagnostics.is_empty() && button(ui, "Copy", Btn::Ghost).clicked()
                    {
                        ui.ctx().copy_text(self.snap.diagnostics.join("\n"));
                        self.flash(false, "Diagnostics copied to the clipboard.");
                    }
                    #[cfg(windows)]
                    if !self.snap.is_elevated
                        && button(ui, "Restart as admin", Btn::Ghost).clicked()
                    {
                        self.restart_admin(ui);
                    }
                    if button_ex(ui, "Run", Btn::Secondary, !busy, 0.0).clicked() {
                        self.send(Command::Diagnostics);
                    }
                },
            );
            if !self.snap.diagnostics.is_empty() {
                pad(ui, 18, 0, |ui| {
                    Frame::new()
                        .fill(track())
                        .corner_radius(CornerRadius::same(8))
                        .inner_margin(Margin::same(12))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.spacing_mut().item_spacing.y = 2.0;
                            for d in &self.snap.diagnostics {
                                text_label(ui, d, FontId::monospace(12.0), muted());
                            }
                        });
                });
                ui.add_space(14.0);
            }
        });
        ui.add_space(12.0);
        let logs = self.snap.logs.clone();
        disclosure(ui, "activity_log", "Activity log", |ui| {
            Frame::new()
                .fill(track())
                .corner_radius(CornerRadius::same(8))
                .inner_margin(Margin::same(12))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    egui::ScrollArea::vertical()
                        .id_salt("activity_log")
                        .max_height(200.0)
                        .show(ui, |ui| {
                            ui.spacing_mut().item_spacing.y = 2.0;
                            if logs.is_empty() {
                                para(ui, "Nothing has happened yet.");
                            }
                            for l in logs.iter().rev().take(60) {
                                text_label(ui, l, FontId::monospace(12.0), muted());
                            }
                        });
                });
        });

        section(ui, "About", "");
        group(ui, |ui| {
            row(
                ui,
                &format!("PulseControl {}", env!("CARGO_PKG_VERSION")),
                "Native, private laptop control. Closing the window keeps it running; quit to stop it completely.",
                110.0,
                |ui| {
                    if button(ui, "Quit", Btn::Danger).clicked() {
                        self.exiting = true;
                        ui.ctx().send_viewport_cmd(ViewportCommand::Close);
                    }
                },
            );
        });
    }
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
        #[cfg(feature = "preview-capture")]
        if let Ok(path) = std::env::var("PULSE_PREVIEW_CAPTURE") {
            if !self.preview_requested {
                if self.preview_started.elapsed().as_secs() >= 3 && !self.snap.busy {
                    self.preview_requested = true;
                    ctx.send_viewport_cmd(ViewportCommand::Screenshot(egui::UserData::default()));
                } else {
                    ctx.request_repaint_after(Duration::from_millis(180));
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

        REDUCE.with(|v| v.set(self.prefs.reduce_motion));
        ctx.style_mut(|s| s.animation_time = if self.prefs.reduce_motion { 0.0 } else { 0.18 });
        let dark = resolve_dark(ctx, self.prefs.theme);
        if dark != self.resolved_dark {
            self.resolved_dark = dark;
            apply_theme(ctx, dark);
        }

        while let Ok(s) = self.rx.try_recv() {
            self.snap = s;
        }
        if self.snap.last_notice != self.seen_notice {
            self.seen_notice = self.snap.last_notice.clone();
            if let Some((err, msg)) = self.seen_notice.clone() {
                self.toast = Some(Toast {
                    msg,
                    err,
                    born: Instant::now(),
                    from_engine: true,
                });
            }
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
            self.snap.smart.power = true;
            self.snap.smart.battery = true;
            self.snap.smart.prepare = true;
            self.snap.smart.average_minutes = 212.0;
            self.snap.smart.samples = 12;
            self.snap.insight.reason = "On battery · quiet profile to stretch runtime".into();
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
            self.toasts(ctx);
            return;
        }

        self.sidebar(ctx);

        let just_changed = self.page != self.last_page;
        if just_changed {
            self.last_page = self.page;
            self.page_started = Instant::now();
        }
        let t = if reduced() {
            1.0
        } else {
            ease_out(self.page_started.elapsed().as_secs_f32() / 0.32)
        };
        if t < 1.0 {
            ctx.request_repaint();
        }

        egui::CentralPanel::default()
            .frame(Frame::new().fill(bg()))
            .show(ctx, |ui| {
                let panel = ui.max_rect();
                let mut scroll = egui::ScrollArea::vertical()
                    .id_salt(("page", self.page.key()))
                    .auto_shrink([false, false]);
                if just_changed {
                    scroll = scroll.vertical_scroll_offset(0.0);
                }
                scroll.show(ui, |ui| {
                    let max_w = 860.0;
                    let avail = ui.available_width();
                    let w = (avail - 72.0).min(max_w).max(320.0);
                    let side = ((avail - w) / 2.0).max(24.0);
                    ui.horizontal_top(|ui| {
                        ui.add_space(side);
                        ui.allocate_ui_with_layout(
                            Vec2::new(w, 0.0),
                            Layout::top_down(Align::Min),
                            |ui| {
                                ui.set_width(w);
                                ui.add_space(34.0 + (1.0 - t) * 16.0);
                                ui.multiply_opacity(0.0f32.max(t));
                                match self.page {
                                    Page::Overview => self.overview(ui),
                                    Page::Battery => self.battery(ui),
                                    Page::Device => self.device(ui),
                                    Page::Automation => self.automation(ui),
                                    #[cfg(windows)]
                                    Page::EfficiencyMode => self.efficiency_mode(ui),
                                    Page::Tools => self.tools(ui),
                                    Page::Settings => self.settings(ui),
                                }
                                ui.add_space(48.0);
                            },
                        );
                    });
                });
                self.busy_line(ui, panel);
            });

        self.toasts(ctx);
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
            .with_inner_size([1120.0, 780.0])
            .with_min_inner_size([900.0, 600.0]),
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
