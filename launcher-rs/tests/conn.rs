//! A connection's writes: in order, closed after them, and a client that reads nothing let go past 4 MiB waiting (U7)
//! or, its channel ended by the world, 2.5 s on.

use fastrsc_cli::tunnel::conn::{self, Conn, MAX_QUEUED};
use std::sync::{Arc, Mutex};
use tokio::io::AsyncReadExt;
use tokio::net::{TcpListener, TcpStream};

async fn pair() -> (TcpStream, TcpStream) {
    let l = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let c = TcpStream::connect(l.local_addr().unwrap()).await.unwrap();
    let (s, _) = l.accept().await.unwrap();
    (s, c)
}

#[tokio::test]
async fn writes_go_in_order_and_the_close_waits_for_them() {
    let (server, mut client) = pair().await;
    let lines = Arc::new(Mutex::new(Vec::<String>::new()));
    let l = lines.clone();
    let c = Arc::new(Conn::new(1, 1, "127.0.0.1".into(), Arc::new(move |s: &str| l.lock().unwrap().push(s.into()))));
    let task = tokio::spawn(conn::run(server, c.clone(), |_| true, || {}));
    let mut want = Vec::new();
    for i in 0..2000u32 {
        let b: Vec<u8> = (0..(i % 300 + 1)).map(|x| (x + i) as u8).collect();
        want.extend_from_slice(&b);
        c.write(b);
    }
    c.close_after_writes();
    let mut got = Vec::new();
    client.read_to_end(&mut got).await.unwrap();
    task.await.unwrap();
    assert_eq!(got, want);
    assert!(lines.lock().unwrap().is_empty());
}

#[tokio::test]
async fn a_client_that_reads_nothing_is_let_go_past_four_mib_waiting() {
    let (server, client) = pair().await;
    let lines = Arc::new(Mutex::new(Vec::<String>::new()));
    let l = lines.clone();
    let c = Arc::new(Conn::new(7, 9, "127.0.0.1".into(), Arc::new(move |s: &str| l.lock().unwrap().push(s.into()))));
    c.named("Wren");
    let task = tokio::spawn(conn::run(server, c.clone(), |_| true, || {}));
    let chunk = vec![7u8; 64 * 1024];
    let mut sent = 0u64;
    while !c.closing() && sent < 64 * MAX_QUEUED {
        c.write(chunk.clone());
        sent += chunk.len() as u64;
        tokio::task::yield_now().await;
    }
    task.await.unwrap();
    assert!(c.closing(), "let go");
    let lines = lines.lock().unwrap();
    assert_eq!(lines.len(), 1, "{:?}", lines);
    assert!(lines[0].starts_with("closing connection 7 of 127.0.0.1:9 (Wren): "), "{}", lines[0]);
    assert!(lines[0].ends_with(&format!("bytes queued, past {}", MAX_QUEUED)), "{}", lines[0]);
    drop(client);
}

/// The world ended the channel: the connection closes after what was written, and outright 2.5 s on whatever the client
/// has still to read, as the world's "Free channel memory" event closes its own socket.
#[tokio::test]
async fn a_channel_the_world_ended_is_closed_outright_two_and_a_half_seconds_on() {
    use fastrsc_cli::tunnel::session::FREE_CHANNEL;
    let (server, mut client) = pair().await;
    let c = Arc::new(Conn::new(3, 4, "127.0.0.1".into(), Arc::new(|_: &str| {})));
    let task = tokio::spawn(conn::run(server, c.clone(), |_| true, || {}));
    let chunk = vec![5u8; 64 * 1024];
    let mut sent = 0usize;
    // Written until the kernel takes no more: some of it left waiting, under the 4 MiB bound.
    while c.queued() < 512 * 1024 {
        c.write(chunk.clone());
        sent += chunk.len();
        tokio::time::sleep(std::time::Duration::from_millis(1)).await;
    }
    let ended = std::time::Instant::now();
    let _free = conn::close_after_writes_within(&c, FREE_CHANNEL);
    task.await.unwrap();
    let ms = ended.elapsed().as_millis();
    assert!((2450..3500).contains(&ms), "closed {} ms after the channel ended", ms);
    let mut got = Vec::new();
    let _ = client.read_to_end(&mut got).await;
    assert!(got.len() < sent, "what the client had not taken is dropped: {} of {}", got.len(), sent);
}
