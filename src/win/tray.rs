//! The tray process: a hidden window, a notification icon, a timer and global hotkeys.
//! No GUI framework is loaded here, which keeps the resident footprint at a few MB.

use crate::config::{Config, MultiMonitor, TrayClick};
use crate::history::Round;
use crate::hotkey::{Hotkey, MOD_NOREPEAT};
use crate::paths::Paths;
use crate::scan::scan_mode;
use crate::state::AppState;
use crate::win::ipc::{self, Command, TRAY_CLASS, WM_TRAY};
use crate::win::system::{self, copy_wide, now_unix};
use crate::win::{autostart, wallpaper};
use std::cell::RefCell;
use std::path::{Path, PathBuf};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM};
use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    HOT_KEY_MODIFIERS, RegisterHotKey, UnregisterHotKey,
};
use windows::Win32::UI::Shell::{
    NIF_ICON, NIF_INFO, NIF_MESSAGE, NIF_TIP, NIIF_ERROR, NIIF_NOSOUND, NIIF_USER, NIM_ADD,
    NIM_DELETE, NIM_MODIFY, NOTIFY_ICON_INFOTIP_FLAGS, NOTIFYICONDATAW, Shell_NotifyIconW,
};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{HSTRING, PCWSTR, w};

const TIMER_ID: usize = 1;
const TRAY_UID: u32 = 1;
const HOTKEY_NEXT: i32 = 1;
const HOTKEY_PREV: i32 = 2;
const HOTKEY_PAUSE: i32 = 3;
/// Longest timer period; the due time is re-checked at least this often (handles sleep/resume).
const MAX_TICK_MS: u64 = 60_000;
/// Delay of the first change after start, so Explorer has time to come up at logon.
const STARTUP_DELAY_SECS: u64 = 3;

const ID_NEXT: u32 = 100;
const ID_PREV: u32 = 101;
const ID_PAUSE: u32 = 102;
const ID_REVEAL: u32 = 103;
const ID_OPEN_FOLDER: u32 = 104;
const ID_SETTINGS: u32 = 105;
const ID_EXIT: u32 = 106;
const ID_MODE_BASE: u32 = 1000;

struct App {
    hwnd: HWND,
    paths: Paths,
    config: Config,
    state: AppState,
    rng: fastrand::Rng,
    icon: HICON,
    icon_paused: HICON,
    taskbar_created: u32,
    /// Last error shown, so the same error doesn't pop up on every tick.
    last_error: Option<String>,
}

thread_local! {
    static APP: RefCell<Option<App>> = const { RefCell::new(None) };
}

/// Runs `f` on the app, unless it is already borrowed (re-entrant message during a call).
fn with_app<R>(f: impl FnOnce(&mut App) -> R) -> Option<R> {
    APP.with(|cell| cell.try_borrow_mut().ok()?.as_mut().map(f))
}

enum Nav {
    /// Automatic change: always a fresh pick.
    Auto,
    /// Manual "next": forward in history if we went back, otherwise a fresh pick.
    Next,
    Previous,
}

pub fn run() -> Result<(), String> {
    let Some(_mutex) = system::single_instance(ipc::TRAY_MUTEX) else {
        // Already running: starting it again opens the settings of the running instance.
        ipc::send(Command::OpenSettings);
        return Ok(());
    };

    unsafe {
        // MTA: COM calls to Explorer don't pump messages, so the window procedure is never re-entered.
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
    }
    system::allow_dark_menus();

    let paths = Paths::resolve();
    let (config, first_run, config_error) = match Config::load(&paths.config_file) {
        Ok(Some(cfg)) => (cfg, false, None),
        Ok(None) => {
            let cfg = Config::default();
            let _ = cfg.save(&paths.config_file);
            (cfg, true, None)
        }
        Err(e) => (Config::default(), false, Some(e.to_string())),
    };
    let state = AppState::load(&paths.state_file);

    let hwnd = create_window()?;
    let taskbar_created = unsafe { RegisterWindowMessageW(w!("TaskbarCreated")) };
    let (icon, icon_paused) = load_icons();

    let app = App {
        hwnd,
        paths,
        config,
        state,
        rng: fastrand::Rng::new(),
        icon,
        icon_paused,
        taskbar_created,
        last_error: None,
    };
    APP.with(|cell| *cell.borrow_mut() = Some(app));

    with_app(|app| {
        app.add_icon();
        app.apply_system_settings();
        let now = now_unix();
        let next = match app.state.next_change_unix {
            _ if app.config.timing.change_on_startup => now + STARTUP_DELAY_SECS,
            Some(t) if t > now => t,
            _ => now + app.config.timing.interval_secs,
        };
        app.state.next_change_unix = Some(next);
        app.arm_timer();
        app.update_icon();
        if let Some(e) = config_error {
            app.error(&format!(
                "A beállítások nem tölthetők be, alapértékek használata.\n{e}"
            ));
        }
        if first_run {
            open_settings();
        }
    });

    let mut msg = MSG::default();
    unsafe {
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }

    APP.with(|cell| {
        if let Some(app) = cell.borrow_mut().take() {
            app.save_state();
        }
    });
    Ok(())
}

