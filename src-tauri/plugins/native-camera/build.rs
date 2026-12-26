/// Tauri mobile plugin build script: registers the Android/iOS platform sources.
const COMMANDS: &[&str] = &[
    "take_picture",
    "pick_image",
    "share_file",
    "copy_content_uri_to_cache",
];

fn main() {
    tauri_plugin::Builder::new(COMMANDS)
        .android_path("android")
        .ios_path("ios")
        .build();

    // `mobile` / `desktop` cfg aliases (the app's build.rs is not used for this crate).
    let target_os = std::env::var("CARGO_CFG_TARGET_OS").unwrap_or_default();
    let mobile = target_os == "ios" || target_os == "android";
    alias("desktop", !mobile);
    alias("mobile", mobile);
}

fn alias(name: &str, enabled: bool) {
    println!("cargo:rustc-check-cfg=cfg({name})");
    if enabled {
        println!("cargo:rustc-cfg={name}");
    }
}
