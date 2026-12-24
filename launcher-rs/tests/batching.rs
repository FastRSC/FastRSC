//! A link's batching end to end against a stand-in world JVM of two worlds ticking on their grids: every channel's bytes
//! reach the world whole and in order, a CLOSE after its channel's last bytes, the frames of many writes sent together,
//! and none later than the tick it would have reached sent at once.

use fastrsc_cli::botlink::link::{Batching, BotLink, OpenRequest, Options, Receiver};
use fastrsc_cli::botlink::wire::{self, In, Out};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;
use tokio::sync::mpsc;

const PERIOD: Duration = Duration::from_millis(60);
/// How long into a tick its batch is flushed.
const UPDATE: Duration = Duration::from_millis(3);
const WORLDS: [i32; 2] = [1, 2];
const PER_WORLD: usize = 8;

#[derive(Default)]
struct Seen {
    /// Each channel's bytes as they came, then "CLOSE" once its CLOSE did.
    streams: HashMap<i32, Vec<u8>>,
    closed_after: HashMap<i32, usize>,
    world_of: HashMap<i32, i32>,
    /// Each DATA frame: its channel, the bytes before it in its channel, when it came.
    arrivals: Vec<(i32, usize, Instant)>,
    client_batches: usize,
    /// The client's batches that asked for an ACK.
    acks: usize,
    /// Each world's tick starts.
    starts: HashMap<i32, Vec<Instant>>,
}

/// A world JVM on loopback: WELCOME, every OPEN answered OK, and each world's tick on its own grid, each a DATA frame to
/// every channel of the world then a BATCH, `UPDATE` after the tick starts.
async fn world(seen: Arc<Mutex<Seen>>) -> u16 {
    let l = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = l.local_addr().unwrap().port();
    tokio::spawn(async move {
        let (s, _) = l.accept().await.unwrap();
        let (mut r, mut w) = s.into_split();
        let (tx, mut rx) = mpsc::unbounded_channel::<Vec<u8>>();
        tokio::spawn(async move {
            while let Some(b) = rx.recv().await {
                if w.write_all(&b).await.is_err() {
                    return;
                }
            }
        });
        let t0 = Instant::now();
        for (slot, &world) in WORLDS.iter().enumerate() {
            let (seen, tx) = (seen.clone(), tx.clone());
            tokio::spawn(async move {
                let mut k = 1u32;
                loop {
                    let start = t0 + PERIOD * k + PERIOD * slot as u32 / 2;
                    tokio::time::sleep_until(start.into()).await;
                    let mut b = Vec::new();
                    {
                        let mut s = seen.lock().unwrap();
                        s.starts.entry(world).or_default().push(start);
                        let mut ids: Vec<i32> =
                            s.world_of.iter().filter(|(_, w)| **w == world).map(|(c, _)| *c).collect();
                        ids.sort();
                        for c in ids {
                            if !s.closed_after.contains_key(&c) {
                                b.extend_from_slice(&wire::frame(wire::data_head(c), &[k as u8; 40]));
                            }
                        }
                    }
                    tokio::time::sleep_until((start + UPDATE).into()).await;
                    b.extend_from_slice(&Out::new().uv(k as u64).control(wire::BATCH));
                    if tx.send(b).is_err() {
                        return;
                    }
                    k += 1;
                }
            });
        }
        let mut pre = [0u8; 5];
        r.read_exact(&mut pre).await.unwrap();
        let mut reader = wire::Reader::new(wire::MAX_FRAME);
        let mut buf = vec![0u8; 65536];
        loop {
            let n = match r.read(&mut buf).await {
                Ok(0) | Err(_) => return,
                Ok(n) => n,
            };
            let now = Instant::now();
            reader
                .feed(&buf[..n], &mut |f, _| {
                    let mut s = seen.lock().unwrap();
                    if f.data() {
                        let before = s.streams.get(&f.channel()).map(|v| v.len()).unwrap_or(0);
                        s.arrivals.push((f.channel(), before, now));
                        s.streams.entry(f.channel()).or_default().extend_from_slice(&f.payload);
                        return Ok(());
                    }
                    let mut i = In::new(&f.payload);
                    match f.kind() {
                        wire::HELLO => {
                            let w = Out::new()
                                .uv(2)
                                .uv(0)
                                .str("Kimchi")
                                .uv(WORLDS.len() as u64)
                                .uv(1)
                                .uv(2)
                                .uv(64)
                                .uv(wire::MAX_FRAME as u64)
                                .uv(32)
                                .uv(15)
                                .uv(30)
                                .bytes(&[])
                                .control(wire::WELCOME);
                            let _ = tx.send(w);
                        }
                        wire::OPEN => {
                            let id = i.uv_int(i32::MAX)?;
                            let world = i.uv_int(i32::MAX)?;
                            s.world_of.insert(id, world);
                            let _ = tx.send(Out::new().uv(id as u64).u8(0).u8(0).uv(0).control(wire::OPENED));
                        }
                        wire::CLOSE => {
                            let id = i.uv_int(i32::MAX)?;
                            let at = s.streams.get(&id).map(|v| v.len()).unwrap_or(0);
                            s.closed_after.insert(id, at);
                            let _ = tx.send(Out::new().uv(id as u64).u8(wire::ANSWER).control(wire::CLOSED));
                        }
                        wire::BATCH => {
                            s.client_batches += 1;
                            let seq = i.uv()?;
                            if i.remaining() > 0 && i.uv()? & wire::ACK_WANTED != 0 {
                                s.acks += 1;
                                let _ = tx.send(Out::new().uv(seq).control(wire::ACK));
                            }
                        }
                        wire::PING => {
                            let _ = tx.send(Out::new().uv(i.uv()?).control(wire::PONG));
                        }
                        _ => {}
                    }
                    Ok(())
                })
                .unwrap();
        }
    });
    port
}

