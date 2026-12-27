//! A link costs no thread: links are read and written by the process's few I/O threads, however many are open.
//! Alone in its binary, so that the threads counted are this test's.
//! A deliberate deviation (design §2, D-bot-transport).

mod common;

use common::*;
use fastrsc_bot_transport::wire::{self, Out};
use fastrsc_bot_transport::{BotLink, BotTransport};
use fastrsc_net::event::Connection;
use std::sync::Arc;
use std::time::Duration;

fn threads() -> usize {
    std::fs::read_dir("/proc/self/task").expect("the process's threads").count()
}

#[test]
fn the_threads_do_not_grow_with_the_links() {
    let transport = BotTransport::new(settings(64, true), "kimchi");
    let world = transport.attach(TestHooks::new(1, &[0, 3, 19], |_| {}), Arc::new(|_| {}), Box::new(|| 1));
    let link = |n: u32| {
        let pipe = FakePipe::new();
        let link = BotLink::new(&transport, Box::new(Piped(pipe.clone())), "127.0.0.1", true, true);
        link.start();
        pipe.send(hello("test/1", SESSION, wire::ZSTD, 16));
        pipe.next_write();
        let c = open(&world, &link, n, 1, &format!("bot{n}"));
        pipe.next_write();
        (pipe, link, c)
    };
    let first = link(0);
    let before = threads();
    let links: Vec<_> = (1..=300).map(link).collect();
    for t in 0..3 {
        world.tick_started();
        for (_, _, c) in &links {
            c.write(vec![t as u8; 200]);
        }
        world.flush_point();
        for (pipe, _, _) in &links {
            pipe.next_write();
        }
    }
    for (pipe, _, _) in &links {
        pipe.send(control(wire::PING, Out::with_capacity(10).uv(9)));
        pipe.next_write();
    }
    let after = threads();
    assert!(after < before + 8, "{before} threads with one link, {after} with 301");
    for (_, l, _) in links.iter().chain([&first]) {
        l.kill();
    }
    assert!(until(Duration::from_secs(10), || threads() < before + 8), "and none left by the links' ends");
    transport.close();
}
