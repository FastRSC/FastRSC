//! fastrsc-bots' third-party notices, THIRD-PARTY.txt (tools/launcher/notices), deflated into the build's folder in the
//! `selfhosted` build: what `fastrsc-bots --licenses` prints.

fn main() {
    println!("cargo:rerun-if-changed=THIRD-PARTY.txt");
    println!("cargo:rerun-if-changed=build.rs");
    if std::env::var_os("CARGO_FEATURE_SELFHOSTED").is_none() {
        return;
    }
    let text = std::fs::read("THIRD-PARTY.txt").expect("THIRD-PARTY.txt");
    let out = std::path::PathBuf::from(std::env::var_os("OUT_DIR").expect("OUT_DIR")).join("THIRD-PARTY.txt.deflate");
    std::fs::write(out, miniz_oxide::deflate::compress_to_vec(&text, 10)).expect("THIRD-PARTY.txt.deflate");
}
