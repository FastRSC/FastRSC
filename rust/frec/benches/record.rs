//! The recorder's cost to the thread that records: nanoseconds an event of a tick's size (22 fields) and of a
//! packet's (4), the recorder on and off, while the flusher copies each second. `cargo bench -p fastrsc-frec`.

use std::hint::black_box;
use std::time::{Duration, Instant};

fn per_event(kind: u16, fields: &[i64], n: u64) -> f64 {
    let start = Instant::now();
    for i in 0..n {
        let mut f = [0i64; 22];
        f[..fields.len()].copy_from_slice(fields);
        f[0] = i as i64;
        fastrsc_frec::event(kind, black_box(&f[..fields.len()]));
    }
    start.elapsed().as_nanos() as f64 / n as f64
}

fn main() {
    let n = 5_000_000;
    let tick = [7i64; 22];
    let packet = [3i64; 4];
    let off_tick = per_event(fastrsc_frec::schema::TICK, &tick, n);
    let off_packet = per_event(fastrsc_frec::schema::PACKET, &packet, n);
    let off_now = {
        let start = Instant::now();
        for _ in 0..n {
            black_box(fastrsc_frec::now());
        }
        start.elapsed().as_nanos() as f64 / n as f64
    };
    let dir = std::env::temp_dir().join(format!("frec-bench-{}", std::process::id()));
    fastrsc_frec::start(fastrsc_frec::Settings::new(&dir)).unwrap();
    fastrsc_frec::thread("bench", "world");
    // The first pass faults the rings' pages in.
    per_event(fastrsc_frec::schema::TICK, &tick, n);
    let on_tick = per_event(fastrsc_frec::schema::TICK, &tick, n);
    let on_packet = per_event(fastrsc_frec::schema::PACKET, &packet, n);
    let on_now = {
        let start = Instant::now();
        for _ in 0..n {
            let t = fastrsc_frec::now();
            black_box(fastrsc_frec::since(t));
        }
        start.elapsed().as_nanos() as f64 / n as f64
    };
    std::thread::sleep(Duration::from_millis(1100));
    println!("off: tick event {off_tick:.1} ns, packet event {off_packet:.1} ns, a stamp {off_now:.1} ns");
    println!("on:  tick event {on_tick:.1} ns, packet event {on_packet:.1} ns, a stamp and its span {on_now:.1} ns");
    let _ = std::fs::remove_dir_all(&dir);
}