fn create_window() -> Result<HWND, String> {
    unsafe {
        let instance = GetModuleHandleW(None).map_err(|e| e.to_string())?;
        let class = WNDCLASSW {
            lpfnWndProc: Some(wnd_proc),
            hInstance: instance.into(),
            lpszClassName: TRAY_CLASS,
            ..Default::default()
        };
        if RegisterClassW(&class) == 0 {
            return Err("RegisterClassW failed".into());
        }
        // A real (never shown) top-level window, because message-only windows don't get the
        // TaskbarCreated broadcast that's needed to restore the icon after Explorer restarts.
        CreateWindowExW(
            WS_EX_TOOLWINDOW,
            TRAY_CLASS,
            w!("Wallpaper Changer"),
            WS_OVERLAPPED,
            0,
            0,
            0,
            0,
            None,
            None,
            Some(instance.into()),
            None,
        )
        .map_err(|e| e.to_string())
    }
}

fn load_icons() -> (HICON, HICON) {
    unsafe {
        let instance = GetModuleHandleW(None).ok();
        let size = GetSystemMetrics(SM_CXSMICON);
        let load = |id: usize| -> HICON {
            instance
                .and_then(|inst| {
                    LoadImageW(
                        Some(inst.into()),
                        PCWSTR(id as *const u16),
                        IMAGE_ICON,
                        size,
                        size,
                        LR_DEFAULTCOLOR,
                    )
                    .ok()
                })
                .map(|h| HICON(h.0))
                .or_else(|| LoadIconW(None, IDI_APPLICATION).ok())
                .unwrap_or_default()
        };
        (load(1), load(2))
    }
}

extern "system" fn wnd_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match msg {
        WM_TRAY => {
            match lparam.0 as u32 {
                WM_LBUTTONUP => {
                    let click = with_app(|app| app.config.general.left_click);
                    match click {
                        Some(TrayClick::NextWallpaper) => {
                            with_app(|app| app.navigate(Nav::Next));
                        }
                        Some(TrayClick::OpenSettings) => open_settings(),
                        _ => {}
                    }
                }
                WM_RBUTTONUP | WM_CONTEXTMENU => show_menu(hwnd),
                _ => {}
            }
            LRESULT(0)
        }
        WM_TIMER if wparam.0 == TIMER_ID => {
            with_app(App::on_timer);
            LRESULT(0)
        }
        WM_HOTKEY => {
            match wparam.0 as i32 {
                HOTKEY_NEXT => with_app(|app| app.navigate(Nav::Next)),
                HOTKEY_PREV => with_app(|app| app.navigate(Nav::Previous)),
                HOTKEY_PAUSE => with_app(App::toggle_pause),
                _ => None,
            };
            LRESULT(0)
        }
        WM_QUERYENDSESSION => LRESULT(1),
        WM_ENDSESSION => {
            with_app(|app| app.save_state());
            LRESULT(0)
        }
        WM_DESTROY => {
            with_app(|app| app.remove_icon());
            unsafe { PostQuitMessage(0) };
            LRESULT(0)
        }
        _ => {
            if let Some(cmd) = Command::from_msg(msg) {
                handle_command(cmd);
                return LRESULT(0);
            }
            let is_taskbar_created = with_app(|app| app.taskbar_created == msg).unwrap_or(false);
            if is_taskbar_created && msg != 0 {
                with_app(|app| {
                    app.add_icon();
                    app.update_icon();
                });
                return LRESULT(0);
            }
            unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
        }
    }
}

