//! `AuditTool`'s command line (AuditTool.java:84-86): reads a world's audit log.

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut out = std::io::stdout().lock();
    match fastrsc_server::host::audit_tool::run(&args, &mut out) {
        Ok(status) => std::process::exit(status),
        Err(e) => {
            eprintln!("{e}");
            std::process::exit(1);
        }
    }
}
