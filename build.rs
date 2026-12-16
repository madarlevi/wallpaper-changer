fn main() {
    println!("cargo:rerun-if-changed=assets/icon.ico");
    println!("cargo:rerun-if-changed=assets/icon-paused.ico");
    println!("cargo:rerun-if-changed=assets/app.manifest");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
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