fn handle_command(cmd: Command) {
    match cmd {
        Command::ReloadConfig => {
            with_app(App::reload_config);
        }
        Command::Next => {
            with_app(|app| app.navigate(Nav::Next));
        }
        Command::Previous => {
            with_app(|app| app.navigate(Nav::Previous));
        }
        Command::TogglePause => {
            with_app(App::toggle_pause);
        }
        Command::OpenSettings => open_settings(),
        Command::ResetRotation => {
            with_app(|app| {
                app.state.reset_rotation();
                app.save_state();
            });
        }
        Command::Exit => {
            // Destroy outside the borrow: WM_DESTROY is delivered synchronously and needs the app.
            if let Some(hwnd) = with_app(|app| app.hwnd) {
                unsafe {
                    let _ = DestroyWindow(hwnd);
                }
            }
        }
    }
}

fn open_settings() {
    if let Ok(exe) = std::env::current_exe() {
        let _ = std::process::Command::new(exe).arg("--settings").spawn();
    }
}

fn show_menu(hwnd: HWND) {
    // Build the menu while borrowing the app, but release the borrow before TrackPopupMenu,
    // which runs a modal loop that dispatches other messages (e.g. the timer) to us.
    let Some((menu, mode_names)) = with_app(|app| app.build_menu()) else {
        return;
    };
    let cmd = unsafe {
        let mut pt = POINT::default();
        let _ = GetCursorPos(&mut pt);
        let _ = SetForegroundWindow(hwnd);
        let cmd = TrackPopupMenu(
            menu,
            TPM_RETURNCMD | TPM_NONOTIFY | TPM_RIGHTBUTTON | TPM_BOTTOMALIGN,
            pt.x,
            pt.y,
            None,
            hwnd,
            None,
        );
        let _ = PostMessageW(Some(hwnd), WM_NULL, WPARAM(0), LPARAM(0));
        let _ = DestroyMenu(menu);
        cmd.0 as u32
    };
    match cmd {
        0 => {}
        ID_NEXT => {
            with_app(|app| app.navigate(Nav::Next));
        }
        ID_PREV => {
            with_app(|app| app.navigate(Nav::Previous));
        }
        ID_PAUSE => {
            with_app(App::toggle_pause);
        }
        ID_REVEAL => {
            if let Some(Some(path)) = with_app(|app| app.current_image()) {
                system::reveal_in_explorer(&path);
            }
        }
        ID_OPEN_FOLDER => {
            if let Some(folder) = with_app(|app| app.config.active().folder.clone()) {
                system::open_path(&folder);
            }
        }
        ID_SETTINGS => open_settings(),
        ID_EXIT => unsafe {
            let _ = DestroyWindow(hwnd);
        },
        id if id >= ID_MODE_BASE => {
            if let Some(name) = mode_names.get((id - ID_MODE_BASE) as usize) {
                let name = name.clone();
                with_app(|app| app.switch_mode(&name));
            }
        }
        _ => {}
    }
}

impl App {
    // ---------- tray icon ----------

    fn notify_data(&self) -> NOTIFYICONDATAW {
        NOTIFYICONDATAW {
            cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: self.hwnd,
            uID: TRAY_UID,
            ..Default::default()
        }
    }

    fn add_icon(&self) {
        let mut nid = self.notify_data();
        nid.uFlags = NIF_ICON | NIF_MESSAGE | NIF_TIP;
        nid.uCallbackMessage = WM_TRAY;
        nid.hIcon = self.icon;
        copy_wide(&mut nid.szTip, "Háttérkép váltó");
        unsafe {
            let _ = Shell_NotifyIconW(NIM_ADD, &nid);
        }
    }

    fn remove_icon(&self) {
        let nid = self.notify_data();
        unsafe {
            let _ = Shell_NotifyIconW(NIM_DELETE, &nid);
        }
    }

