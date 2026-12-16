//! The settings window (`--settings`). Runs as its own short-lived process so the tray never
//! loads a GUI framework; closing the window ends the process and frees everything.

use crate::config::*;
use crate::history::History;
use crate::hotkey::Hotkey;
use crate::paths::Paths;
use crate::scan::{Group, ROOT_GROUP, image_label, scan_mode};
use crate::state::AppState;
use crate::win::ipc::{self, Command, SETTINGS_TITLE};
use crate::win::system;
use eframe::egui::{
    self, Align, Button, Color32, ComboBox, DragValue, Grid, Id, Key, KeyboardShortcut, Layout,
    Modifiers, RichText, ScrollArea, Slider, TextEdit, ViewportCommand,
};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

const WINDOW_SIZE: [f32; 2] = [640.0, 600.0];
const REPO_URL: &str = "https://github.com/madarlevi/wallpaper-changer";

pub fn run() -> Result<(), String> {
    let Some(_mutex) = system::single_instance(ipc::SETTINGS_MUTEX) else {
        focus_existing_window();
        return Ok(());
    };

    let paths = Paths::resolve();
    let (config, load_error) = match Config::load(&paths.config_file) {
        Ok(Some(c)) => (c, None),
        Ok(None) => (Config::default(), None),
        Err(e) => (Config::default(), Some(e.to_string())),
    };

    let mut viewport = egui::ViewportBuilder::default()
        .with_title(SETTINGS_TITLE)
        .with_inner_size(WINDOW_SIZE)
        .with_min_inner_size([520.0, 420.0]);
    if let Ok(icon) = eframe::icon_data::from_png_bytes(include_bytes!("../../assets/icon.png")) {
        viewport = viewport.with_icon(Arc::new(icon));
    }
    if let Some(pos) = near_tray_position() {
        viewport = viewport.with_position(pos);
    }
    let options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };
    eframe::run_native(
        "wallpaper-changer-settings",
        options,
        Box::new(move |cc| {
            install_fonts(&cc.egui_ctx);
            Ok(Box::new(SettingsApp::new(paths, config, load_error)))
        }),
    )
    .map_err(|e| e.to_string())
}

/// Bottom-right corner of the primary work area, i.e. next to the tray.
fn near_tray_position() -> Option<egui::Pos2> {
    use windows::Win32::Foundation::RECT;
    use windows::Win32::UI::HiDpi::GetDpiForSystem;
    use windows::Win32::UI::WindowsAndMessaging::{
        SPI_GETWORKAREA, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS, SystemParametersInfoW,
    };
    let mut rect = RECT::default();
    unsafe {
        SystemParametersInfoW(
            SPI_GETWORKAREA,
            0,
            Some((&mut rect as *mut RECT).cast()),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
        )
        .ok()?;
    }
    let scale = unsafe { GetDpiForSystem() } as f32 / 96.0;
    let margin = 12.0;
    // Leave room for the title bar and borders that are added around the inner size.
    let x = rect.right as f32 / scale - WINDOW_SIZE[0] - margin - 16.0;
    let y = rect.bottom as f32 / scale - WINDOW_SIZE[1] - margin - 40.0;
    Some(egui::pos2(
        x.max(rect.left as f32 / scale),
        y.max(rect.top as f32 / scale),
    ))
}

fn focus_existing_window() {
    use windows::Win32::UI::WindowsAndMessaging::{
        FindWindowW, SW_RESTORE, SetForegroundWindow, ShowWindow,
    };
    use windows::core::{HSTRING, PCWSTR};
    unsafe {
        if let Ok(hwnd) = FindWindowW(PCWSTR::null(), &HSTRING::from(SETTINGS_TITLE)) {
            let _ = ShowWindow(hwnd, SW_RESTORE);
            let _ = SetForegroundWindow(hwnd);
        }
    }
}

