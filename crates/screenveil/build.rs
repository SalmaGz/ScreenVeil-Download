//! Embeds the app icon and the Windows manifest (per-monitor DPI awareness, Windows 10/11, no admin).
//! Needs a resource compiler (rc.exe from the Windows SDK, or windres). Without one the app still
//! builds and runs; it just has a generic icon and sets DPI awareness at runtime instead.

fn main() {
    println!("cargo:rerun-if-changed=res/app.rc");
    println!("cargo:rerun-if-changed=res/ScreenVeil.ico");
    println!("cargo:rerun-if-changed=res/ScreenVeil.manifest");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        if let Err(e) = embed_resource::compile("res/app.rc", embed_resource::NONE).manifest_optional() {
            println!("cargo:warning=App icon and manifest not embedded: {e}");
        }
    }
}
