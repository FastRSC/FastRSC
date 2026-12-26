//! The seeds of `world_lives`: `cargo run --example lives_seeds -- <dir> <count>` writes the scenarios of the seeds
//! 1 to count, each a file named by its seed.

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let dir = std::path::Path::new(args.get(1).expect("a directory"));
    let count: i64 = args.get(2).expect("a count").parse().expect("a number");
    std::fs::create_dir_all(dir).expect("the directory");
    for seed in 1..=count {
        let data = fastrsc_world_fuzz::lives::scenario(seed);
        std::fs::write(dir.join(format!("seed-{seed:04}")), data).expect("the seed written");
    }
}