/// Segoe UI looks native and covers every Hungarian letter; egui's bundled fonts stay as fallback.
fn install_fonts(ctx: &egui::Context) {
    let windir = std::env::var_os("WINDIR").unwrap_or_else(|| "C:\\Windows".into());
    let Ok(bytes) = std::fs::read(Path::new(&windir).join("Fonts").join("segoeui.ttf")) else {
        return;
    };
    let mut fonts = egui::FontDefinitions::default();
    fonts.font_data.insert(
        "segoe".to_owned(),
        Arc::new(egui::FontData::from_owned(bytes)),
    );
    if let Some(family) = fonts.families.get_mut(&egui::FontFamily::Proportional) {
        family.insert(0, "segoe".to_owned());
    }
    ctx.set_fonts(fonts);
}

/// Opens the system folder picker.
fn pick_folder(initial: &Path) -> Option<PathBuf> {
    use windows::Win32::System::Com::{
        CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx,
        CoTaskMemFree,
    };
    use windows::Win32::UI::Shell::{
        FOS_FORCEFILESYSTEM, FOS_PICKFOLDERS, FileOpenDialog, IFileOpenDialog, IShellItem,
        SHCreateItemFromParsingName, SIGDN_FILESYSPATH,
    };
    use windows::Win32::UI::WindowsAndMessaging::FindWindowW;
    use windows::core::{HSTRING, PCWSTR};
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let dialog: IFileOpenDialog =
            CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER).ok()?;
        let options = dialog.GetOptions().ok()?;
        dialog
            .SetOptions(options | FOS_PICKFOLDERS | FOS_FORCEFILESYSTEM)
            .ok()?;
        let _ = dialog.SetTitle(&HSTRING::from("Válaszd ki a mód mappáját"));
        if initial.is_dir()
            && let Ok(item) = SHCreateItemFromParsingName::<_, _, IShellItem>(
                &HSTRING::from(initial.as_os_str()),
                None,
            )
        {
            let _ = dialog.SetFolder(&item);
        }
        let owner = FindWindowW(PCWSTR::null(), &HSTRING::from(SETTINGS_TITLE)).ok();
        dialog.Show(owner).ok()?;
        let item = dialog.GetResult().ok()?;
        let name = item.GetDisplayName(SIGDN_FILESYSPATH).ok()?;
        let path = name.to_string().ok();
        CoTaskMemFree(Some(name.0 as *const _));
        path.map(PathBuf::from)
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Tab {
    Modes,
    Timing,
    Randomness,
    Display,
    General,
}

impl Tab {
    const ALL: [(Tab, &'static str); 5] = [
        (Tab::Modes, "Módok"),
        (Tab::Timing, "Időzítés"),
        (Tab::Randomness, "Véletlenszerűség"),
        (Tab::Display, "Megjelenítés"),
        (Tab::General, "Általános"),
    ];
}

/// Result of scanning one mode folder, cached until the inputs change.
struct ScanCache {
    folder: PathBuf,
    selection: Selection,
    result: Result<Vec<Group>, String>,
}

struct Status {
    text: String,
    error: bool,
    at: Instant,
}

struct SettingsApp {
    paths: Paths,
    /// What's on disk.
    saved: Config,
    /// What's being edited.
    cfg: Config,
    tab: Tab,
    selected_mode: usize,
    scan: Option<ScanCache>,
    extensions_text: String,
    status: Option<Status>,
    confirm_close: bool,
    allow_close: bool,
    history: History,
    history_read_at: Option<Instant>,
}

impl SettingsApp {
    fn new(paths: Paths, cfg: Config, load_error: Option<String>) -> Self {
        let selected_mode = cfg
            .modes
            .iter()
            .position(|m| m.name == cfg.active_mode)
            .unwrap_or(0);
        let mut app = Self {
            paths,
            saved: cfg.clone(),
            extensions_text: cfg.selection.extensions.join(", "),
            cfg,
            tab: Tab::Modes,
            selected_mode,
            scan: None,
            status: None,
            confirm_close: false,
            allow_close: false,
            history: History::default(),
            history_read_at: None,
        };
        if let Some(e) = load_error {
            app.set_status(
                format!("A config.toml hibás, alapértékek betöltve: {e}"),
                true,
            );
        }
        app
    }

