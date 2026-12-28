//! THIRD-PARTY.txt (tools/launcher/notices) deflated into the build's folder: what `fastrsc-cli --licenses` prints.

fn main() {
    println!("cargo:rerun-if-changed=THIRD-PARTY.txt");
    let text = std::fs::read("THIRD-PARTY.txt").expect("THIRD-PARTY.txt");
    let out = std::path::PathBuf::from(std::env::var_os("OUT_DIR").expect("OUT_DIR")).join("THIRD-PARTY.txt.deflate");
    std::fs::write(out, miniz_oxide::deflate::compress_to_vec(&text, 10)).expect("THIRD-PARTY.txt.deflate");
}
