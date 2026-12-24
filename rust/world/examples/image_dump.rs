//! `image_dump <out dir> <data root> <upstream's server directory>` writes `<realm>.txt` for each realm of
//! [`fastrsc_world::dump::REALMS`], as the Java module's `ImageDump` does.

use std::path::Path;

use fastrsc_world::dump::{REALMS, dump};

fn main() {
    let args: Vec<String> = std::env::args().collect();
    assert_eq!(4, args.len(), "image_dump <out dir> <data root> <upstream's server directory>");
    let out_dir = Path::new(&args[1]);
    std::fs::create_dir_all(out_dir).expect("the out directory");
    for [name, root, conf] in REALMS {
        let dir = Path::new(if root == "root" { &args[2] } else { &args[3] });
        let text = dump(name, dir, conf).unwrap_or_else(|e| panic!("{name}: {e}"));
        std::fs::write(out_dir.join(format!("{name}.txt")), text).expect("the dump written");
    }
}
