fn main() {
    // THIRD-PARTY.txt (tools/launcher/notices) deflated: what Settings' Licences opens and `--licenses` prints.
    println!("cargo:rerun-if-changed=THIRD-PARTY.txt");
    println!("cargo:rerun-if-changed=build.rs");
    let text = std::fs::read("THIRD-PARTY.txt").expect("THIRD-PARTY.txt");
    let out = std::path::PathBuf::from(std::env::var_os("OUT_DIR").expect("OUT_DIR")).join("THIRD-PARTY.txt.deflate");
    std::fs::write(out, miniz_oxide::deflate::compress_to_vec(&text, 10)).expect("THIRD-PARTY.txt.deflate");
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
