use crate::{
    engine::{self, Command, Snapshot},
    prefs::{self, Preferences, ThemeMode},
    rules::Rule,
};
use eframe::egui::{
    self, Color32, CornerRadius, Frame, Margin, RichText, Stroke, Vec2, ViewportCommand,
};
use std::sync::mpsc::{Receiver, Sender};
thread_local! {static DARK:std::cell::Cell<bool>=const{std::cell::Cell::new(false)};}
fn themed(light: [u8; 3], dark: [u8; 3]) -> Color32 {
    let c = if DARK.with(|v| v.get()) { dark } else { light };
    Color32::from_rgb(c[0], c[1], c[2])
}
fn bg() -> Color32 {
    themed([244, 246, 250], [17, 21, 30])
}
fn sidebar() -> Color32 {
    themed([255, 255, 255], [23, 29, 40])
}
fn smart_bg() -> Color32 {
    themed([232, 239, 255], [29, 43, 72])
}
fn panel() -> Color32 {
    themed([255, 255, 255], [26, 33, 46])
}
fn border() -> Color32 {
    themed([218, 226, 237], [48, 60, 80])
}
fn accent() -> Color32 {
    themed([53, 91, 214], [139, 170, 255])
}
fn muted() -> Color32 {
    themed([94, 109, 132], [165, 180, 204])
}
fn text_color() -> Color32 {
    themed([23, 35, 56], [237, 243, 252])
}
fn button_bg() -> Color32 {
    themed([237, 241, 247], [40, 49, 66])
}
fn hover_bg() -> Color32 {
    themed([223, 231, 249], [48, 64, 91])
}
fn selected_bg() -> Color32 {
    themed([218, 229, 255], [44, 65, 105])
}
fn smart_border() -> Color32 {
    themed([188, 204, 250], [61, 84, 131])
}
fn error_color() -> Color32 {
    themed([175, 45, 45], [255, 153, 153])
}
fn primary_text() -> Color32 {
    themed([255, 255, 255], [18, 30, 54])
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
    v.override_text_color = Some(text_color());
    v.widgets.inactive.bg_fill = button_bg();
    v.widgets.inactive.weak_bg_fill = button_bg();
    v.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, border());
    v.widgets.hovered.bg_fill = hover_bg();
    v.widgets.hovered.weak_bg_fill = hover_bg();
    v.widgets.inactive.corner_radius = CornerRadius::same(8);
    v.widgets.hovered.corner_radius = CornerRadius::same(8);
    v.widgets.active.corner_radius = CornerRadius::same(8);
    v.selection.bg_fill = selected_bg();
    v.selection.stroke = Stroke::new(1.0_f32, accent());
    ctx.set_visuals(v);
}
fn resolve_dark(ctx: &egui::Context, mode: ThemeMode) -> bool {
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
        #[link(name = "advapi32")]
        extern "system" {
            fn RegGetValueW(
                key: usize,
                sub: *const u16,
                value: *const u16,
                flags: u32,
                typ: *mut u32,
                data: *mut u32,
                size: *mut u32,
            ) -> i32;
        }
        let sub: Vec<u16> = r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize"
            .encode_utf16()
            .chain([0])
            .collect();
        let val: Vec<u16> = "AppsUseLightTheme".encode_utf16().chain([0]).collect();
        let (mut d, mut size) = (1u32, 4u32);
        let n = unsafe {
            RegGetValueW(
                0x80000001u32 as i32 as isize as usize,
                sub.as_ptr(),
                val.as_ptr(),
                0x10,
                std::ptr::null_mut(),
                &mut d,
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
fn switch(ui: &mut egui::Ui, id: &str, on: bool, reduce: bool) -> egui::Response {
    let (r, response) = ui.allocate_exact_size(Vec2::new(44., 25.), egui::Sense::click());
    let t =
        ui.ctx()
            .animate_bool_with_time(egui::Id::new(id), on, if reduce { 0.001 } else { 0.18 });
    let fill = mix(border(), accent(), t);
    ui.painter().rect_filled(r, CornerRadius::same(13), fill);
    ui.painter().circle_filled(
        egui::pos2(
            egui::lerp(r.left() + 12.5..=r.right() - 12.5, t),
            r.center().y,
        ),
        9.2,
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
    response.on_hover_text(if on {
        "Turn Smart Mode off"
    } else {
        "Turn Smart Mode on"
    })
}
#[derive(Clone, Copy, PartialEq)]
enum Page {
    Overview,
    Hardware,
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
        menu::{Menu, MenuEvent, MenuItem},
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
        let mut rgba = vec![];
        for y in 0..32i32 {
            for x in 0..32i32 {
                let dx = x - 16;
                let dy = y - 16;
                let in_circle = dx * dx + dy * dy < 232;
                let line = ((x - 7).abs() < 2 && y >= 11 && y <= 20)
                    || ((x - 12).abs() < 2 && y >= 11 && y <= 22)
                    || ((x - 17).abs() < 2 && y >= 7 && y <= 24)
                    || ((x - 22).abs() < 2 && y >= 11 && y <= 20);
                rgba.extend_from_slice(if !in_circle {
                    &[0, 0, 0, 0]
                } else if line {
                    &[129, 231, 181, 255]
                } else {
                    &[25, 31, 38, 255]
                });
            }
        }
        Icon::from_rgba(rgba, 32, 32).unwrap()
    }
    pub fn restart_elevated() -> Result<(), String> {
        #[link(name = "shell32")]
        extern "system" {
            fn ShellExecuteW(
                hwnd: usize,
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
            let quiet = MenuItem::with_id("quiet", "Quiet profile", true, None);
            let balance = MenuItem::with_id("balanced", "Balanced profile", true, None);
            let perf = MenuItem::with_id("performance", "Performance profile", true, None);
            let exit = MenuItem::with_id("exit", "Exit (stop automation)", true, None);
            let _ = menu.append_items(&[&open, &quiet, &balance, &perf, &exit]);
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
                            failed = true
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
    #[cfg(feature = "preview-capture")]
    preview_requested: bool,
    #[cfg(feature = "preview-capture")]
    preview_started: std::time::Instant,
    #[cfg(windows)]
    win: win::Integration,
}
fn card() -> Frame {
    Frame::new()
        .fill(panel())
        .stroke(Stroke::new(1.0_f32, border()))
        .corner_radius(CornerRadius::same(14))
        .inner_margin(Margin::same(14))
}
fn primary(ui: &mut egui::Ui, label: &str) -> egui::Response {
    ui.add(
        egui::Button::new(RichText::new(label).strong().color(primary_text()))
            .fill(accent())
            .stroke(Stroke::NONE)
            .min_size(Vec2::new(138.0, 38.0)),
    )
}
fn logo(ui: &mut egui::Ui, size: f32) {
    let (r, _) = ui.allocate_exact_size(Vec2::splat(size), egui::Sense::hover());
    ui.painter()
        .rect_filled(r, CornerRadius::same((size * 0.24) as u8), smart_bg());
    let at = |x: f32, y: f32| egui::pos2(r.left() + size * x, r.top() + size * y);
    ui.painter().add(egui::Shape::line(
        vec![
            at(0.15, 0.55),
            at(0.32, 0.55),
            at(0.43, 0.28),
            at(0.57, 0.74),
            at(0.69, 0.44),
            at(0.85, 0.44),
        ],
        Stroke::new((size * 0.075).max(1.0), accent()),
    ));
}
fn small(ui: &mut egui::Ui, s: impl Into<String>) {
    ui.label(RichText::new(s.into()).color(muted()).size(13.0));
}
fn title(ui: &mut egui::Ui, s: &str, desc: &str) {
    ui.label(RichText::new(s).size(30.0).strong().color(text_color()));
    small(ui, desc);
    ui.add_space(18.0);
}
fn pretty(s: &str) -> String {
    let s = s.replace(['_', '-'], " ");
    let mut chars = s.chars();
    match chars.next() {
        Some(x) => x.to_uppercase().collect::<String>() + chars.as_str(),
        None => s,
    }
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
            style.spacing.item_spacing = Vec2::new(10.0, 7.0);
            style.spacing.interact_size.y = 32.0;
            style.spacing.button_padding = Vec2::new(12.0, 7.0);
            style
                .text_styles
                .insert(egui::TextStyle::Body, egui::FontId::proportional(15.0));
            style.animation_time = 0.18;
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
            Ok("overview" | "hardware" | "automation" | "settings") => None,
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
            self.local_error = e.to_string()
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
    fn theme_picker(&mut self, ui: &mut egui::Ui) {
        let mut mode = self.prefs.theme;
        egui::ComboBox::from_id_salt("appearance_mode")
            .selected_text(mode.label())
            .width(82.0)
            .show_ui(ui, |ui| {
                for m in [ThemeMode::System, ThemeMode::Light, ThemeMode::Dark] {
                    ui.selectable_value(&mut mode, m, m.label());
                }
            });
        if mode != self.prefs.theme {
            self.set_theme_mode(ui.ctx(), mode);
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
        egui::CentralPanel::default().frame(Frame::new().fill(bg()).inner_margin(Margin::same(28))).show(ctx,|ui|{egui::ScrollArea::vertical().show(ui,|ui|{ui.vertical_centered(|ui|{ui.add_space(16.0);logo(ui,64.0);ui.add_space(8.0);ui.label(RichText::new("PulseControl").size(34.0).strong());small(ui,"Your computer, tuned for you.");ui.add_space(14.0);let (r,_)=ui.allocate_exact_size(Vec2::new(176.0,6.0),egui::Sense::hover());for i in 0..3{let x=r.left()+i as f32*62.0;ui.painter().rect_filled(egui::Rect::from_min_size(egui::pos2(x,r.top()),Vec2::new(52.0,6.0)),CornerRadius::same(3),if i<=step{accent()}else{border()});}ui.add_space(16.0);});let width=ui.available_width().min(680.0);ui.horizontal(|ui|{ui.add_space(((ui.available_width()-width)/2.0).max(0.0));ui.allocate_ui_with_layout(Vec2::new(width,0.0),egui::Layout::top_down(egui::Align::LEFT),|ui|{card().show(ui,|ui|{ui.set_min_width((width-38.0).max(250.0));small(ui,format!("STEP {} OF 3",step+1));ui.add_space(6.0);match step{0=>{ui.label(RichText::new("Welcome to a smarter laptop").size(27.0).strong());ui.label("Manage performance, battery charging, and device settings from one lightweight native app.");ui.add_space(15.0);for (label,detail) in [("01   Automatic intelligence","Adapt to your power source and workload."),("02   Battery care","Use supported conservation and charge limits."),("03   Your rules","Quick profiles, shortcuts and explicit automation.")]{ui.label(RichText::new(label).strong().color(accent()).size(17.0));small(ui,detail);ui.add_space(5.0);}small(ui,"All learning and automation stay on this computer.");},1=>{ui.label(RichText::new("Meet your hardware").size(27.0).strong());small(ui,self.snap.status.model.clone());if self.snap.busy{ui.horizontal(|ui|{ui.spinner();ui.label("Checking supported device controls…");});}else{ui.label(RichText::new(format!("{} controls found",self.snap.controls.len())).color(accent()).size(20.0).strong());for c in &self.snap.controls{ui.horizontal(|ui|{let(r,_)=ui.allocate_exact_size(Vec2::splat(8.0),egui::Sense::hover());ui.painter().circle_filled(r.center(),3.6,accent());ui.label(c.label);});}if self.snap.controls.is_empty(){small(ui,"No controls were detected with the current permissions.");}small(ui,"Additional Lenovo controls may require the factory driver and administrator access. You can rescan later in Settings.");if ui.button("Rescan hardware").clicked(){self.send(Command::Scan)}}},_=>{ui.label(RichText::new("Make it work your way").size(27.0).strong());ui.add_space(8.0);ui.checkbox(&mut self.setup_smart,"Enable Smart Mode (recommended)");small(ui,"Adapt power profiles and protect the battery when supported.");ui.checkbox(&mut self.setup_predict,"Prepare a full charge before typical unplug time");small(ui,"Optional prediction based on locally learned charging sessions.");ui.checkbox(&mut self.setup_startup,"Start automatically in the background when I sign in");small(ui,"Closing the window keeps the engine running. Use Settings or the tray to exit.");#[cfg(windows)]{ui.checkbox(&mut self.setup_hotkeys,"Enable global quick-profile shortcuts");small(ui,"Ctrl + Alt + 1 / 2 / 3 for Quiet, Balanced and Performance.");}}}if !self.local_error.is_empty(){ui.label(RichText::new(&self.local_error).color(error_color()));}ui.add_space(18.0);ui.horizontal_wrapped(|ui|{if step>0&&ui.button("Back").clicked(){self.onboarding=Some(step-1)}if step<2{if primary(ui,"Continue").clicked(){self.onboarding=Some(step+1)}}else{if primary(ui,"Finish & run in background").clicked(){self.finish_setup(ctx,true)}if ui.button("Finish & open dashboard").clicked(){self.finish_setup(ctx,false)}}});});});});ui.add_space(12.0);ui.vertical_centered(|ui|small(ui,"PRIVATE BY DESIGN    •    NATIVE RUST    •    NO ACCOUNT REQUIRED"));});});
    }
    fn overview(&mut self, ui: &mut egui::Ui) {
        let st = self.snap.status.clone();
        let battery_fraction = ui.ctx().animate_value_with_time(
            egui::Id::new("battery_arc"),
            st.battery.unwrap_or(0) as f32 / 100.0,
            if self.prefs.reduce_motion {
                0.001
            } else {
                0.65
            },
        );
        let charge = st.battery.map(|n| format!("{n}%")).unwrap_or("—".into());
        let source = match st.ac {
            Some(true) => "AC connected",
            Some(false) => "On battery",
            None => "Unknown power source",
        };
        let current = self
            .snap
            .controls
            .iter()
            .find(|c| c.id == "power" || c.id == "thermal")
            .map(|c| c.value.clone())
            .unwrap_or_default();
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                small(ui, "WORKSPACE / HOME");
                ui.label(RichText::new("Device overview").size(31.0).strong());
                small(ui, st.model.clone());
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.button("Refresh device").clicked() {
                    self.send(Command::Scan);
                }
            });
        });
        ui.add_space(12.0);
        ui.columns(2, |cols| {
            card().show(&mut cols[0], |ui| {
                ui.set_min_height(182.0);
                ui.set_min_width(ui.available_width());
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        small(ui, "POWER & BATTERY");
                        ui.label(
                            RichText::new(charge.clone())
                                .size(48.0)
                                .strong()
                                .color(text_color()),
                        );
                        ui.label(RichText::new(source).color(muted()));
                    });
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let (r, _) =
                            ui.allocate_exact_size(Vec2::splat(97.0), egui::Sense::hover());
                        let center = r.center();
                        ui.painter()
                            .circle_stroke(center, 41.0, Stroke::new(8.0_f32, border()));
                        if st.battery.is_some() {
                            let pts = (0..=64)
                                .map(|i| {
                                    let a = -std::f32::consts::FRAC_PI_2
                                        + std::f32::consts::TAU
                                            * battery_fraction
                                            * (i as f32 / 64.0);
                                    center + Vec2::new(a.cos(), a.sin()) * 41.0
                                })
                                .collect();
                            ui.painter()
                                .add(egui::Shape::line(pts, Stroke::new(8.0_f32, accent())));
                        }
                        ui.painter().text(
                            center,
                            egui::Align2::CENTER_CENTER,
                            "BAT",
                            egui::FontId::proportional(13.0),
                            muted(),
                        );
                    });
                });
                ui.separator();
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        small(ui, "POWER PROFILE");
                        ui.label(
                            RichText::new(if current.is_empty() {
                                "Unavailable".into()
                            } else {
                                pretty(&current)
                            })
                            .size(18.0)
                            .strong(),
                        );
                    });
                    ui.add_space(30.0);
                    ui.vertical(|ui| {
                        small(ui, "CPU LOAD");
                        ui.label(
                            RichText::new(
                                self.snap
                                    .insight
                                    .cpu
                                    .map(|n| format!("{n}%"))
                                    .unwrap_or("—".into()),
                            )
                            .size(18.0)
                            .strong(),
                        );
                    });
                });
            });
            Frame::new()
                .fill(smart_bg())
                .stroke(Stroke::new(1.0_f32, smart_border()))
                .corner_radius(CornerRadius::same(14))
                .inner_margin(Margin::same(14))
                .show(&mut cols[1], |ui| {
                    ui.set_min_height(182.0);
                    ui.set_min_width(ui.available_width());
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("Smart management").size(21.0).strong());
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            let on = self.snap.smart.enabled;
                            if switch(ui, "smart_toggle", on, self.prefs.reduce_motion).clicked() {
                                self.send(Command::Smart(!on, self.snap.smart.prepare));
                            }
                            small(ui, if on { "On" } else { "Off" });
                        });
                    });
                    small(ui, "Automatically adapt to your workday");
                    ui.add_space(5.0);
                    ui.label(
                        RichText::new(if self.snap.paused {
                            "Automation paused"
                        } else if !self.snap.hold.is_empty() && self.snap.smart.enabled {
                            &self.snap.hold
                        } else if self.snap.smart.enabled {
                            &self.snap.insight.reason
                        } else {
                            "Enable Smart Mode to manage power for you."
                        })
                        .size(17.0)
                        .strong()
                        .color(accent()),
                    );
                    small(
                        ui,
                        format!(
                            "{} learned charging sessions{}",
                            self.snap.smart.samples,
                            self.snap
                                .insight
                                .connected_minutes
                                .map(|m| format!(" · AC connected {}h {:02}m", m / 60, m % 60))
                                .unwrap_or_default()
                        ),
                    );
                    ui.add_space(7.0);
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
                        } else if primary(ui, "Resume").clicked() {
                            self.send(Command::ResumeSmart)
                        }
                        let mut predict = self.snap.smart.prepare;
                        if ui.checkbox(&mut predict, "Predictive charge").changed() {
                            self.send(Command::Smart(self.snap.smart.enabled, predict));
                        }
                    });
                });
        });
        ui.add_space(12.0);
        ui.label(RichText::new("Power profiles").size(20.0).strong());
        small(ui, "Switch instantly or let Smart Mode choose.");
        ui.columns(3, |cols| {
            for (i, (mode, label, desc, key)) in [
                ("quiet", "Quiet", "Lower power and noise", "Alt Ctrl 1"),
                (
                    "balanced",
                    "Balanced",
                    "Everyday productivity",
                    "Alt Ctrl 2",
                ),
                (
                    "performance",
                    "Performance",
                    "Prioritize performance",
                    "Alt Ctrl 3",
                ),
            ]
            .into_iter()
            .enumerate()
            {
                let selected = current == mode
                    || match mode {
                        "quiet" => matches!(current.as_str(), "low-power" | "cool"),
                        "balanced" => current == "balance",
                        _ => current == "high-performance",
                    };
                let f = if selected {
                    card().stroke(Stroke::new(1.5_f32, accent()))
                } else {
                    card()
                };
                f.show(&mut cols[i], |ui| {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(label).size(19.0).strong().color(if selected {
                            accent()
                        } else {
                            text_color()
                        }));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            small(ui, if selected { "ACTIVE" } else { "" })
                        });
                    });
                    small(ui, desc);
                    ui.add_space(7.0);
                    if ui
                        .add_enabled(
                            !self.snap.busy,
                            egui::Button::new(if selected { "Selected" } else { "Apply" })
                                .fill(if selected { smart_bg() } else { button_bg() })
                                .stroke(Stroke::new(
                                    1.0_f32,
                                    if selected { accent() } else { border() },
                                ))
                                .min_size(Vec2::new(100.0, 32.0)),
                        )
                        .clicked()
                    {
                        self.send(Command::Profile(mode.into()));
                    }
                    small(ui, key);
                });
            }
        });
        ui.add_space(9.0);
        card().show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.label(RichText::new("Charge for a trip").size(19.0).strong());
                    small(
                        ui,
                        if self.snap.boost.is_empty() {
                            "Allow a full charge temporarily, then restore the previous limit."
                                .into()
                        } else {
                            self.snap.boost.clone()
                        },
                    );
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if !self.snap.boost.is_empty() {
                        if ui.button("End & restore").clicked() {
                            self.send(Command::EndBoost)
                        }
                    } else {
                        let available = crate::boost::Boost::new(&self.snap.controls, 2).is_some();
                        if ui
                            .add_enabled(
                                available && !self.snap.busy,
                                egui::Button::new("Charge for 2h"),
                            )
                            .clicked()
                        {
                            self.send(Command::ChargeBoost(2));
                        }
                    }
                });
            });
        });
    }
    fn hardware(&mut self, ui: &mut egui::Ui) {
        title(
            ui,
            "Hardware",
            "Only controls exposed by the detected firmware and operating system.",
        );
        if self.snap.controls.is_empty() {
            card().show(ui, |ui| {
                ui.label("No supported controls detected yet.");
                small(
                    ui,
                    "Check the device drivers and run a diagnostic scan in Settings.",
                );
            });
        }
        let controls = self.snap.controls.clone();
        for c in controls {
            card().show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(c.label).size(19.0).strong());
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(RichText::new(pretty(&c.value)).color(accent()).strong());
                    });
                });
                small(ui, c.detail);
                ui.add_space(6.0);
                ui.horizontal_wrapped(|ui| {
                    for v in &c.options {
                        let selected = *v == c.value;
                        let label = pretty(v);
                        if ui
                            .add_enabled(
                                !self.snap.busy,
                                egui::Button::new(label).selected(selected),
                            )
                            .clicked()
                        {
                            self.send(Command::Set(c.id.into(), v.clone()));
                        }
                    }
                });
            });
            ui.add_space(5.0);
        }
        ui.add_space(9.0);
        card().show(ui,|ui|{ui.set_min_width(ui.available_width());ui.label(RichText::new("Missing a device setting?").size(19.0).strong());small(ui,"Some Lenovo features require a model-specific driver or administrator permissions. PulseControl shows only detected hardware controls.");ui.horizontal_wrapped(|ui|{if ui.button("Run device diagnostics").clicked(){self.page=Page::Settings;self.send(Command::Diagnostics);}#[cfg(windows)] if ui.button("Restart as administrator").clicked(){match win::restart_elevated(){Ok(())=>{self.exiting=true;ui.ctx().send_viewport_cmd(ViewportCommand::Close);},Err(e)=>self.local_error=e}}});});
    }
    fn automation(&mut self, ui: &mut egui::Ui) {
        title(
            ui,
            "Automation",
            "Create explicit rules. The first matching rule for each control wins.",
        );
        card().show(ui,|ui|{ui.set_min_width(ui.available_width());let mut p=self.snap.paused;if ui.checkbox(&mut p,"Pause all automation").changed(){self.send(Command::Pause(p));}small(ui,"Rules take priority over Smart Mode. They run when the matching condition changes.");});
        ui.add_space(8.0);
        let mut new = self.snap.rules.clone();
        if new.is_empty() {
            small(
                ui,
                "No custom rules yet. Smart Mode can manage your default behavior automatically.",
            );
        }
        let mut edited = false;
        let mut remove = None;
        let mut move_up = None;
        for (i, r) in new.iter_mut().enumerate() {
            card().show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                ui.horizontal_wrapped(|ui| {
                    if ui.checkbox(&mut r.enabled, "").changed() {
                        edited = true
                    }
                    ui.label(
                        RichText::new(format!(
                            "{} {} → {}: {}",
                            pretty(&r.trigger),
                            r.argument,
                            pretty(&r.control),
                            pretty(&r.value)
                        ))
                        .strong(),
                    );
                    if ui
                        .add_enabled(i > 0, egui::Button::new("Move up"))
                        .clicked()
                    {
                        move_up = Some(i)
                    }
                    if ui.button("Remove").clicked() {
                        remove = Some(i)
                    }
                });
            });
        }
        if let Some(i) = remove {
            new.remove(i);
            edited = true
        }
        if let Some(i) = move_up {
            if i < new.len() && i > 0 {
                new.swap(i - 1, i);
                edited = true
            }
        }
        if edited {
            self.send(Command::Rules(new));
        }
        ui.add_space(12.0);
        card().show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.label(RichText::new("New rule").size(20.0).strong());
            let ts = [
                ("ac", "When plugged in"),
                ("battery", "When on battery"),
                ("below", "Battery at or below"),
                ("process", "App is running"),
                ("absent", "App is not running"),
            ];
            small(ui, "WHEN");
            egui::ComboBox::from_id_salt("trigger")
                .width(340.0)
                .selected_text(ts[self.trigger].1)
                .show_ui(ui, |ui| {
                    for (i, t) in ts.iter().enumerate() {
                        ui.selectable_value(&mut self.trigger, i, t.1);
                    }
                });
            if self.trigger >= 2 {
                ui.add(egui::TextEdit::singleline(&mut self.argument).hint_text(
                    if self.trigger == 2 {
                        "Battery percentage (0–100)"
                    } else {
                        "Executable name, e.g. code.exe"
                    },
                ));
            }
            let controls = self.snap.controls.clone();
            if controls.is_empty() {
                small(ui, "Detect a compatible control before creating rules.");
                return;
            }
            self.control = self.control.min(controls.len() - 1);
            let prev = self.control;
            small(ui, "CHANGE CONTROL");
            egui::ComboBox::from_id_salt("control")
                .width(340.0)
                .selected_text(controls[self.control].label)
                .show_ui(ui, |ui| {
                    for (i, c) in controls.iter().enumerate() {
                        ui.selectable_value(&mut self.control, i, c.label);
                    }
                });
            if self.control != prev {
                self.value = 0
            }
            let c = &controls[self.control];
            if c.options.is_empty() {
                return;
            }
            self.value = self.value.min(c.options.len() - 1);
            small(ui, "TO");
            egui::ComboBox::from_id_salt("value")
                .width(340.0)
                .selected_text(pretty(&c.options[self.value]))
                .show_ui(ui, |ui| {
                    for (i, v) in c.options.iter().enumerate() {
                        ui.selectable_value(&mut self.value, i, pretty(v));
                    }
                });
            if primary(ui, "Add rule").clicked() {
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
        card().show(ui,|ui|{ui.set_min_width(ui.available_width());ui.horizontal(|ui|{ui.label(RichText::new("Appearance").size(20.0).strong());self.theme_picker(ui);});small(ui,"System follows the operating system’s appearance. Select Light or Dark to override it.");if ui.checkbox(&mut self.prefs.reduce_motion,"Reduce animations").changed(){if let Err(e)=self.prefs.save(){self.local_error=e;}}});
        ui.add_space(8.0);

        title(
            ui,
            "Settings",
            "Background behavior, shortcuts, and device diagnostics.",
        );
        card().show(ui,|ui|{ui.set_min_width(ui.available_width());ui.label(RichText::new("Background operation").size(20.0).strong());#[cfg(windows)]{small(ui,if self.win.tray.is_some(){"Closing the window keeps PulseControl in the system tray. Right-click the tray icon to exit."}else{"Tray icon unavailable. Closing will minimize to keep automation running."});if !self.win.tray_error.is_empty(){small(ui,format!("Tray: {}",self.win.tray_error));}let mut start=self.win.startup;if ui.checkbox(&mut start,"Launch in the background when I sign in").changed(){match win::set_startup(start){Ok(())=>self.win.startup=start,Err(e)=>self.local_error=e}}}#[cfg(not(windows))]{small(ui,"Closing minimizes PulseControl to keep automation running. Use Exit PulseControl below to stop it.");let mut on=prefs::startup_enabled();if ui.checkbox(&mut on,"Launch in the background when I sign in").changed(){if let Err(e)=prefs::set_startup(on){self.local_error=e;}}}});
        ui.add_space(8.0);
        card().show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.label(RichText::new("Keyboard shortcuts").size(20.0).strong());
            #[cfg(windows)]
            {
                let mut enabled = self.win.enabled;
                if ui
                    .checkbox(&mut enabled, "Enable global profile shortcuts")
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
                    ui.label(RichText::new(&self.win.error).color(error_color()));
                }
            }
            #[cfg(not(windows))]
            small(
                ui,
                "Assign a desktop environment shortcut to pulsecontrol set CONTROL VALUE.",
            );
        });
        ui.add_space(8.0);
        card().show(ui,|ui|{ui.set_min_width(ui.available_width());ui.label(RichText::new("Privacy & learning").size(20.0).strong());small(ui,"Smart Mode stores only aggregate AC session duration and sample count on this computer. No cloud or app usage history.");if ui.button("Reset learned habits").clicked(){self.send(Command::ResetLearning)}});
        ui.add_space(8.0);
        card().show(ui,|ui|{ui.set_min_width(ui.available_width());ui.label(RichText::new("Device diagnostics").size(20.0).strong());small(ui,"Run a read-only scan to identify unavailable drivers, permissions or firmware settings.");ui.horizontal(|ui|{if ui.add_enabled(!self.snap.busy,egui::Button::new("Run diagnostics")).clicked(){self.send(Command::Diagnostics)}if ui.add_enabled(!self.snap.busy,egui::Button::new("Rescan controls")).clicked(){self.send(Command::Scan)}});for d in &self.snap.diagnostics{ui.label(d);}#[cfg(windows)] if ui.button("Restart as administrator").clicked(){match win::restart_elevated(){Ok(())=>{self.exiting=true;ui.ctx().send_viewport_cmd(ViewportCommand::Close);},Err(e)=>self.local_error=e}}if ui.button("Copy diagnostics").clicked(){ui.ctx().copy_text(self.snap.diagnostics.join("\n"));}if ui.button("Run onboarding again").clicked(){self.setup_smart=self.snap.smart.enabled;self.setup_predict=self.snap.smart.prepare;self.onboarding=Some(0);}if ui.button("Exit PulseControl").clicked(){self.exiting=true;ui.ctx().send_viewport_cmd(ViewportCommand::Close);}});
        ui.add_space(8.0);
        card().show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.label(RichText::new("Activity").size(20.0).strong());
            for r in self.snap.logs.iter().rev().take(20) {
                ui.label(r);
            }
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
                    ctx.request_repaint_after(std::time::Duration::from_millis(200));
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
                }
            }
        }

        #[cfg(feature = "preview-capture")]
        if std::env::var("PULSE_PREVIEW_DEMO").as_deref() == Ok("1") { /* only screenshot builds substitute demonstration telemetry, without making hardware writes */
        }
        let dark = resolve_dark(ctx, self.prefs.theme);
        if dark != self.resolved_dark {
            self.resolved_dark = dark;
            apply_theme(ctx, dark);
        }
        while let Ok(s) = self.rx.try_recv() {
            self.snap = s
        }
        #[cfg(feature = "preview-capture")]
        if std::env::var("PULSE_PREVIEW_DEMO").as_deref() == Ok("1") {
            self.snap.status.model = "Demo laptop · sample telemetry".into();
            self.snap.status.ac = Some(true);
            self.snap.status.battery = Some(78);
            self.snap.insight.cpu = Some(18);
            self.snap.insight.connected_minutes = Some(95);
            self.snap.smart.enabled = true;
            self.snap.smart.samples = 8;
            self.snap.insight.reason = "On AC: balanced · battery protection active".into();
            self.snap.controls = vec![
                crate::hardware::Control {
                    id: "power",
                    label: "Power profile",
                    value: "balanced".into(),
                    options: vec!["quiet".into(), "balanced".into(), "performance".into()],
                    detail: "Demonstration of supported hardware controls",
                },
                crate::hardware::Control {
                    id: "charge",
                    label: "Battery charging",
                    value: "conservation".into(),
                    options: vec!["normal".into(), "conservation".into()],
                    detail: "Sample firmware battery conservation mode",
                },
            ];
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
        egui::TopBottomPanel::top("navigation")
            .exact_height(72.0)
            .show_separator_line(false)
            .frame(
                Frame::new()
                    .fill(sidebar())
                    .stroke(Stroke::new(1.0_f32, border()))
                    .inner_margin(Margin::symmetric(22, 12)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    logo(ui, 40.0);
                    ui.vertical(|ui| {
                        ui.label(
                            RichText::new("PulseControl")
                                .size(20.0)
                                .strong()
                                .color(text_color()),
                        );
                        small(ui, "Device manager");
                    });
                    ui.add_space(20.0);
                    for (p, name) in [
                        (Page::Overview, "Home"),
                        (Page::Hardware, "Hardware"),
                        (Page::Automation, "Automation"),
                        (Page::Settings, "Settings"),
                    ] {
                        let selected = self.page == p;
                        let anim = ctx.animate_bool_with_time(
                            egui::Id::new(("nav_anim", name)),
                            selected,
                            if self.prefs.reduce_motion {
                                0.001
                            } else {
                                0.18
                            },
                        );
                        let button =
                            egui::Button::new(RichText::new(name).strong().color(if selected {
                                accent()
                            } else {
                                muted()
                            }))
                            .fill(mix(sidebar(), smart_bg(), anim))
                            .stroke(Stroke::NONE)
                            .corner_radius(CornerRadius::same(8))
                            .min_size(Vec2::new(87.0, 36.0));
                        if ui.add(button).clicked() {
                            self.page = p;
                        }
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        self.theme_picker(ui);
                        ui.label(
                            RichText::new(if self.snap.busy {
                                "Working"
                            } else {
                                "Engine online"
                            })
                            .size(13.0)
                            .color(muted()),
                        );
                        let (r, _) =
                            ui.allocate_exact_size(Vec2::splat(10.0), egui::Sense::hover());
                        ui.painter().circle_filled(
                            r.center(),
                            4.0,
                            Color32::from_rgb(36, 161, 113),
                        );
                    });
                });
            });
        egui::CentralPanel::default()
            .frame(Frame::new().fill(bg()).inner_margin(Margin::same(26)))
            .show(ctx, |ui| {
                if self.snap.busy {
                    ui.horizontal(|ui| {
                        ui.spinner();
                        small(ui, "Working with hardware…");
                    });
                }
                if !self.local_error.is_empty() {
                    ui.label(RichText::new(&self.local_error).color(error_color()));
                }
                if self.page != self.last_page {
                    self.last_page = self.page;
                    self.page_started = std::time::Instant::now();
                }
                let t = if self.prefs.reduce_motion {
                    1.0
                } else {
                    (self.page_started.elapsed().as_secs_f32() / 0.19).min(1.0)
                };
                if t < 1.0 {
                    ctx.request_repaint();
                }
                ui.multiply_opacity(0.72 + 0.28 * (1.0 - (1.0 - t) * (1.0 - t)));
                egui::ScrollArea::vertical().show(ui, |ui| match self.page {
                    Page::Overview => self.overview(ui),
                    Page::Hardware => self.hardware(ui),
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
            .with_inner_size([1120.0, 780.0])
            .with_min_inner_size([930.0, 600.0]),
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
