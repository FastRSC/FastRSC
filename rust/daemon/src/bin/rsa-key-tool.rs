//! `RsaKeyTool`'s command line.

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let status = fastrsc_daemon::rsa_key_tool::run(&args, &mut std::io::stdout().lock(), &mut std::io::stderr().lock());
    std::process::exit(status);
}
