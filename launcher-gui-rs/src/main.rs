// No console beside the window on Windows.
#![cfg_attr(windows, windows_subsystem = "windows")]

fn main() {
    fastrsc_gui::run();
    std::process::exit(0);
}
