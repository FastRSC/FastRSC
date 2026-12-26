fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if let Err(e) = fastrsc_load::stress::main(&args) {
        eprintln!("{e}");
        std::process::exit(1);
    }
}
