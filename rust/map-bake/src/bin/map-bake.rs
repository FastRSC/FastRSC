//! `map-bake`: `MapBakeMain`, a world's map baked into a bake directory.

use std::process::ExitCode;

use fastrsc_map_bake::main_args::{Args, USAGE};
use fastrsc_map_bake::world_bake;

fn main() -> ExitCode {
    fastrsc_map_bake::console_log::install();
    let args = match Args::parse(std::env::args().skip(1)) {
        Ok(a) => a,
        Err(e) => {
            eprintln!("map-bake: {e}");
            eprintln!("{USAGE}");
            return ExitCode::from(2);
        }
    };
    let result = args.inputs().and_then(|inputs| match (&args.out, &args.site) {
        (Some(out), _) => world_bake::bake(&inputs, out, args.force, &mut |line| println!("{line}")).map(|_| ()),
        (None, Some(site)) => world_bake::bake_site(&inputs, site, None, &mut |line| println!("{line}")),
        (None, None) => unreachable!("Args::parse names one of --out or --site"),
    });
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("map-bake: the bake failed");
            eprintln!("{e}");
            ExitCode::from(1)
        }
    }
}
