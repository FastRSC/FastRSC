//! `CrashTool`'s command line (CrashTool.java:18-20): lists and shows a world's crash reports.

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut out = std::io::stdout().lock();
    match fastrsc_server::host::crash_tool::run(&args, &mut out) {
        Ok(status) => std::process::exit(status),
        Err(e) => {
            eprintln!("{e}");
            std::process::exit(1);
        }
    }
}