    /// Refreshes the icon (normal/paused) and the tooltip.
    fn update_icon(&self) {
        let mut nid = self.notify_data();
        nid.uFlags = NIF_ICON | NIF_TIP;
        nid.hIcon = if self.state.paused {
            self.icon_paused
        } else {
            self.icon
        };
        copy_wide(&mut nid.szTip, &self.tooltip());
        unsafe {
            let _ = Shell_NotifyIconW(NIM_MODIFY, &nid);
        }
    }

    fn tooltip(&self) -> String {
        let mut lines = vec![format!("Háttérkép váltó – {}", self.config.active_mode)];
        if let Some(img) = self.current_image() {
            lines.push(image_label(&img));
        }
        if self.state.paused {
            lines.push("Szüneteltetve".into());
        } else if let Some(t) = self.state.next_change_unix {
            lines.push(format!("Következő: {}", system::local_time_label(t)));
        }
        lines.join("\n")
    }

    fn balloon(&self, title: &str, text: &str, flags: NOTIFY_ICON_INFOTIP_FLAGS) {
        let mut nid = self.notify_data();
        nid.uFlags = NIF_INFO;
        nid.dwInfoFlags = flags | NIIF_NOSOUND;
        copy_wide(&mut nid.szInfoTitle, title);
        copy_wide(&mut nid.szInfo, text);
        unsafe {
            let _ = Shell_NotifyIconW(NIM_MODIFY, &nid);
        }
    }

    /// Logs an error and shows it once (until a different error or a success happens).
    fn error(&mut self, msg: &str) {
        crate::log::write(&self.paths.log_file, msg);
        if self.last_error.as_deref() != Some(msg) {
            self.balloon("Háttérkép váltó – hiba", msg, NIIF_ERROR);
            self.last_error = Some(msg.to_string());
        }
    }

