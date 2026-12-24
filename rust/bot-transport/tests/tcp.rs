//! A link over the transport's own TCP port, from loopback: its preamble, WELCOME, an OPEN answered by the world,
//! bytes both ways, and the world told when the client goes. A deliberate deviation (design §2, D-bot-transport).

mod common;

use common::*;
use fastrsc_bot_transport::BotTransport;
use fastrsc_bot_transport::wire::{self, In, Out};
use fastrsc_net::event::NetEvent;
use std::io::Write;
use std::net::{IpAddr, Ipv4Addr, TcpStream};
use std::sync::{Arc, Mutex};
use std::time::Duration;

fn next(stream: &mut TcpStream, kind: Option<u64>) -> wire::Frame {
    loop {
        let f = wire::read(stream, wire::MAX_FRAME).expect("a frame").expect("the link open");
        if !f.data() && f.kind() == wire::BATCH {
            continue;
        }
        assert_eq!(kind, (!f.data()).then(|| f.kind()), "{f:?}");
        return f;
    }
}

#[test]
fn a_link_from_loopback_opens_a_channel_and_carries_its_bytes() {
    let transport = BotTransport::new(settings(64, true), "kimchi");
    let events: Arc<Mutex<Vec<NetEvent>>> = Arc::new(Mutex::new(Vec::new()));
    let seen = events.clone();
    let lines = Lines::default();
    let world = transport.attach(
        TestHooks::new(1, &[0, 3, 19], lines.add()),
        Arc::new(move |e| seen.lock().unwrap().push(e)),
        Box::new(|| 7),
    );
    let port = transport.listen(Some(IpAddr::V4(Ipv4Addr::LOCALHOST)), 0).unwrap();
    assert_eq!(port, transport.listen(Some(IpAddr::V4(Ipv4Addr::LOCALHOST)), 0).unwrap(), "listening once");
    let mut stream = TcpStream::connect(("127.0.0.1", port)).unwrap();
    stream.set_read_timeout(Some(Duration::from_secs(10))).unwrap();
    stream.write_all(&hello("test/1", SESSION, 0, 0)).unwrap();
    let welcome = next(&mut stream, Some(wire::WELCOME));
    let mut w = In::new(&welcome.payload);
    assert_eq!(u64::from(wire::PROTOCOL), w.uv().unwrap());
    assert_eq!(0, w.uv().unwrap(), "loopback, no zstd asked");
    assert_eq!("kimchi", w.str(64).unwrap());

    let open = Out::with_capacity(64).uv(3).uv(1).uv(10010).str("Some_Bot").i64(42).bytes(&[]);
    stream.write_all(&control(wire::OPEN, open)).unwrap();
    let accepted = |events: &Mutex<Vec<NetEvent>>| {
        events.lock().unwrap().iter().find_map(|e| match e {
            NetEvent::Accepted(c) => Some(c.clone()),
            _ => None,
        })
    };
    assert!(until(Duration::from_secs(10), || accepted(&events).is_some()), "the world was handed the channel");
    let c = accepted(&events).unwrap();
    assert_eq!(7, c.ordinal());
    assert_eq!("127.0.0.1", c.host_address());
    let login = events.lock().unwrap().iter().any(|e| matches!(e, NetEvent::Read(_, f) if f.opcode == 0));
    assert!(login, "its login packet read");
    c.write(vec![0x40]);
    c.joined(true);
    let opened = next(&mut stream, Some(wire::OPENED));
    let mut o = In::new(&opened.payload);
    assert_eq!(3, o.uv().unwrap());
    assert_eq!(wire::OK, o.u8().unwrap());

    world.tick_started();
    c.write(vec![1, 2, 3]);
    world.flush_point();
    let data = next(&mut stream, None);
    assert_eq!((3, vec![1, 2, 3]), (data.channel(), data.payload));

    stream.write_all(&data_frame(3, &[0, 1, 67])).unwrap();
    let reads = |events: &Mutex<Vec<NetEvent>>| {
        events.lock().unwrap().iter().filter(|e| matches!(e, NetEvent::Read(_, f) if f.opcode == 67)).count()
    };
    assert!(until(Duration::from_secs(10), || reads(&events) == 1), "the client's packet read");

    stream.write_all(&control(wire::PING, Out::with_capacity(4).uv(9))).unwrap();
    assert_eq!(9, In::new(&next(&mut stream, Some(wire::PONG)).payload).uv().unwrap());

    drop(stream);
    let ended = || lines.all().iter().any(|l| l.contains(" ended after ") && l.contains("1 channels"));
    assert!(until(Duration::from_secs(10), ended), "the link's end told: {:?}", lines.all());
    assert!(until(Duration::from_secs(10), || transport.links() == 0), "no link left");
    transport.close();
}

fn data_frame(channel: i32, b: &[u8]) -> Vec<u8> {
    data(channel, b)
}
