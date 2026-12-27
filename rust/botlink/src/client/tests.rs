//! A link against a stand-in world JVM's bot transport on loopback.

use super::link::{BotLink, OpenRequest, Options};
use crate::wire::{self, In, Out};
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;

const WAIT: Duration = Duration::from_secs(10);
/// The link's opens in flight, as the stand-in's WELCOME grants them.
const IN_FLIGHT: u64 = 2;
const FULL_WORLD: i32 = 1;
const OPEN_WORLD: i32 = 2;

/// A world JVM of worlds 1 and 2: each OPEN of world 1 held as a full world's (HELD, its OPENED never coming), each of
/// world 2 answered OK.
async fn stand_in() -> u16 {
    let l = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = l.local_addr().unwrap().port();
    tokio::spawn(async move {
        let (mut s, _) = l.accept().await.unwrap();
        let mut pre = [0u8; 5];
        s.read_exact(&mut pre).await.unwrap();
        let mut reader = wire::Reader::new(wire::MAX_FRAME);
        let mut buf = vec![0u8; 65536];
        loop {
            let n = match s.read(&mut buf).await {
                Ok(0) | Err(_) => return,
                Ok(n) => n,
            };
            let mut out = Vec::new();
            reader
                .feed(&buf[..n], &mut |f, _| {
                    let mut i = In::new(&f.payload);
                    match f.kind() {
                        wire::HELLO => out.extend(
                            Out::new()
                                .uv(2)
                                .uv(0)
                                .str("Test")
                                .uv(2)
                                .uv(FULL_WORLD as u64)
                                .uv(OPEN_WORLD as u64)
                                .uv(256)
                                .uv(wire::MAX_FRAME as u64)
                                .uv(IN_FLIGHT)
                                .uv(15)
                                .uv(30)
                                .bytes(&[])
                                .control(wire::WELCOME),
                        ),
                        wire::OPEN => {
                            let id = i.uv()?;
                            let world = i.uv_int(i32::MAX)?;
                            if world == FULL_WORLD {
                                out.extend(Out::new().uv(id).control(wire::HELD));
                            } else {
                                out.extend(Out::new().uv(id).u8(wire::OK).u8(0x40).uv(0).control(wire::OPENED));
                            }
                        }
                        _ => {}
                    }
                    Ok(())
                })
                .unwrap();
            out.extend(Out::new().uv(1).control(wire::BATCH));
            if s.write_all(&out).await.is_err() {
                return;
            }
        }
    });
    port
}

fn request(world: i32, name: &str) -> OpenRequest {
    OpenRequest { world, version: 20001, username: name.into(), uid: 0, limits: vec![0, 0xFF], reattach_only: false }
}

#[test]
fn opens_held_by_a_full_world_leave_the_links_opens_in_flight_to_the_others() {
    let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
    rt.block_on(async {
        let port = stand_in().await;
        let link = BotLink::connect(&format!("tcp://127.0.0.1:{port}"), "session", Options::defaults("test"))
            .await
            .expect("the link");
        // More held than the link may have in flight: each waits for its OPENED.
        for k in 0..IN_FLIGHT + 3 {
            let (link, r) = (link.clone(), request(FULL_WORLD, &format!("held{k}")));
            tokio::spawn(async move {
                let _ = link.open(&r, None).await;
            });
        }
        tokio::time::sleep(Duration::from_millis(200)).await;
        let c = tokio::time::timeout(WAIT, link.open(&request(OPEN_WORLD, "other"), None))
            .await
            .expect("an open of another world goes while the held ones wait")
            .expect("its OPENED OK");
        assert_eq!(c.world(), OPEN_WORLD);
        assert_eq!(link.load(), IN_FLIGHT as usize + 4, "the held opens keep their channel ids");
    });
}
