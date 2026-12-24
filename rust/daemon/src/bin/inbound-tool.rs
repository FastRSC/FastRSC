//! `InboundTool`'s command line (InboundTool.java:24-26): prints the packets of a world's inbound log on disk.

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut out = std::io::stdout().lock();
    match fastrsc_server::host::inbound_tool::run(&args, &mut out) {
        Ok(status) => std::process::exit(status),
        Err(e) => {
            eprintln!("{e}");
            std::process::exit(1);
        }
    }
}
