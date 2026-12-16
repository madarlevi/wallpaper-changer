const DELAY_LOADED: &[&str] = &["opengl32.dll"];

fn main() {
    println!("cargo:rerun-if-changed=assets/icon.ico");
    println!("cargo:rerun-if-changed=assets/icon-paused.ico");
    println!("cargo:rerun-if-changed=assets/app.manifest");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    // The GUI libraries are only needed by the settings window. Delay-loading them keeps them
    // (and overlay tools that hook every OpenGL process, e.g. RivaTuner) out of the tray process.
    if std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc") {
        for dll in DELAY_LOADED {
            println!("cargo:rustc-link-arg-bins=/DELAYLOAD:{dll}");
        }
        println!("cargo:rustc-link-arg-bins=delayimp.lib");
    }
    let mut res = winresource::WindowsResource::new();
    // Resource IDs 1 and 2 are loaded by the tray (see src/win/tray.rs).
    res.set_icon_with_id("assets/icon.ico", "1");
    res.set_icon_with_id("assets/icon-paused.ico", "2");
    res.set("FileDescription", "Wallpaper Changer");
    res.set("ProductName", "Wallpaper Changer");
    res.set_manifest_file("assets/app.manifest");
    res.compile().expect("failed to compile Windows resources");
}
