//! The bot transport's framing (docs/bot-transport.md §3.2): varint heads and lengths at their edges, the frame limit,
//! truncated and malformed frames. A deliberate deviation (design §2, D-bot-transport).

use fastrsc_botlink::wire::{self, In, Out, ReadError};

#[test]
fn varints_round_trip_at_every_byte_edge() {
    let values: [i64; 12] =
        [0, 1, 127, 128, 16_383, 16_384, 2_097_151, 2_097_152, i32::MAX as i64, 1 << 35, i64::MAX, -1];
    let sizes = [1, 1, 1, 2, 2, 3, 3, 4, 5, 6, 9, 10];
    for (v, size) in values.iter().zip(sizes) {
        let b = Out::with_capacity(1).uv(*v as u64);
        assert_eq!(size, b.size(), "the size of {v}");
        assert_eq!(*v as u64, In::new(b.array()).uv().unwrap());
    }
    assert!(In::new(&[0x80]).uv().is_err(), "a varint cut short");
    assert!(In::new(&[0x80; 11]).uv().is_err(), "a varint past 64 bits");
}

#[test]
fn frames_split_data_from_control_and_hold_to_the_limit() {
    let mut o = Out::with_capacity(16);
    o.data(0, &[1, 2, 3]);
    o.data(64, &[4]);
    o.frame(wire::control(wire::PING), &Out::with_capacity(4).uv(300));
    let mut input = o.array();
    let a = wire::read(&mut input, wire::MAX_FRAME).unwrap().unwrap();
    assert!(a.data());
    assert_eq!(0, a.channel());
    assert_eq!(vec![1, 2, 3], a.payload);
    assert_eq!(1, Out::with_capacity(1).uv(0).size(), "channels 0 to 63 take one byte of head");
    let b = wire::read(&mut input, wire::MAX_FRAME).unwrap().unwrap();
    assert_eq!(64, b.channel());
    let c = wire::read(&mut input, wire::MAX_FRAME).unwrap().unwrap();
    assert_eq!(wire::PING, c.kind());
    assert_eq!(300, In::new(&c.payload).uv().unwrap());
    assert!(wire::read(&mut input, wire::MAX_FRAME).unwrap().is_none(), "a clean end");
    let too_long = Out::with_capacity(8).uv(0).uv(wire::MAX_FRAME as u64 + 1);
    match wire::read(&mut too_long.array(), wire::MAX_FRAME) {
        Err(ReadError::Protocol(e)) => assert_eq!(wire::TOO_LONG, e.code),
        other => panic!("{other:?}"),
    }
    let cut = Out::with_capacity(8).uv(0).uv(5).u8(1);
    assert!(matches!(wire::read(&mut cut.array(), wire::MAX_FRAME), Err(ReadError::Eof)));
    assert!(matches!(wire::read(&mut &[2u8][..], wire::MAX_FRAME), Err(ReadError::Eof)), "a head with no length");
    assert!(In::new(Out::with_capacity(4).uv(10).u8(1).array()).bytes(100).is_err(), "a string past its frame");
}

/// A frame fed in pieces of any size comes out whole, and the bytes after a pause are handed back.
#[test]
fn the_incremental_reader_frames_what_the_blocking_one_does() {
    let mut o = Out::with_capacity(16);
    o.data(3, &[9; 300]);
    o.frame(wire::control(wire::BATCH), &Out::with_capacity(4).uv(7));
    o.data(4, &[1]);
    for step in [1, 2, 7, 1000] {
        let mut reader = wire::Reader::new(wire::MAX_FRAME);
        let mut got = Vec::new();
        for piece in o.array().chunks(step) {
            reader
                .feed(piece, &mut |f, _| {
                    got.push(f);
                    Ok(())
                })
                .unwrap();
        }
        let mut input = o.array();
        let mut want = Vec::new();
        while let Some(f) = wire::read(&mut input, wire::MAX_FRAME).unwrap() {
            want.push(f);
        }
        assert_eq!(want, got, "in pieces of {step}");
    }
    let mut reader = wire::Reader::new(wire::MAX_FRAME);
    let mut seen = 0;
    reader
        .feed(o.array(), &mut |_, r| {
            seen += 1;
            r.pause();
            Ok(())
        })
        .unwrap();
    assert_eq!(1, seen);
    assert_eq!(o.array()[303..].to_vec(), reader.take_rest());
    assert!(wire::Reader::new(4).feed(&[0, 5], &mut |_, _| Ok(())).is_err(), "a frame past the limit");
}
