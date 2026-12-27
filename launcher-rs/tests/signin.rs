//! The machine's one sign-in, shared by the launcher and the bot engine (docs/self-hosted-bots.md §8.2), against a
//! stand-in website's device codes: two processes signing in at once show one code, the second taking the token the
//! first wrote; a refused token is never taken again; a forget keeps a token another process wrote since; and a watch
//! of the store sees each write.

use fastrsc_cli::signin::{self, SignInNews};
use fastrsc_cli::site::SiteApi;
use fastrsc_cli::store::{Machine, MachineStore};
use std::io::{Read, Write};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

const WAIT: Duration = Duration::from_secs(10);

/// A website whose device codes are approved once `approve` is set, each with a token of its own.
struct Site {
    url: String,
    devices: Arc<AtomicUsize>,
    approve: Arc<AtomicBool>,
}

impl Site {
    fn start() -> Site {
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://127.0.0.1:{}", l.local_addr().unwrap().port());
        let (devices, approve) = (Arc::new(AtomicUsize::new(0)), Arc::new(AtomicBool::new(false)));
        let (d, a) = (devices.clone(), approve.clone());
        std::thread::spawn(move || {
            for mut s in l.incoming().flatten() {
                let (d, a) = (d.clone(), a.clone());
                std::thread::spawn(move || {
                    let _ = s.set_read_timeout(Some(WAIT));
                    let mut head = Vec::new();
                    let mut b = [0u8; 1];
                    while !head.ends_with(b"\r\n\r\n") && s.read(&mut b).unwrap_or(0) == 1 {
                        head.push(b[0]);
                    }
                    let head = String::from_utf8_lossy(&head).to_string();
                    let length = head
                        .lines()
                        .find_map(|l| {
                            l.to_ascii_lowercase().strip_prefix("content-length:").map(|v| v.trim().to_owned())
                        })
                        .and_then(|v| v.parse::<usize>().ok())
                        .unwrap_or(0);
                    let mut body = vec![0u8; length];
                    let _ = s.read_exact(&mut body);
                    let body = String::from_utf8_lossy(&body).to_string();
                    let path = head.split(' ').nth(1).unwrap_or("").to_string();
                    let (status, reply) = match path.as_str() {
                        "/api/launcher/device" => {
                            let n = d.fetch_add(1, Ordering::SeqCst) + 1;
                            let code = format!(
                                r#"{{"deviceCode":"d{n}","userCode":"CODE-{n}","interval":1,"expiresIn":600}}"#
                            );
                            ("200 OK", code)
                        }
                        "/api/launcher/token" if a.load(Ordering::SeqCst) => {
                            let n = body
                                .split("\"deviceCode\":\"d")
                                .nth(1)
                                .and_then(|r| r.split('"').next())
                                .unwrap_or("0")
                                .to_owned();
                            ("200 OK", format!(r#"{{"token":"token-{n}","session":{{"label":"pc"}}}}"#))
                        }
                        "/api/launcher/token" => {
                            ("400 Bad Request", r#"{"error":"authorization_pending","message":"waiting"}"#.to_owned())
                        }
                        _ => ("404 Not Found", r#"{"error":"not_found","message":"no"}"#.to_owned()),
                    };
                    let _ = s.write_all(
                        format!(
                            "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{reply}",
                            reply.len()
                        )
                        .as_bytes(),
                    );
                });
            }
        });
        Site { url, devices, approve }
    }
}

fn store_in(name: &str) -> (std::path::PathBuf, MachineStore) {
    let dir = std::env::temp_dir().join(format!("fastrsc-signin-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let file = dir.join("launcher.properties");
    (dir, MachineStore::new(&file))
}

fn runtime() -> tokio::runtime::Runtime {
    tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap()
}

#[test]
fn two_processes_signing_in_at_once_show_one_code_and_the_second_takes_the_token_the_first_wrote() {
    let site = Site::start();
    let (dir, _) = store_in("two");
    let file = dir.join("launcher.properties");
    let codes = Arc::new(Mutex::new(Vec::<String>::new()));
    let rt = runtime();
    let signer = |who: &'static str| {
        let (url, file, codes) = (site.url.clone(), file.clone(), codes.clone());
        rt.spawn(async move {
            let api = SiteApi::new(&url, "1", None);
            let store = MachineStore::new(&file);
            let news = move |n: SignInNews| {
                if let SignInNews::Code(c) = n {
                    codes.lock().unwrap().push(format!("{who}: {c}"));
                }
            };
            signin::sign_in(&api, &store, who, None, &news).await
        })
    };
    let (launcher, engine) = (signer("launcher"), signer("engine"));
    let (a, b) = rt.block_on(async {
        let end = tokio::time::Instant::now() + WAIT;
        while codes.lock().unwrap().is_empty() {
            assert!(tokio::time::Instant::now() < end, "no code in {WAIT:?}");
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        // Both have tried the lock by now, and one shows its code.
        tokio::time::sleep(Duration::from_millis(600)).await;
        site.approve.store(true, Ordering::SeqCst);
        tokio::time::timeout(WAIT, async { (launcher.await.unwrap(), engine.await.unwrap()) }).await.expect("signed in")
    });
    let shown = codes.lock().unwrap().clone();
    assert_eq!(shown.len(), 1, "one code shown: {shown:?}");
    assert_eq!(site.devices.load(Ordering::SeqCst), 1, "one device code asked for");
    assert_eq!(a.token, b.token, "the one session, shared");
    assert_eq!(MachineStore::new(&file).load(&site.url).unwrap().map(|m| m.token), Some(a.token));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_refused_token_in_the_store_is_not_taken_and_one_written_since_is() {
    let site = Site::start();
    let (dir, store) = store_in("refused");
    store.save(&Machine { site: site.url.clone(), token: "old".into(), label: "pc".into() }).unwrap();
    let rt = runtime();
    let api = SiteApi::new(&site.url, "1", None);
    let none = |_: SignInNews| {};
    let m = rt.block_on(signin::sign_in(&api, &store, "engine", Some("other"), &none));
    assert_eq!(m.token, "old", "a token not refused is taken as it is");
    assert_eq!(site.devices.load(Ordering::SeqCst), 0);

    site.approve.store(true, Ordering::SeqCst);
    let m = rt.block_on(async {
        tokio::time::timeout(WAIT, signin::sign_in(&api, &store, "engine", Some("old"), &none))
            .await
            .expect("signed in")
    });
    assert_eq!(m.token, "token-1", "the refused one replaced by a new sign-in");
    assert_eq!(store.load(&site.url).unwrap().map(|m| m.token).as_deref(), Some("token-1"));

    store.forget("old").unwrap();
    assert!(store.load(&site.url).unwrap().is_some(), "a forget of the refused token keeps the one written since");
    store.forget("token-1").unwrap();
    assert!(store.load(&site.url).unwrap().is_none());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_watch_of_the_store_sees_it_written_and_removed() {
    let (dir, store) = store_in("watch");
    let rt = runtime();
    let since = store.stamp();
    assert_eq!(since, None);
    let store = Arc::new(store);
    let s = store.clone();
    let watched = rt.spawn(async move { s.watch(since).await });
    store.save(&Machine { site: "s".into(), token: "t".into(), label: "pc".into() }).unwrap();
    let now = rt.block_on(async { tokio::time::timeout(WAIT, watched).await.expect("seen").unwrap() });
    assert!(now.is_some());
    let s = store.clone();
    let watched = rt.spawn(async move { s.watch(now).await });
    store.clear().unwrap();
    let gone = rt.block_on(async { tokio::time::timeout(WAIT, watched).await.expect("seen").unwrap() });
    assert_eq!(gone, None);
    let _ = std::fs::remove_dir_all(&dir);
}
