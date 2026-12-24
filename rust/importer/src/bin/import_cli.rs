//! `ImportCli`'s command.

fn main() {
    std::process::exit(fastrsc_importer::import_cli::main(std::env::args().skip(1).collect()));
}
