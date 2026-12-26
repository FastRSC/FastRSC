//! `world_lives` outside the fuzzer: `cargo run --example lives_run -- <input>...` plays each input on a server
//! booted for it, `FASTRSC_SCENARIO=1` printing its steps, and says which crashed.

fn main() {
    let mut crashed = 0;
    for path in std::env::args().skip(1) {
        let data = std::fs::read(&path).expect("the input");
        let played = std::panic::catch_unwind(|| fastrsc_world_fuzz::lives::world_lives(&data));
        match played {
            Ok(()) => println!("{path}: played"),
            Err(_) => {
                println!("{path}: crashed");
                crashed += 1;
            }
        }
    }
    std::process::exit(if crashed > 0 { 1 } else { 0 });
}
