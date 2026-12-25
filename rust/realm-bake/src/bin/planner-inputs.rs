//! `planner-inputs`: `PlannerInputs`'s main.

use std::process::ExitCode;

fn main() -> ExitCode {
    fastrsc_map_bake::console_log::install();
    let args: Vec<String> = std::env::args().skip(1).collect();
    ExitCode::from(fastrsc_realm_bake::planner_inputs::main(&args))
}
