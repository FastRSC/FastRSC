//! The game process as a test of the website gives it (`fastrsc-map-endpoint`, [`fastrsc_daemon::map_endpoints`]).

#![forbid(unsafe_code)]

use std::process::ExitCode;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    fastrsc_daemon::map_endpoints::main(&args)
}
