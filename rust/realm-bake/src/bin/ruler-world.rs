//! `ruler-world`: `RulerWorld`'s main, `ruler-world <data root> <realm conf> <out file>`.

use std::path::Path;
use std::process::ExitCode;

fn main() -> ExitCode {
    fastrsc_map_bake::console_log::install();
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.len() != 3 {
        eprintln!("RulerWorld <data root> <realm conf> <out file>");
        return ExitCode::from(1);
    }
    let out = Path::new(&args[2]);
    let result = std::path::absolute(out)
        .and_then(|a| std::fs::create_dir_all(a.parent().expect("a file's folder")))
        .and_then(|()| fastrsc_realm_bake::ruler_world::write_file(Path::new(&args[0]), &args[1], out));
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("ruler-world: {e}");
            ExitCode::from(1)
        }
    }
}
