fn main() {
    println!("cargo:rerun-if-changed=assets/windows/dvoraq.manifest");
    println!("cargo:rerun-if-changed=assets/icons/icon_app.ico");
    println!("cargo:rerun-if-changed=assets/icons/icon_tray.ico");
    println!("cargo:rerun-if-changed=assets/icons/icon_tray_inactive.ico");

    let mut res = winres::WindowsResource::new();
    res.set_manifest_file("assets/windows/dvoraq.manifest");
    res.set_icon("assets/icons/icon_app.ico"); // ID 1 — exe/Explorer icon
    res.set_icon_with_id("assets/icons/icon_tray.ico", "2"); // ID 2 — active tray icon
    res.set_icon_with_id("assets/icons/icon_tray_inactive.ico", "3"); // ID 3 — inactive tray icon
    res.compile().expect("failed to compile Windows resources");
}
