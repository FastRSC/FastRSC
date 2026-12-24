//! The crowd's clients without its seeding, for the wire proof: `crowd_replay --data-root <dir> --worlds
//! <number>=<realm>:<conf>:<port> [--players 20] [--seed 1] [--mix …] [--crowding 1.3] [--rate 2] --seconds <n>`: they
//! play for the seconds given, are stopped, and a line per world says what they did. tests/java/CrowdReplay.java is the
//! Java tool's.

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let opts = fastrsc_load::crowd::options(&args);
    let seconds: u64 = opts.get("seconds").expect("--seconds").parse().expect("seconds");
    let worlds = fastrsc_load::crowd::worlds(&opts).expect("the worlds");
    let pops = fastrsc_load::crowd::play(&opts, &worlds).expect("the populations");
    std::thread::sleep(std::time::Duration::from_secs(seconds));
    for p in &pops {
        p.stop(2_000);
    }
    fastrsc_load::crowd::print("stopped, ", &pops);
}
