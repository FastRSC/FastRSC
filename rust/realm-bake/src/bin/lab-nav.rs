//! `lab-nav`: `LabNav`'s main.

use std::process::ExitCode;

fn main() -> ExitCode {
    fastrsc_map_bake::console_log::install();
    let args: Vec<String> = std::env::args().skip(1).collect();
    match fastrsc_realm_bake::lab_nav::run(&args) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("lab-nav: {e}");
            ExitCode::from(1)
        }
    }
}
