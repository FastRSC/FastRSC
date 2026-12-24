//! An accept that fails for want of a file descriptor. The test has its process to itself: it spends every
//! descriptor the process may open.

mod common;

use common::{Events, kept, until};
use fastrsc_net::event::Transport;
use fastrsc_net::socket::{SocketTransport, WebSocketWire};
use fastrsc_net::ws::Options;
use std::io::{BufRead, BufReader, Write};
use std::net::TcpStream;
use std::process::{Command, Stdio};
use std::sync::Arc;
use std::time::Duration;

/// An accept that fails, here for want of a file descriptor (EMFILE), as a flood or a low `LimitNOFILE` makes it:
/// each port logs it and accepts again once the descriptors are back, as upstream's server channel stays open and
/// accepts again a second later (Server.java:497-514, :540-554; Netty 4.1.33
/// AbstractNioMessageChannel.closeOnReadError, ServerBootstrapAcceptor.exceptionCaught). The connections that waited
/// in the backlog meanwhile are accepted.
#[cfg(target_os = "linux")]
#[test]
fn an_accept_that_fails_leaves_both_ports_accepting() {
    let (log, lines) = kept();
    let t = SocketTransport::new(true, log);
    let events = Events::new();
    t.start(0, events.sink()).unwrap();
    let other = t.listen(0, WebSocketWire::new(Arc::new(|| None), Options::upstream())).unwrap();
    let warm_tcp = TcpStream::connect(("127.0.0.1", t.port())).unwrap();
    let warm_other = TcpStream::connect(("127.0.0.1", other)).unwrap();
    assert!(t.await_accepted(t.port(), warm_tcp.local_addr().unwrap().port(), Duration::from_secs(5)).is_some());
    assert!(t.await_accepted(other, warm_other.local_addr().unwrap().port(), Duration::from_secs(5)).is_some());
    assert_eq!(t.open_by_wire(), [1, 1]);
    // The peers are another process's, whose descriptors are its own: it connects to each port when told to.
    let script = format!(
        "read go; exec 3<>/dev/tcp/127.0.0.1/{}; exec 4<>/dev/tcp/127.0.0.1/{}; echo connected; read done",
        t.port(),
        other
    );
    let mut peers =
        Command::new("bash").args(["-c", &script]).stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().unwrap();
    let mut tell = peers.stdin.take().unwrap();
    let mut told = BufReader::new(peers.stdout.take().unwrap());
    let mut hoard = Vec::new();
    while let Ok(f) = std::fs::File::open("/dev/null") {
        hoard.push(f);
        assert!(hoard.len() < 10_000_000, "no limit on open files");
    }
    tell.write_all(b"go\n").unwrap();
    let mut line = String::new();
    told.read_line(&mut line).unwrap();
    assert_eq!(line, "connected\n");
    until(Duration::from_secs(5), "both failures logged", || lines.lock().unwrap().len() >= 2);
    assert_eq!(t.open_by_wire(), [1, 1], "neither is accepted meanwhile");
    drop(hoard);
    until(Duration::from_secs(5), "both ports accepting again", || t.open_by_wire() == [2, 2]);
    let logged = lines.lock().unwrap().clone();
    for port in [t.port(), other] {
        let head = format!("accepting on port {port} failed, accepting again in 1 s: ");
        assert!(
            logged.iter().any(|l| l.starts_with(&head) && l.contains("Too many open files")),
            "port {port}'s failure logged: {logged:?}"
        );
    }
    tell.write_all(b"done\n").unwrap();
    peers.wait().unwrap();
    t.close();
}