#[tokio::test]
async fn held_frames_reach_the_world_whole_in_order_and_before_the_tick_they_would_have_made() {
    let seen = Arc::new(Mutex::new(Seen::default()));
    let port = world(seen.clone()).await;
    let mut o = Options::defaults("batching-test");
    o.batching = Batching::Predicted;
    o.tick = Some(PERIOD);
    let link = BotLink::connect(&format!("tcp://127.0.0.1:{}", port), "session", o).await.unwrap();
    // Each channel answers its world's batches, as a bot does, and writes at random besides, as a player clicks.
    let (batch_tx, _) = tokio::sync::broadcast::channel::<i32>(64);
    let mut channels = Vec::new();
    for (n, &world) in WORLDS.iter().flat_map(|w| std::iter::repeat_n(w, PER_WORLD)).enumerate() {
        let tx = batch_tx.clone();
        let receiver: Receiver = Arc::new(move |_b: &[u8]| {
            let _ = tx.send(world);
            Ok(())
        });
        let r = OpenRequest {
            world,
            version: 235,
            username: format!("Bot{}", n),
            uid: 0,
            limits: Vec::new(),
            reattach_only: false,
        };
        channels.push(link.open(&r, Some(receiver)).await.unwrap());
    }
    let sent: Arc<Mutex<HashMap<i32, (Vec<u8>, Vec<(usize, Instant)>)>>> = Arc::default();
    let until = Instant::now() + Duration::from_millis(2500);
    let mut tasks = Vec::new();
    for (n, c) in channels.iter().enumerate() {
        let (c, sent) = (c.clone(), sent.clone());
        let mut batches = batch_tx.subscribe();
        tasks.push(tokio::spawn(async move {
            let mut seq = 0u32;
            let mut rng = 0x9e3779b97f4a7c15u64 ^ (n as u64 * 0x1234567);
            while Instant::now() < until {
                rng = rng.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
                let wait = Duration::from_millis((rng >> 33) % 90);
                tokio::select! {
                    w = batches.recv() => {
                        if w.ok() != Some(c.world()) || (rng >> 20) % 3 != 0 {
                            continue;
                        }
                    }
                    _ = tokio::time::sleep(wait) => {}
                }
                let b: Vec<u8> = (0..((rng >> 40) % 30 + 1) as usize).map(|i| (seq as usize + i) as u8).collect();
                {
                    let mut s = sent.lock().unwrap();
                    let e = s.entry(c.id()).or_default();
                    e.1.push((e.0.len(), Instant::now()));
                    e.0.extend_from_slice(&b);
                }
                c.send(&b).unwrap();
                seq += 1;
            }
        }));
    }
    for t in tasks {
        t.await.unwrap();
    }
    for c in channels.iter().step_by(2) {
        c.close();
    }
    tokio::time::sleep(PERIOD * 3).await;
    link.close().await;
    tokio::time::sleep(Duration::from_millis(100)).await;

    let s = seen.lock().unwrap();
    let sent = sent.lock().unwrap();
    let mut writes = 0;
    let mut late = Vec::new();
    for c in &channels {
        let (bytes, at) = &sent[&c.id()];
        writes += at.len();
        assert_eq!(s.streams.get(&c.id()), Some(bytes), "channel {}: every byte, in order", c.id());
        if c.id() % 2 == 0 {
            assert_eq!(s.closed_after.get(&c.id()), Some(&bytes.len()), "channel {}: CLOSE after its bytes", c.id());
        }
        // Each write's tick: the first start of its world after it was written, against the one its first byte reached.
        let starts = &s.starts[&c.world()];
        for (offset, written) in at {
            let came = s.arrivals.iter().rev().find(|(ch, before, _)| *ch == c.id() && before <= offset).unwrap().2;
            let would = starts.iter().position(|t| *t > *written + Duration::from_millis(1));
            let made = starts.iter().position(|t| *t >= came);
            if would.is_some() && made > would {
                late.push((c.id(), *offset));
            }
        }
    }
    assert!(writes > 300, "{} writes", writes);
    assert!(s.client_batches * 3 < writes, "{} batches for {} writes", s.client_batches, writes);
    assert!(s.acks > 10 && s.acks < s.client_batches, "{} of {} batches asked for an ACK", s.acks, s.client_batches);
    assert!(
        late.len() * 200 <= writes,
        "{} of {} writes a tick later than sent at once: {:?}",
        late.len(),
        writes,
        late
    );
}