    fn dirty(&self) -> bool {
        self.cfg != self.saved
    }

    fn set_status(&mut self, text: impl Into<String>, error: bool) {
        self.status = Some(Status {
            text: text.into(),
            error,
            at: Instant::now(),
        });
    }

    fn save(&mut self) -> bool {
        let mut cfg = self.cfg.clone();
        cfg.normalize();
        if let Err(e) = cfg.validate() {
            self.set_status(e.to_string(), true);
            return false;
        }
        if let Err(e) = cfg.save(&self.paths.config_file) {
            self.set_status(format!("Mentés sikertelen: {e}"), true);
            return false;
        }
        self.extensions_text = cfg.selection.extensions.join(", ");
        self.saved = cfg.clone();
        self.cfg = cfg;
        if ipc::send(Command::ReloadConfig) {
            self.set_status("Mentve ✔", false);
        } else {
            start_tray();
            self.set_status("Mentve ✔ – a háttérváltó elindult.", false);
        }
        true
    }

    fn refresh_history(&mut self) {
        let stale = self
            .history_read_at
            .is_none_or(|t| t.elapsed() > Duration::from_millis(1500));
        if stale {
            self.history = AppState::load(&self.paths.state_file).history;
            self.history_read_at = Some(Instant::now());
        }
    }

    fn mode_groups(&mut self) -> &Result<Vec<Group>, String> {
        let mode = &self.cfg.modes[self.selected_mode];
        let fresh = self
            .scan
            .as_ref()
            .is_some_and(|s| s.folder == mode.folder && s.selection == self.cfg.selection);
        if !fresh {
            let result = if mode.folder.as_os_str().is_empty() {
                Err("Nincs mappa megadva.".to_string())
            } else {
                scan_mode(&mode.folder, &self.cfg.selection)
                    .map_err(|e| format!("A mappa nem olvasható: {e}"))
            };
            self.scan = Some(ScanCache {
                folder: mode.folder.clone(),
                selection: self.cfg.selection.clone(),
                result,
            });
        }
        &self.scan.as_ref().expect("filled above").result
    }
}

fn start_tray() {
    if let Ok(exe) = std::env::current_exe() {
        let _ = std::process::Command::new(exe).spawn();
    }
}

impl eframe::App for SettingsApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.refresh_history();
        ctx.request_repaint_after(Duration::from_secs(2));

        if ctx.input_mut(|i| i.consume_shortcut(&KeyboardShortcut::new(Modifiers::COMMAND, Key::S)))
        {
            self.save();
        }

        // Ask before throwing away unsaved changes.
        if ctx.input(|i| i.viewport().close_requested()) && self.dirty() && !self.allow_close {
            ctx.send_viewport_cmd(ViewportCommand::CancelClose);
            self.confirm_close = true;
        }

        egui::Panel::top("tabs").show(ui, |ui| {
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                for (tab, label) in Tab::ALL {
                    ui.selectable_value(&mut self.tab, tab, RichText::new(label).size(15.0));
                }
            });
            ui.add_space(4.0);
        });

        egui::Panel::bottom("actions").show(ui, |ui| {
            ui.add_space(6.0);
            self.bottom_bar(ui);
            ui.add_space(6.0);
        });

        egui::CentralPanel::default_margins().show(ui, |ui| {
            ScrollArea::vertical()
                .auto_shrink([false, false])
                .show(ui, |ui| match self.tab {
                    Tab::Modes => self.modes_tab(ui),
                    Tab::Timing => self.timing_tab(ui),
                    Tab::Randomness => self.randomness_tab(ui),
                    Tab::Display => self.display_tab(ui),
                    Tab::General => self.general_tab(ui),
                });
        });

        if self.confirm_close {
            self.close_dialog(&ctx);
        }
    }
}

// ---------------------------------------------------------------------------------------------
// UI sections
// ---------------------------------------------------------------------------------------------

