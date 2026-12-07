fn main() {
    // The elements' debug info, which the tests' element searches read (tests/window.rs), in a debug build alone.
    let debug = std::env::var("PROFILE").as_deref() == Ok("debug");
    slint_build::compile_with_config("ui/app.slint", slint_build::CompilerConfiguration::new().with_debug_info(debug))
        .expect("ui/app.slint");
    // On Windows the program carries the icon at every size (tools/launcher/icons/FastRSC.ico): Explorer shows it, and
    // the window takes each of its title bar's and taskbar's from it at that size (window.rs).
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        println!("cargo:rerun-if-changed=windows/icon.rc");
        println!("cargo:rerun-if-changed=../tools/launcher/icons/FastRSC.ico");
        embed_resource::compile("windows/icon.rc", embed_resource::NONE).manifest_optional().expect("windows/icon.rc");
    }
}
