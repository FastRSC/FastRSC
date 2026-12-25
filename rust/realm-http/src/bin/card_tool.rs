//! `fastrsc-card-tool`: the realm cards by hand (`CardTool`).

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if let Err(e) = fastrsc_realm_http::card3d::card_tool::main(&args) {
        eprintln!("{e}");
        std::process::exit(1);
    }
}
