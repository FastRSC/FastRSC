//! A window's own rendering written to a PNG file, for `--shots` (the comparison workflow, launcher-gui-rs/ci).

use std::path::Path;

fn png(path: &Path, w: u32, h: u32, rgba: &[u8]) -> Result<(), String> {
    let f = std::fs::File::create(path).map_err(|e| e.to_string())?;
    let mut e = png::Encoder::new(std::io::BufWriter::new(f), w, h);
    e.set_color(png::ColorType::Rgba);
    e.set_depth(png::BitDepth::Eight);
    let mut w = e.write_header().map_err(|e| e.to_string())?;
    w.write_image_data(rgba).map_err(|e| e.to_string())
}

/// `window`'s rendering written to `<dir>/<name>.png`. Only while it shows: a snapshot of a hidden window at a scale
/// factor past 1 panics in Slint's software renderer.
pub fn shot(window: &slint::Window, dir: &Path, name: &str) {
    if !window.is_visible() {
        return;
    }
    match window.take_snapshot() {
        Ok(b) => {
            let _ = std::fs::create_dir_all(dir);
            let f = dir.join(format!("{}.png", name));
            match png(&f, b.width(), b.height(), b.as_bytes()) {
                Ok(()) => fastrsc_cli::warn(&format!("shot {}", f.display())),
                Err(m) => fastrsc_cli::warn(&format!("shot {}: {}", name, m)),
            }
        }
        Err(e) => fastrsc_cli::warn(&format!("shot {}: {}", name, e)),
    }
}
