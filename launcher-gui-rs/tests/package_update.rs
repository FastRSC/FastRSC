//! A folder of the user's own updated as a whole at the start: the release's tar.gz downloaded from a loopback stand-in,
//! checked, unpacked beside the program, its files swapped in place, and the new program started with the old one's
//! arguments and the splash it goes on from; a file the release did not sign refused before anything is replaced.
#![cfg(target_os = "linux")]

use fastrsc_gui::clients::Event;
use fastrsc_gui::package_update::{self, Updated};
use std::io::{Read, Write};
use std::net::TcpListener;
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

fn serve(bytes: Vec<u8>) -> String {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://127.0.0.1:{}/", l.local_addr().unwrap().port());
    std::thread::spawn(move || {
        for mut s in l.incoming().flatten() {
            let mut b = [0u8; 4096];
            let _ = s.read(&mut b);
            let _ = s.write_all(
                format!("HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", bytes.len()).as_bytes(),
            );
            let _ = s.write_all(&bytes);
        }
    });
    url
}

fn tar_gz(files: &[(&str, &str, u32)]) -> Vec<u8> {
    let gz = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
    let mut t = tar::Builder::new(gz);
    for (name, body, mode) in files {
        let mut h = tar::Header::new_gnu();
        h.set_size(body.len() as u64);
        h.set_mode(*mode);
        h.set_cksum();
        t.append_data(&mut h, name, body.as_bytes()).unwrap();
    }
    t.into_inner().unwrap().finish().unwrap()
}

fn release(bytes: &[u8], sha: Option<&str>) -> fastrsc_cli::release::Release {
    use sha2::Digest;
    let sha = sha.map(str::to_string).unwrap_or_else(|| fastrsc_cli::release::hex(&sha2::Sha256::digest(bytes)));
    let z = "0".repeat(64);
    let j = format!(
        r#"{{"format":1,"serial":2,"tag":"v0.2.0","launcher":{{"version":"0.2.0","asset":"fastrsc-launcher.jar","os":"any","arch":"any","sha256":"{z}","size":1,"natives":[],"packages":[{{"kind":"folder","os":"linux","arch":"{arch}","asset":"fastrsc-launcher-linux-{arch}.tar.gz","sha256":"{sha}","size":{size}}}]}},"runtimes":[],"clients":[]}}"#,
        z = z,
        sha = sha,
        size = bytes.len(),
        arch = fastrsc_cli::platform::arch()
    );
    fastrsc_cli::release::parse(&fastrsc_cli::json::object(&j).unwrap()).unwrap()
}

fn until(p: &Path) -> String {
    let end = Instant::now() + Duration::from_secs(10);
    while Instant::now() < end {
        if let Ok(s) = std::fs::read_to_string(p) {
            if s.ends_with('\n') {
                return s;
            }
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    panic!("nothing in {}", p.display());
}

#[test]
fn a_folder_s_programs_are_swapped_for_the_release_s_and_the_new_one_started() {
    let d = std::env::temp_dir().join(format!("fastrsc-gui-update-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    let root = d.join("fastrsc-launcher");
    std::fs::create_dir_all(&root).unwrap();
    let program = root.join("FastRSC");
    std::fs::write(&program, "old").unwrap();
    std::fs::write(root.join("fastrsc-cli"), "old cli").unwrap();
    let said = d.join("said.txt");
    let script = format!(
        "#!/bin/sh\necho \"$* $FASTRSC_LAUNCHER_SPLASH $FASTRSC_LAUNCHER_SUCCEEDS\" > {}\n",
        said.display()
    );
    let bytes = tar_gz(&[("fastrsc-launcher/FastRSC", &script, 0o755), ("fastrsc-launcher/fastrsc-cli", "new cli", 0o755)]);
    let places = fastrsc_cli::places::Places::current(Some(&d));

    // A file the release did not sign: nothing replaced.
    let url = serve(bytes.clone());
    let api = fastrsc_cli::site::SiteApi::new("http://127.0.0.1:9", &url, None);
    let events = |_: Event| {};
    let none = || Vec::new();
    let r = package_update::update(&api, &release(&bytes, Some(&"1".repeat(64))), "0.2.0", &places, &program, &[], &none, &events);
    assert!(r.as_ref().err().is_some_and(|m| m.starts_with("The launcher 0.2.0 could not be installed: ")), "{:?}", r.err());
    assert_eq!(std::fs::read_to_string(&program).unwrap(), "old");

    let seen = Arc::new(Mutex::new(Vec::new()));
    let s = seen.clone();
    let events = move |e: Event| s.lock().unwrap().push(e);
    let env = || vec![("FASTRSC_LAUNCHER_SPLASH".to_string(), "/x/.splash".to_string())];
    let args = vec!["--home".to_string(), "/h".to_string()];
    let r = package_update::update(&api, &release(&bytes, None), "0.2.0", &places, &program, &args, &env, &events);
    assert!(matches!(r, Ok(Updated::HandedOver)), "{:?}", r.err());
    assert_eq!(std::fs::read_to_string(root.join("fastrsc-cli")).unwrap(), "new cli");
    assert_eq!(until(&said).trim(), format!("--home /h /x/.splash {}", std::process::id()));
    let e = seen.lock().unwrap().clone();
    assert_eq!(e.first(), Some(&Event::Began("Updating to 0.2.0…".into())));
    assert_eq!(e.last(), Some(&Event::Ended));
    assert!(e.iter().any(|x| matches!(x, Event::At(f) if *f > 0.99)));
    let left: Vec<_> = std::fs::read_dir(&root).unwrap().flatten().map(|e| e.file_name()).collect();
    assert_eq!(left.len(), 2, "nothing left beside the programs: {:?}", left);
    std::fs::remove_dir_all(&d).unwrap();
}
