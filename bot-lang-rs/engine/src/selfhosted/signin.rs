//! The engine's part of the machine's one sign-in (docs/self-hosted-bots.md §8.2): it takes the launcher's token from
//! the store, leaves the code to the launcher's window while one runs, and otherwise signs in itself (`signin`), its
//! session labelled `<system> bot engine on <host>`; then the website's world list gives each world's link.

use fastrsc_cli::places::Places;
use fastrsc_cli::running;
use fastrsc_cli::signin::{self, SignInNews};
use fastrsc_cli::site::{Me, SiteApi, SiteError};
use fastrsc_cli::store::{Machine, MachineStore};
use std::collections::HashMap;
use std::time::Duration;

/// How long a wait for the launcher's sign-in looks at the store before it checks the launcher still runs.
const LAUNCHER_WAIT: Duration = Duration::from_secs(5);

/// The machine's session, not `refused`: the store's, else the launcher's once its window signs in while it runs,
/// else this process's own sign-in.
pub async fn session(
    api: &SiteApi,
    store: &MachineStore,
    places: &Places,
    refused: Option<&str>,
    news: &(dyn Fn(SignInNews) + Send + Sync),
) -> Machine {
    loop {
        let stamp = store.stamp();
        if let Ok(Some(m)) = store.load(&api.site) {
            if Some(m.token.as_str()) != refused {
                return m;
            }
        }
        if running::find(places, running::TUNNEL).is_none() {
            return signin::sign_in(api, store, &fastrsc_cli::label::engine(), refused, news).await;
        }
        let _ = tokio::time::timeout(LAUNCHER_WAIT, store.watch(stamp)).await;
    }
}

/// Signed in, and the website's word on the session: its user and the worlds' links. A session the website turns away
/// is forgotten (`MachineStore::forget`) and replaced.
pub async fn signed_in(
    api: &SiteApi,
    store: &MachineStore,
    places: &Places,
    news: &(dyn Fn(SignInNews) + Send + Sync),
) -> Result<(Machine, Me), String> {
    let mut refused: Option<String> = None;
    loop {
        let m = session(api, store, places, refused.as_deref(), news).await;
        match api.me(&m.token).await {
            Ok(me) => return Ok((m, me)),
            Err(SiteError::Failed { status: 401, .. }) => {
                store.forget(&m.token)?;
                refused = Some(m.token);
            }
            Err(e) => return Err(format!("the website: {e}")),
        }
    }
}

/// Each world's link, by its realm and number.
pub fn links(me: &Me) -> HashMap<(String, u16), String> {
    me.worlds.iter().filter_map(|w| Some(((w.realm.clone(), u16::try_from(w.world).ok()?), w.link.clone()))).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::{Arc, Mutex};

    const WAIT: Duration = Duration::from_secs(10);

    /// A website whose session `old` is turned away, whose device codes are approved at once, and whose world list has
    /// Kimchi's world 1 and 2 on their links. The labels the device codes asked for go to `labels`.
    fn site(devices: Arc<AtomicUsize>, labels: Arc<Mutex<Vec<String>>>) -> String {
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://127.0.0.1:{}", l.local_addr().unwrap().port());
        std::thread::spawn(move || {
            for mut s in l.incoming().flatten() {
                let (devices, labels) = (devices.clone(), labels.clone());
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
                    let old = head.lines().any(|l| l.eq_ignore_ascii_case("authorization: Bearer old"));
                    let (status, reply) = match path.as_str() {
                        "/api/launcher/device" => {
                            devices.fetch_add(1, Ordering::SeqCst);
                            let label = body.split("\"label\":\"").nth(1).and_then(|r| r.split('"').next());
                            labels.lock().unwrap().push(label.unwrap_or("").to_owned());
                            ("200 OK", r#"{"deviceCode":"d","userCode":"CODE","interval":1,"expiresIn":600}"#.to_owned())
                        }
                        "/api/launcher/token" => ("200 OK", r#"{"token":"new","session":{"label":"engine"}}"#.to_owned()),
                        "/api/launcher/me" if old => {
                            ("401 Unauthorized", r#"{"error":"unauthorized","message":"signed out"}"#.to_owned())
                        }
                        "/api/launcher/me" => (
                            "200 OK",
                            r#"{"user":{"label":"wren","name":"Wren"},"session":{"id":1,"kind":"launcher","label":"engine"},"characters":[],"worlds":[{"world":1,"realm":"kimchi","players":3,"full":false,"link":"tcp://a:1"},{"world":2,"realm":"kimchi","players":0,"full":false,"link":"tcp://b:2"}]}"#.to_owned(),
                        ),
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
        url
    }

    #[test]
    fn a_session_the_website_turns_away_is_forgotten_and_the_engine_signs_in_itself_and_reads_the_worlds_links() {
        let (devices, labels) = (Arc::new(AtomicUsize::new(0)), Arc::new(Mutex::new(Vec::new())));
        let url = site(devices.clone(), labels.clone());
        let home = std::env::temp_dir().join(format!("fastrsc-engine-signin-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&home);
        let places = Places::current(Some(&home));
        let store = MachineStore::new(&places.machine_file());
        store.save(&Machine { site: url.clone(), token: "old".into(), label: "pc".into() }).unwrap();
        let api = SiteApi::new(&url, "1", None);
        let codes = Mutex::new(Vec::new());
        let news = |n: SignInNews| {
            if let SignInNews::Code(c) = n {
                codes.lock().unwrap().push(c.to_owned());
            }
        };
        let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
        let (m, me) = rt
            .block_on(async { tokio::time::timeout(WAIT, signed_in(&api, &store, &places, &news)).await })
            .expect("signed in in time")
            .expect("signed in");
        assert_eq!(m.token, "new");
        assert_eq!(*codes.lock().unwrap(), ["CODE"], "its code told");
        assert_eq!(devices.load(Ordering::SeqCst), 1);
        let labels = labels.lock().unwrap().clone();
        assert_eq!(labels, [fastrsc_cli::label::engine()]);
        assert!(labels[0].contains(" bot engine"), "{labels:?}");
        assert_eq!(store.load(&url).unwrap().map(|m| m.token).as_deref(), Some("new"), "written for the launcher");
        assert_eq!(me.user, "Wren");
        let links = links(&me);
        assert_eq!(links.len(), 2);
        assert_eq!(links[&("kimchi".to_owned(), 2)], "tcp://b:2");
        let _ = std::fs::remove_dir_all(&home);
    }
}
