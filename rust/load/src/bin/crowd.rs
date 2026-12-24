fn main() {
    let args = fastrsc_load::props::take(std::env::args().skip(1).collect());
    if let Err(e) = fastrsc_load::crowd::main(&args) {
        eprintln!("{e}");
        std::process::exit(1);
    }
}
