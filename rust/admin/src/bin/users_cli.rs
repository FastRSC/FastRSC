//! `UsersCli.main`: `fastrsc-users <config.properties> <command> …`, the operator's user tools
//! ([`fastrsc_admin::users_cli`]).

use std::process::ExitCode;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let code = fastrsc_admin::users_cli::run(&args, &mut std::io::stdout(), &mut std::io::stderr());
    ExitCode::from(code as u8)
}
