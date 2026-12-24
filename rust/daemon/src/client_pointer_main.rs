//! What points each client family at a deployment's worlds (`fastrsc-client-pointers <host> <out dir>
//! <deployment.properties>...`, [`fastrsc_daemon::client_pointer_tool`]).

#![forbid(unsafe_code)]

use std::process::ExitCode;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    fastrsc_daemon::client_pointer_tool::main(&args)
}
