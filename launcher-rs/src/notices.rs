//! A program's third-party notices (its THIRD-PARTY.txt, tools/launcher/notices), built into it deflated: fastrsc-cli's,
//! the window's and fastrsc-bots' each by its own build script.

/// The notices `deflated` holds.
pub fn text(deflated: &[u8]) -> String {
    let bytes = miniz_oxide::inflate::decompress_to_vec(deflated).expect("the notices built in inflate");
    String::from_utf8(bytes).expect("the notices are UTF-8")
}

/// The notices `deflated` holds, on standard output (`--licenses`); a closed output ends it quietly.
pub fn print(deflated: &[u8]) {
    use std::io::Write;
    let mut o = std::io::stdout().lock();
    let _ = o.write_all(text(deflated).as_bytes()).and_then(|_| o.flush());
}

/// fastrsc-cli's own.
pub const CLI: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/THIRD-PARTY.txt.deflate"));

#[cfg(test)]
mod tests {
    #[test]
    fn the_notices_built_in_are_the_crate_s_file() {
        let file = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/THIRD-PARTY.txt")).unwrap();
        assert_eq!(super::text(super::CLI), file);
    }
}
