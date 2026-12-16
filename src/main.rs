// No console window for the tray app.
#![cfg_attr(windows, windows_subsystem = "windows")]

#[cfg(windows)]
fn main() {
    use wallpaper_changer::win::{ipc, system, tray};

    const USAGE: &str = "Háttérkép váltó\n\n\
        Paraméterek nélkül: elindul a tálcán.\n\
        --settings   beállítások ablak\n\
        --next       következő háttér\n\
        --prev       előző háttér\n\
        --pause      szüneteltetés be/ki\n\
        --reload     beállítások újratöltése\n\
        --exit       kilépés";

    // There is no console, so make sure a crash leaves a trace in the log file.
    let log_file = wallpaper_changer::paths::Paths::resolve().log_file;
    std::panic::set_hook(Box::new(move |info| {
        wallpaper_changer::log::write(&log_file, &format!("PANIC: {info}"));
    }));

    let arg = std::env::args().nth(1);
    let send = |cmd: ipc::Command| {
        if !ipc::send(cmd) {
            system::message_box("A Háttérkép váltó nem fut.", true);
        }
    };
    match arg.as_deref() {
        None => {
            if let Err(e) = tray::run() {
                system::message_box(&format!("Nem sikerült elindulni: {e}"), true);
            }
        }
        Some("--settings") => {
            if let Err(e) = wallpaper_changer::win::settings::run() {
                system::message_box(&format!("A beállítások ablak nem nyitható meg: {e}"), true);
            }
        }
        Some("--next") => send(ipc::Command::Next),
        Some("--prev") => send(ipc::Command::Previous),
        Some("--pause") => send(ipc::Command::TogglePause),
        Some("--reload") => send(ipc::Command::ReloadConfig),
        Some("--exit") => {
            ipc::send(ipc::Command::Exit);
        }
        Some(_) => system::message_box(USAGE, false),
    }
}

#[cfg(not(windows))]
fn main() {
    eprintln!("This application only runs on Windows.");
    std::process::exit(1);
}