    fn build_menu(&self) -> (HMENU, Vec<String>) {
        let names: Vec<String> = self.config.modes.iter().map(|m| m.name.clone()).collect();
        let g = &self.config.general;
        let with_hotkey = |label: &str, hk: &str| match Hotkey::parse(hk) {
            Ok(h) if !hk.trim().is_empty() => HSTRING::from(format!("{label}\t{h}")),
            _ => HSTRING::from(label),
        };
        unsafe {
            let menu = CreatePopupMenu().unwrap_or_default();
            let modes = CreatePopupMenu().unwrap_or_default();
            for (i, name) in names.iter().enumerate() {
                let _ = AppendMenuW(
                    modes,
                    MF_STRING,
                    (ID_MODE_BASE + i as u32) as usize,
                    &HSTRING::from(name.as_str()),
                );
            }
            if let Some(active) = names.iter().position(|n| *n == self.config.active_mode) {
                let _ = CheckMenuRadioItem(
                    modes,
                    ID_MODE_BASE,
                    ID_MODE_BASE + names.len() as u32 - 1,
                    ID_MODE_BASE + active as u32,
                    MF_BYCOMMAND.0,
                );
            }

            let grayed = |enabled: bool| {
                if enabled {
                    MF_STRING
                } else {
                    MF_STRING | MF_GRAYED
                }
            };
            let _ = AppendMenuW(
                menu,
                MF_STRING,
                ID_NEXT as usize,
                &with_hotkey("Következő háttér", &g.hotkey_next),
            );
            let _ = AppendMenuW(
                menu,
                grayed(self.state.history.can_go_back()),
                ID_PREV as usize,
                &with_hotkey("Előző háttér", &g.hotkey_previous),
            );
            let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());
            let _ = AppendMenuW(
                menu,
                MF_POPUP,
                modes.0 as usize,
                &HSTRING::from(format!("Mód: {}", self.config.active_mode)),
            );
            let pause_flags = if self.state.paused {
                MF_STRING | MF_CHECKED
            } else {
                MF_STRING
            };
            let _ = AppendMenuW(
                menu,
                pause_flags,
                ID_PAUSE as usize,
                &with_hotkey("Szüneteltetés", &g.hotkey_pause),
            );
            let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());
            let _ = AppendMenuW(
                menu,
                grayed(self.current_image().is_some()),
                ID_REVEAL as usize,
                w!("Aktuális kép megmutatása"),
            );
            let _ = AppendMenuW(
                menu,
                MF_STRING,
                ID_OPEN_FOLDER as usize,
                w!("Mód mappájának megnyitása"),
            );
            let _ = AppendMenuW(menu, MF_STRING, ID_SETTINGS as usize, w!("Beállítások…"));
            let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());
            let _ = AppendMenuW(menu, MF_STRING, ID_EXIT as usize, w!("Kilépés"));
            let _ = SetMenuDefaultItem(menu, ID_NEXT, 0);
            (menu, names)
        }
    }

    // ---------- scheduling ----------

    fn arm_timer(&self) {
        unsafe {
            if self.state.paused {
                let _ = KillTimer(Some(self.hwnd), TIMER_ID);
                return;
            }
            let remaining_ms = self
                .state
                .next_change_unix
                .map_or(0, |t| t.saturating_sub(now_unix()) * 1000);
            let ms = remaining_ms.clamp(1000, MAX_TICK_MS);
            SetTimer(Some(self.hwnd), TIMER_ID, ms as u32, None);
        }
    }

    fn schedule_in(&mut self, secs: u64) {
        self.state.next_change_unix = Some(now_unix() + secs);
        self.arm_timer();
    }

    fn on_timer(&mut self) {
        if self.state.paused {
            self.arm_timer();
            return;
        }
        let due = self.state.next_change_unix.is_none_or(|t| now_unix() >= t);
        if !due {
            self.arm_timer();
            return;
        }
        let t = &self.config.timing;
        let postpone = (t.pause_on_battery && system::on_battery())
            || (t.pause_when_fullscreen && system::fullscreen_app_running());
        if postpone {
            self.schedule_in(self.config.timing.retry_delay_secs);
            return;
        }
        self.navigate(Nav::Auto);
    }

    fn toggle_pause(&mut self) {
        self.state.paused = !self.state.paused;
        if !self.state.paused {
            // Resume with a full interval rather than switching immediately.
            self.state.next_change_unix = Some(now_unix() + self.config.timing.interval_secs);
        }
        self.arm_timer();
        self.update_icon();
        self.save_state();
    }

    // ---------- changing the wallpaper ----------

    fn navigate(&mut self, nav: Nav) {
        let manual = !matches!(nav, Nav::Auto);
        let result = match nav {
            Nav::Previous => match self.state.history.back().cloned() {
                Some(round) => self.show(round),
                None => Ok(()),
            },
            Nav::Next => match self.state.history.forward().cloned() {
                Some(round) => self.show(round),
                None => self.pick_new(),
            },
            Nav::Auto => self.pick_new(),
        };
        match result {
            Ok(()) => self.last_error = None,
            Err(e) => self.error(&e),
        }
        if !manual
            || self.config.timing.reset_timer_on_manual_change
            || result_failed_schedule(&self.state)
        {
            self.schedule_in(self.config.timing.interval_secs);
        }
        self.update_icon();
        self.save_state();
    }

    fn pick_new(&mut self) -> Result<(), String> {
        let mode = self.config.active().clone();
        if mode.folder.as_os_str().is_empty() {
            return Err(format!("A(z) „{}” módhoz nincs mappa megadva.", mode.name));
        }
        let groups = scan_mode(&mode.folder, &self.config.selection)
            .map_err(|e| format!("A mappa nem olvasható: {} ({e})", mode.folder.display()))?;
        let display = &self.config.display;
        let count = if display.multi_monitor == MultiMonitor::PerMonitor {
            wallpaper::images_needed(display.multi_monitor, display.fit)
        } else {
            1
        };
        let mode_state = self.state.mode_mut(&mode.name);
        let mut round: Round = Vec::with_capacity(count);
        for _ in 0..count {
            match mode_state.pick(&groups, &mode, &self.config.selection, &mut self.rng) {
                Some(p) => round.push(p.image),
                None => {
                    return Err(format!(
                        "A(z) „{}” módban nincs használható kép ({}).",
                        mode.name,
                        mode.folder.display()
                    ));
                }
            }
        }
        wallpaper::apply(&round, display.fit)?;
        self.notify_changed(&round);
        self.state.history.push(round);
        Ok(())
    }

    fn show(&mut self, round: Round) -> Result<(), String> {
        wallpaper::apply(&round, self.config.display.fit)?;
        self.notify_changed(&round);
        Ok(())
    }

    fn notify_changed(&self, round: &Round) {
        if self.config.general.show_notification {
            let text: Vec<String> = round.iter().map(|p| image_label(p)).collect();
            self.balloon("Új háttérkép", &text.join("\n"), NIIF_USER);
        }
    }

    fn current_image(&self) -> Option<PathBuf> {
        self.state
            .history
            .current()
            .and_then(|r| r.first().cloned())
    }

    fn switch_mode(&mut self, name: &str) {
        if self.config.active_mode == name {
            return;
        }
        self.config.active_mode = name.to_string();
        if let Err(e) = self.config.save(&self.paths.config_file) {
            self.error(&format!("A beállítások nem menthetők: {e}"));
        }
        self.navigate(Nav::Auto);
    }

    fn save_state(&self) {
        if let Err(e) = self.state.save(&self.paths.state_file) {
            crate::log::write(&self.paths.log_file, &format!("state mentése: {e}"));
        }
    }

    // ---------- config ----------

    fn reload_config(&mut self) {
        let new = match Config::load(&self.paths.config_file) {
            Ok(Some(c)) => c,
            Ok(None) => return,
            Err(e) => {
                self.error(&format!("A beállítások nem tölthetők be: {e}"));
                return;
            }
        };
        let old = std::mem::replace(&mut self.config, new);
        self.apply_system_settings();

        let c = &self.config;
        let new_pick_needed = old.active_mode != c.active_mode
            || old.display.multi_monitor != c.display.multi_monitor;
        let display_changed = old.display != c.display;
        let interval = c.timing.interval_secs;

        if old.timing.interval_secs != interval {
            self.schedule_in(interval);
        }
        if new_pick_needed {
            self.navigate(Nav::Auto);
        } else if display_changed {
            // Only the fit changed: re-apply the current images with the new position.
            if let Some(round) = self.state.history.current().cloned() {
                if let Err(e) = self.show(round) {
                    self.error(&e);
                }
            }
        }
        self.update_icon();
    }

    /// Hotkeys and autostart, applied on start and after every config reload.
    fn apply_system_settings(&mut self) {
        let mut problems = Vec::new();
        unsafe {
            for id in [HOTKEY_NEXT, HOTKEY_PREV, HOTKEY_PAUSE] {
                let _ = UnregisterHotKey(Some(self.hwnd), id);
            }
        }
        let g = self.config.general.clone();
        for (id, text, label) in [
            (HOTKEY_NEXT, &g.hotkey_next, "következő háttér"),
            (HOTKEY_PREV, &g.hotkey_previous, "előző háttér"),
            (HOTKEY_PAUSE, &g.hotkey_pause, "szüneteltetés"),
        ] {
            if text.trim().is_empty() {
                continue;
            }
            match Hotkey::parse(text) {
                Ok(hk) => unsafe {
                    let mods = HOT_KEY_MODIFIERS(hk.modifiers | MOD_NOREPEAT);
                    if RegisterHotKey(Some(self.hwnd), id, mods, hk.vk).is_err() {
                        problems.push(format!("A(z) {hk} gyorsbillentyű ({label}) már foglalt."));
                    }
                },
                Err(e) => problems.push(format!("Hibás gyorsbillentyű ({label}): {e}")),
            }
        }
        if let Err(e) = autostart::set_enabled(g.start_with_windows) {
            problems.push(format!("Automatikus indítás: {e}"));
        }
        if !problems.is_empty() {
            self.error(&problems.join("\n"));
        }
    }
}

/// After a failed manual change there may be no schedule at all; make sure one exists.
fn result_failed_schedule(state: &AppState) -> bool {
    state.next_change_unix.is_none_or(|t| t <= now_unix())
}

/// `Group / file.png` for tooltips and notifications.
fn image_label(path: &Path) -> String {
    let file = path
        .file_name()
        .map(|f| f.to_string_lossy().into_owned())
        .unwrap_or_default();
    match path.parent().and_then(|p| p.file_name()) {
        Some(parent) => format!("{} / {file}", parent.to_string_lossy()),
        None => file,
    }
}