fn section(ui: &mut egui::Ui, title: &str) {
    ui.add_space(10.0);
    ui.label(RichText::new(title).strong().size(15.0));
    ui.add_space(2.0);
}

fn hint(ui: &mut egui::Ui, text: &str) {
    ui.label(RichText::new(text).weak().small());
}

fn error_text(ui: &mut egui::Ui, text: &str) {
    ui.label(RichText::new(text).color(Color32::from_rgb(220, 80, 80)));
}

impl SettingsApp {
    fn bottom_bar(&mut self, ui: &mut egui::Ui) {
        let current = self
            .history
            .current()
            .and_then(|r| r.first())
            .map(|p| image_label(p));
        ui.horizontal(|ui| {
            let running = ipc::tray_running();
            if running {
                ui.label(RichText::new("● Fut").color(Color32::from_rgb(60, 170, 90)));
            } else {
                ui.label(RichText::new("● Nem fut").color(Color32::from_rgb(220, 80, 80)));
                if ui.small_button("Indítás").clicked() {
                    start_tray();
                }
            }
            if let Some(label) = current {
                ui.label(RichText::new(format!("Most: {label}")).weak());
            }
        });
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            if ui
                .add_enabled(ipc::tray_running(), Button::new("◀ Előző"))
                .on_hover_text("Előző háttérkép")
                .clicked()
            {
                ipc::send(Command::Previous);
                self.history_read_at = None;
            }
            if ui
                .add_enabled(ipc::tray_running(), Button::new("Következő ▶"))
                .on_hover_text("Új háttérkép most")
                .clicked()
            {
                ipc::send(Command::Next);
                self.history_read_at = None;
            }

            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui.button("Bezárás").clicked() {
                    ui.ctx().send_viewport_cmd(ViewportCommand::Close);
                }
                let dirty = self.dirty();
                if ui
                    .add_enabled(dirty, Button::new("Elvetés"))
                    .on_hover_text("Változások visszavonása")
                    .clicked()
                {
                    self.cfg = self.saved.clone();
                    self.extensions_text = self.cfg.selection.extensions.join(", ");
                    self.selected_mode = self.selected_mode.min(self.cfg.modes.len() - 1);
                }
                let save_label = if dirty {
                    RichText::new("Mentés").strong()
                } else {
                    RichText::new("Mentés")
                };
                if ui
                    .add_enabled(dirty, Button::new(save_label))
                    .on_hover_text("Ctrl+S")
                    .clicked()
                {
                    self.save();
                }
                if let Some(status) = &self.status {
                    if status.error || status.at.elapsed() < Duration::from_secs(6) {
                        let color = if status.error {
                            Color32::from_rgb(220, 80, 80)
                        } else {
                            Color32::from_rgb(60, 170, 90)
                        };
                        ui.label(RichText::new(&status.text).color(color));
                    }
                } else if dirty {
                    ui.label(RichText::new("Mentetlen változások").weak());
                }
            });
        });
    }

    fn close_dialog(&mut self, ctx: &egui::Context) {
        egui::Modal::new(Id::new("confirm_close")).show(ctx, |ui| {
            ui.set_width(320.0);
            ui.heading("Mentetlen változások");
            ui.label("Mented a módosításokat bezárás előtt?");
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                if ui
                    .button(RichText::new("Mentés és bezárás").strong())
                    .clicked()
                {
                    self.confirm_close = false;
                    if self.save() {
                        self.allow_close = true;
                        ctx.send_viewport_cmd(ViewportCommand::Close);
                    }
                }
                if ui.button("Elvetés").clicked() {
                    self.confirm_close = false;
                    self.allow_close = true;
                    ctx.send_viewport_cmd(ViewportCommand::Close);
                }
                if ui.button("Mégse").clicked() {
                    self.confirm_close = false;
                }
            });
        });
    }

    // ---------------- Modes ----------------

    fn modes_tab(&mut self, ui: &mut egui::Ui) {
        section(ui, "Aktív mód");
        let names: Vec<String> = self.cfg.modes.iter().map(|m| m.name.clone()).collect();
        ComboBox::from_id_salt("active_mode")
            .selected_text(&self.cfg.active_mode)
            .width(220.0)
            .show_ui(ui, |ui| {
                for name in &names {
                    ui.selectable_value(&mut self.cfg.active_mode, name.clone(), name);
                }
            });
        hint(
            ui,
            "A tálcaikon jobb gombos menüjéből is gyorsan válthatsz módot.",
        );

        section(ui, "Módok");
        ui.horizontal(|ui| {
            for (i, name) in names.iter().enumerate() {
                let label = if *name == self.cfg.active_mode {
                    format!("★ {name}")
                } else {
                    name.clone()
                };
                ui.selectable_value(&mut self.selected_mode, i, label);
            }
        });
        ui.horizontal(|ui| {
            if ui.button("+ Új mód").clicked() {
                let mut n = self.cfg.modes.len() + 1;
                let mut name = format!("Mód {n}");
                while self.cfg.modes.iter().any(|m| m.name == name) {
                    n += 1;
                    name = format!("Mód {n}");
                }
                self.cfg.modes.push(Mode::new(name, PathBuf::new()));
                self.selected_mode = self.cfg.modes.len() - 1;
            }
            let can_delete = self.cfg.modes.len() > 1;
            if ui
                .add_enabled(can_delete, Button::new("Törlés"))
                .on_disabled_hover_text("Legalább egy módnak maradnia kell.")
                .clicked()
            {
                let removed = self.cfg.modes.remove(self.selected_mode);
                if removed.name == self.cfg.active_mode {
                    self.cfg.active_mode = self.cfg.modes[0].name.clone();
                }
                self.selected_mode = self.selected_mode.min(self.cfg.modes.len() - 1);
            }
            if ui
                .add_enabled(self.selected_mode > 0, Button::new("◀"))
                .on_hover_text("Előrébb")
                .clicked()
            {
                self.cfg
                    .modes
                    .swap(self.selected_mode, self.selected_mode - 1);
                self.selected_mode -= 1;
            }
            if ui
                .add_enabled(
                    self.selected_mode + 1 < self.cfg.modes.len(),
                    Button::new("▶"),
                )
                .on_hover_text("Hátrébb")
                .clicked()
            {
                self.cfg
                    .modes
                    .swap(self.selected_mode, self.selected_mode + 1);
                self.selected_mode += 1;
            }
        });

        ui.separator();
        self.mode_editor(ui);
    }

    fn mode_editor(&mut self, ui: &mut egui::Ui) {
        let idx = self.selected_mode;
        Grid::new("mode_fields")
            .num_columns(2)
            .spacing([10.0, 8.0])
            .show(ui, |ui| {
                ui.label("Név:");
                let old_name = self.cfg.modes[idx].name.clone();
                ui.add(TextEdit::singleline(&mut self.cfg.modes[idx].name).desired_width(240.0));
                if self.cfg.modes[idx].name != old_name && self.cfg.active_mode == old_name {
                    self.cfg.active_mode = self.cfg.modes[idx].name.clone();
                }
                ui.end_row();

                ui.label("Mappa:");
                ui.horizontal(|ui| {
                    let mut folder = self.cfg.modes[idx].folder.display().to_string();
                    if ui
                        .add(TextEdit::singleline(&mut folder).desired_width(300.0))
                        .changed()
                    {
                        self.cfg.modes[idx].folder = PathBuf::from(folder.trim());
                    }
                    if ui.button("Tallózás…").clicked()
                        && let Some(p) = pick_folder(&self.cfg.modes[idx].folder)
                    {
                        self.cfg.modes[idx].folder = p;
                    }
                    let folder = self.cfg.modes[idx].folder.clone();
                    if ui
                        .add_enabled(folder.is_dir(), Button::new("Megnyitás"))
                        .clicked()
                    {
                        system::open_path(&folder);
                    }
                });
                ui.end_row();
            });

        section(ui, "Csoportok");
        hint(
            ui,
            "Minden almappa egy csoport (pl. „Avatar”, „Éhezők viadala”). A program előbb \
             véletlenszerűen csoportot választ, majd abból egy képet – így ugyanabból a \
             csoportból nem jön kép túl gyakran egymás után.",
        );
        ui.add_space(4.0);

        let weighting = self.cfg.selection.group_weighting;
        let groups = match self.mode_groups() {
            Ok(g) => g.clone(),
            Err(e) => {
                let e = e.clone();
                error_text(ui, &e);
                return;
            }
        };
        if ui.small_button("⟳ Újraolvasás").clicked() {
            self.scan = None;
        }
        if groups.is_empty() {
            error_text(ui, "Ebben a mappában nincs egyetlen kép sem.");
            return;
        }
        if groups.iter().all(|g| g.key == ROOT_GROUP) {
            ui.label(
                RichText::new(
                    "Tipp: a képek most mind egy mappában vannak, így egy csoportot alkotnak. \
                     Rendezd őket almappákba (pl. filmenként), és a program csoportonként fog váltogatni.",
                )
                .color(Color32::from_rgb(214, 160, 40)),
            );
        }

        let mode = &mut self.cfg.modes[idx];
        let base = |g: &Group| -> f64 {
            let n = g.images.len() as f64;
            match weighting {
                GroupWeighting::Equal => 1.0,
                GroupWeighting::ImageCount => n,
                GroupWeighting::SqrtImageCount => n.sqrt(),
            }
        };
        let total: f64 = groups
            .iter()
            .filter(|g| !g.images.is_empty())
            .map(|g| {
                let s = mode.group_settings(&g.key);
                if s.enabled { base(g) * s.weight } else { 0.0 }
            })
            .sum();

        ui.add_space(4.0);
        Grid::new("groups")
            .num_columns(5)
            .striped(true)
            .spacing([14.0, 6.0])
            .show(ui, |ui| {
                ui.label(RichText::new("Be").strong());
                ui.label(RichText::new("Csoport").strong());
                ui.label(RichText::new("Képek").strong());
                ui.label(RichText::new("Súly").strong())
                    .on_hover_text("1 = normál, 2 = kétszer olyan gyakran, 0,5 = feleannyiszor");
                ui.label(RichText::new("Esély").strong()).on_hover_text(
                    "Hozzávetőleges esély egy-egy váltásnál (a tiltási szabály nélkül)",
                );
                ui.end_row();
                for g in &groups {
                    let mut s = mode.group_settings(&g.key);
                    let before = s;
                    ui.checkbox(&mut s.enabled, "");
                    ui.label(g.display_name());
                    ui.label(g.images.len().to_string());
                    ui.add_enabled(
                        s.enabled,
                        DragValue::new(&mut s.weight)
                            .range(0.0..=10.0)
                            .speed(0.05)
                            .fixed_decimals(2),
                    );
                    let share = if s.enabled && total > 0.0 && !g.images.is_empty() {
                        format!("{:.0}%", base(g) * s.weight / total * 100.0)
                    } else {
                        "–".into()
                    };
                    ui.label(share);
                    ui.end_row();
                    if s != before {
                        mode.groups.insert(g.key.clone(), s);
                    }
                }
            });
    }

    // ---------------- Timing ----------------

    fn timing_tab(&mut self, ui: &mut egui::Ui) {
        let t = &mut self.cfg.timing;
        section(ui, "Váltási időköz");
        let secs = t.interval_secs;
        let (mut h, mut m, mut s) = (secs / 3600, (secs % 3600) / 60, secs % 60);
        ui.horizontal(|ui| {
            let mut changed = false;
            changed |= ui
                .add(DragValue::new(&mut h).range(0..=168).suffix(" óra"))
                .changed();
            changed |= ui
                .add(DragValue::new(&mut m).range(0..=59).suffix(" perc"))
                .changed();
            changed |= ui
                .add(DragValue::new(&mut s).range(0..=59).suffix(" mp"))
                .changed();
            if changed {
                t.interval_secs =
                    (h * 3600 + m * 60 + s).clamp(MIN_INTERVAL_SECS, MAX_INTERVAL_SECS);
            }
            ui.label(RichText::new(format!("= {}", format_duration(t.interval_secs))).weak());
        });
        ui.horizontal_wrapped(|ui| {
            for (label, value) in [
                ("1 p", 60),
                ("5 p", 300),
                ("15 p", 900),
                ("30 p", 1800),
                ("1 ó", 3600),
                ("2 ó", 7200),
                ("6 ó", 21_600),
                ("1 nap", 86_400),
            ] {
                ui.selectable_value(&mut t.interval_secs, value, label);
            }
        });

        section(ui, "Viselkedés");
        ui.checkbox(&mut t.change_on_startup, "Váltás a program indulásakor");
        ui.checkbox(
            &mut t.reset_timer_on_manual_change,
            "Kézi váltás után az időzítő újraindul",
        );
        ui.checkbox(&mut t.pause_on_battery, "Ne váltson akkumulátoros üzemben");
        ui.checkbox(
            &mut t.pause_when_fullscreen,
            "Ne váltson, amíg teljes képernyős alkalmazás fut (játék, videó, prezentáció)",
        );
        ui.horizontal(|ui| {
            ui.label("Elhalasztott váltás újrapróbálása:");
            ui.add(
                DragValue::new(&mut t.retry_delay_secs)
                    .range(5..=3600)
                    .suffix(" mp"),
            );
        });
        hint(
            ui,
            "Szüneteltetni a tálcaikon menüjéből vagy gyorsbillentyűvel lehet.",
        );
    }

    // ---------------- Randomness ----------------

    fn randomness_tab(&mut self, ui: &mut egui::Ui) {
        let s = &mut self.cfg.selection;
        section(ui, "Csoportok ismétlődése");
        ui.horizontal(|ui| {
            ui.label("Az utolsó");
            ui.add(DragValue::new(&mut s.group_cooldown).range(0..=20));
            ui.label("csoportból ne válasszon újra");
        });
        hint(
            ui,
            "Pl. 2 esetén a legutóbbi két csoport biztosan kimarad. Automatikusan legfeljebb \
             „csoportok száma − 1”, így mindig marad választható csoport.",
        );

        ui.add_space(6.0);
        ui.horizontal(|ui| {
            ui.label("Rég nem látott csoportok előnyben:");
            ui.add(Slider::new(&mut s.freshness_bias, 0.0..=3.0).step_by(0.1));
        });
        hint(
            ui,
            "0 = tisztán véletlen; nagyobb érték = egyenletesebb körforgás, de kevésbé kiszámíthatatlan.",
        );

        section(ui, "Csoport kiválasztása");
        for w in GroupWeighting::ALL {
            ui.radio_value(&mut s.group_weighting, w, w.label());
        }

        section(ui, "Kép kiválasztása a csoporton belül");
        for o in ImageOrder::ALL {
            ui.radio_value(&mut s.image_order, o, o.label());
        }

        section(ui, "Mappák");
        ui.label("A mód mappájában közvetlenül lévő képek:");
        for l in LooseImages::ALL {
            ui.radio_value(&mut s.loose_images, l, l.label());
        }
        ui.checkbox(
            &mut s.recursive,
            "A csoportmappák almappáiban lévő képek is számítanak",
        );
        ui.horizontal(|ui| {
            ui.label("Fájltípusok:");
            if ui
                .add(TextEdit::singleline(&mut self.extensions_text).desired_width(320.0))
                .changed()
            {
                let list: Vec<String> = self
                    .extensions_text
                    .split([',', ' ', ';'])
                    .map(|e| e.trim().trim_start_matches('.').to_ascii_lowercase())
                    .filter(|e| !e.is_empty())
                    .collect();
                if !list.is_empty() {
                    s.extensions = list;
                }
            }
        });

        section(ui, "Rotáció");
        if ui
            .button("Rotáció újrakezdése")
            .on_hover_text(
                "Elfelejti, mely képek és csoportok voltak már (az előzmények megmaradnak)",
            )
            .clicked()
        {
            if ipc::send(Command::ResetRotation) {
                self.set_status("A rotáció újraindult.", false);
            } else {
                self.set_status("A háttérváltó nem fut.", true);
            }
        }
    }

    // ---------------- Display ----------------

    fn display_tab(&mut self, ui: &mut egui::Ui) {
        let d = &mut self.cfg.display;
        section(ui, "Illesztés");
        for f in FitStyle::ALL {
            ui.radio_value(&mut d.fit, f, f.label());
        }
        section(ui, "Több monitor");
        ui.add_enabled_ui(d.fit != FitStyle::Span, |ui| {
            for m in MultiMonitor::ALL {
                ui.radio_value(&mut d.multi_monitor, m, m.label());
            }
        });
        if d.fit == FitStyle::Span {
            hint(ui, "Kiterjesztésnél egy kép fut át az összes monitoron.");
        }
    }

    // ---------------- General ----------------

    fn general_tab(&mut self, ui: &mut egui::Ui) {
        let g = &mut self.cfg.general;
        section(ui, "Indítás");
        ui.checkbox(&mut g.start_with_windows, "Indítás a Windows-zal");

        section(ui, "Tálcaikon");
        ui.horizontal(|ui| {
            ui.label("Bal kattintás:");
            ComboBox::from_id_salt("left_click")
                .selected_text(g.left_click.label())
                .show_ui(ui, |ui| {
                    for c in TrayClick::ALL {
                        ui.selectable_value(&mut g.left_click, c, c.label());
                    }
                });
        });
        ui.checkbox(
            &mut g.show_notification,
            "Értesítés megjelenítése minden váltásnál",
        );

        section(ui, "Gyorsbillentyűk");
        hint(
            ui,
            "Pl. Ctrl+Alt+Right, Ctrl+Shift+N, Win+Alt+P. Üresen hagyva kikapcsolva.",
        );
        Grid::new("hotkeys")
            .num_columns(3)
            .spacing([10.0, 6.0])
            .show(ui, |ui| {
                for (label, value) in [
                    ("Következő háttér:", &mut g.hotkey_next),
                    ("Előző háttér:", &mut g.hotkey_previous),
                    ("Szüneteltetés:", &mut g.hotkey_pause),
                ] {
                    ui.label(label);
                    ui.add_sized([180.0, 22.0], TextEdit::singleline(value));
                    if value.trim().is_empty() {
                        ui.label(RichText::new("kikapcsolva").weak());
                    } else {
                        match Hotkey::parse(value) {
                            Ok(hk) => ui.label(
                                RichText::new(format!("✔ {hk}"))
                                    .color(Color32::from_rgb(60, 170, 90)),
                            ),
                            Err(e) => {
                                ui.label(RichText::new(e).color(Color32::from_rgb(220, 80, 80)))
                            }
                        };
                    }
                    ui.end_row();
                }
            });

        section(ui, "Fájlok");
        let config_dir = self.paths.config_dir().to_path_buf();
        ui.horizontal(|ui| {
            ui.label(
                RichText::new(self.paths.config_file.display().to_string())
                    .monospace()
                    .small(),
            );
            if ui.small_button("Mappa").clicked() {
                system::open_path(&config_dir);
            }
        });
        let log = self.paths.log_file.clone();
        ui.horizontal(|ui| {
            ui.label(RichText::new(log.display().to_string()).monospace().small());
            if ui
                .add_enabled(log.is_file(), Button::new("Napló").small())
                .clicked()
            {
                system::open_path(&log);
            }
        });

        section(ui, "Névjegy");
        ui.horizontal(|ui| {
            ui.label(format!(
                "Háttérkép váltó v{} – GPL-3.0",
                env!("CARGO_PKG_VERSION")
            ));
            if ui.link("GitHub").clicked() {
                system::open_path(Path::new(REPO_URL));
            }
        });
    }
}
