//! The worlds of one process of a deployment (`fastrsc-deployment <deployment.properties>`).

#![forbid(unsafe_code)]

use std::process::ExitCode;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    fastrsc_daemon::deployment::main(&args)
}
