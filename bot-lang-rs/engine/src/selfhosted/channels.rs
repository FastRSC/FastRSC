//! A world's bots on hosted-family channels (docs/self-hosted-bots.md §3.1, `fastrsc_engine_link::hosted_family`): the
//! fleet's frames split into what each seat's channel is asked, and each channel's messages gathered into the world's
//! ticks, as the hosted engine's link hands them to its fleets.
//!
//! A channel carries its world's RULES first each time it is answered OK, its seat's SEAT once a tick while the player is
//! in the world or records wait, and its CONTROL before its CLOSED. The channels of a world share no frame, so a tick is the SEATs of one tick number: it is whole once every
//! seat that streams has sent it, or a later tick has begun, or its first came a while ago (`Gather::due`).

use crate::link::{CLOSED, Control, Entry, Malformed, SeatTick, Tick, ToServer};
use fastrsc_engine_link::hosted_family::{self as family, CONTROL, RULES, SEAT};
use std::collections::{BTreeMap, HashMap, HashSet};

/// What the fleet asks of a seat's channel.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Ask {
    /// Open it: OPEN of the hosted family's version for character `username`, its limits the seat's interests.
    Open { username: String, interests: u16 },
    /// These messages on it.
    Send(Vec<u8>),
    /// Let it go: CLOSE, the player held in the world as a lost connection's.
    Close,
}

/// The fleet's frame as each seat's asks, in order. The memory, the statuses, the CPU, the variables, the lines heard,
/// the notes and the view checks are the hosted engine's to tell its world; a self-hosted engine keeps them itself,
/// and they go nowhere. The OPEN's token too: a hosted-family channel is signed in by its link's session.
pub fn asks(frame: ToServer, out: &mut impl FnMut(u32, Ask)) {
    let ToServer::Commands { entries, .. } = frame else { return };
    for (seat, e) in entries {
        match e {
            Entry::Open { username, interests, .. } => out(seat, Ask::Open { username, interests }),
            Entry::Command { command, body } => {
                let mut b = Vec::with_capacity(1 + body.len());
                b.push(command);
                b.extend_from_slice(&body);
                out(seat, Ask::Send(family::message(family::COMMAND, &b)));
            }
            Entry::Interest(i) => out(seat, Ask::Send(family::message(family::INTEREST, &i.to_be_bytes()))),
            Entry::Close | Entry::Detach => out(seat, Ask::Close),
            Entry::Snapshot
            | Entry::CheckViews
            | Entry::Memory { .. }
            | Entry::Status { .. }
            | Entry::Cpu { .. }
            | Entry::Vars(_)
            | Entry::Heard(_)
            | Entry::Notes { .. } => {}
        }
    }
}

/// One world's channels' messages gathered into its ticks.
pub struct Gather {
    world: u16,
    readers: HashMap<u32, family::Reader>,
    /// The seats that send a SEAT each tick: each from its first SEAT until its channel goes.
    streaming: HashSet<u32>,
    ticks: BTreeMap<u32, Vec<SeatTick>>,
    controls: Vec<Control>,
    /// Each seat's world's `idle_timer` its RULES told, not yet taken.
    rules: Vec<(u32, u32)>,
    /// When each tick's first SEAT came, on `serve::now_ns`.
    arrived: BTreeMap<u32, u64>,
    /// The tick last handed on.
    last: Option<u32>,
}

impl Gather {
    pub fn new(world: u16) -> Gather {
        Gather {
            world,
            readers: HashMap::new(),
            streaming: HashSet::new(),
            ticks: BTreeMap::new(),
            controls: Vec::new(),
            rules: Vec::new(),
            arrived: BTreeMap::new(),
            last: None,
        }
    }

    /// Bytes of seat `seat`'s channel, after those before: each whole message taken. A message of no type of the
    /// server's, or one that does not read, breaks the channel's protocol.
    pub fn data(&mut self, seat: u32, bytes: &[u8]) -> Result<(), Malformed> {
        let (ticks, controls, streaming, rules, arrived) =
            (&mut self.ticks, &mut self.controls, &mut self.streaming, &mut self.rules, &mut self.arrived);
        let reader = self.readers.entry(seat).or_default();
        reader.feed(bytes, crate::link::MAX_FRAME, &mut |kind, body| {
            match kind {
                SEAT => {
                    if body.len() < 11 {
                        return Err(Malformed(format!("a SEAT of {} B", body.len())));
                    }
                    let u16_at = |k: usize| u16::from_be_bytes([body[k], body[k + 1]]);
                    let tick = u32::from_be_bytes([body[0], body[1], body[2], body[3]]);
                    let s = SeatTick {
                        seat,
                        flags: body[4],
                        index: u16_at(5),
                        x: u16_at(7),
                        y: u16_at(9),
                        records: body[11..].to_vec(),
                    };
                    streaming.insert(seat);
                    arrived.entry(tick).or_insert_with(crate::serve::now_ns);
                    ticks.entry(tick).or_default().push(s);
                }
                RULES => {
                    let Ok(idle) = <[u8; 4]>::try_from(body) else {
                        return Err(Malformed(format!("a RULES of {} B", body.len())));
                    };
                    rules.push((seat, u32::from_be_bytes(idle)));
                }
                CONTROL => {
                    let [kind, code] = body[..] else {
                        return Err(Malformed(format!("a CONTROL of {} B", body.len())));
                    };
                    if kind == CLOSED {
                        streaming.remove(&seat);
                    }
                    controls.push(Control { kind, seat, code });
                }
                k => return Err(Malformed(format!("a hosted message of type {k}"))),
            }
            Ok(())
        })
    }

    /// A control of seat `seat`'s that its channel's link gave rather than its messages: its OPENED, a refusal, its
    /// loss.
    pub fn control(&mut self, c: Control) {
        if c.kind == CLOSED {
            self.streaming.remove(&c.seat);
        }
        self.controls.push(c);
    }

    /// Seat `seat`'s channel gone, or between links: what it had begun of a message dropped, and no tick waits for it.
    pub fn forget(&mut self, seat: u32) {
        self.readers.remove(&seat);
        self.streaming.remove(&seat);
    }

    /// Each seat's world's `idle_timer`, in ms, as its RULES told it since the last call.
    pub fn rules(&mut self) -> Vec<(u32, u32)> {
        std::mem::take(&mut self.rules)
    }

    /// When tick `tick`'s first SEAT came, on `serve::now_ns`, as the ticks are handed on in order: none for a tick of
    /// no SEAT. What came for it and before is forgotten.
    pub fn arrived(&mut self, tick: u32) -> Option<u64> {
        let at = self.arrived.get(&tick).copied();
        self.arrived.retain(|t, _| *t > tick);
        at
    }

    /// Whether anything waits to be handed on.
    pub fn waiting(&self) -> bool {
        !self.ticks.is_empty() || !self.controls.is_empty()
    }

    /// The ticks whole, in order, the controls with the first: each that every streaming seat has sent, or that a
    /// later tick followed; with `waited` (its first came a while ago), all of them, and the controls alone where no
    /// tick waits, as of the last tick.
    pub fn due(&mut self, waited: bool) -> Vec<Tick> {
        let mut out = Vec::new();
        while let Some((&tick, seats)) = self.ticks.first_key_value() {
            let later = self.ticks.len() > 1;
            let whole = self.streaming.iter().all(|s| seats.iter().any(|t| t.seat == *s));
            if !(later || whole || waited) {
                break;
            }
            let seats = self.ticks.pop_first().map(|(_, s)| s).unwrap_or_default();
            self.last = Some(tick);
            out.push(Tick {
                world: self.world,
                tick,
                seats,
                controls: std::mem::take(&mut self.controls),
                section: None,
            });
        }
        if waited && !self.controls.is_empty() {
            let tick = self.last.unwrap_or(0);
            out.push(Tick {
                world: self.world,
                tick,
                seats: Vec::new(),
                controls: std::mem::take(&mut self.controls),
                section: None,
            });
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::link::{IN_WORLD, OPENED};
    use fastrsc_engine_link::hosted_family::{COMMAND, INTEREST, control, message, rules, seat};

    #[test]
    fn a_fleets_frame_is_its_seats_opens_commands_interests_and_closes_and_nothing_else() {
        let open = Entry::Open { username: "Wren".into(), token: "t".into(), address: String::new(), interests: 0xFF };
        let entries = vec![
            (3, open),
            (3, Entry::Command { command: 2, body: vec![0, 123, 2, 136, 0] }),
            (3, Entry::Interest(7)),
            (3, Entry::CheckViews),
            (4, Entry::Vars("{}".into())),
            (4, Entry::Detach),
        ];
        let mut got = Vec::new();
        asks(ToServer::Commands { world: 1, join: 1, entries }, &mut |s, a| got.push((s, a)));
        assert_eq!(
            got,
            vec![
                (3, Ask::Open { username: "Wren".into(), interests: 0x00FF }),
                (3, Ask::Send(message(COMMAND, &[2, 0, 123, 2, 136, 0]))),
                (3, Ask::Send(message(INTEREST, &[0, 7]))),
                (4, Ask::Close),
            ]
        );
    }

    #[test]
    fn a_tick_is_whole_once_every_streaming_seat_sent_it_or_a_later_began() {
        let mut g = Gather::new(5);
        g.control(Control { kind: OPENED, seat: 2, code: 0x40 });
        g.data(1, &seat(7, IN_WORLD, 1, 100, 200, &[])).unwrap();
        let first = g.due(false);
        assert_eq!(first.len(), 1, "seat 1 alone streams");
        assert_eq!((first[0].world, first[0].tick, first[0].controls.len()), (5, 7, 1), "the OPENED with it");
        // Seat 2's first SEAT: from here a tick waits for both.
        let one = seat(8, IN_WORLD, 1, 100, 200, &[]);
        g.data(1, &one[..7]).unwrap();
        g.data(1, &one[7..]).unwrap();
        g.data(2, &seat(8, IN_WORLD, 2, 101, 200, &[])).unwrap();
        assert_eq!(g.due(false).iter().map(|t| t.seats.len()).collect::<Vec<_>>(), [2], "tick 8, whole");
        g.data(1, &seat(9, IN_WORLD, 1, 100, 200, &[])).unwrap();
        assert!(g.due(false).is_empty(), "tick 9 waits for seat 2");
        g.data(2, &seat(9, IN_WORLD, 2, 101, 201, &[0xAB])).unwrap();
        let t = g.due(false);
        assert_eq!(t.len(), 1);
        assert_eq!(t[0].seats.iter().map(|s| (s.seat, s.y)).collect::<Vec<_>>(), [(1, 200), (2, 201)]);
        assert_eq!(t[0].seats[1].records, [0xAB]);
        // Seat 2 falls silent: its tick 10 waits until tick 11 begins, or a while.
        g.data(1, &seat(10, IN_WORLD, 1, 100, 200, &[])).unwrap();
        assert!(g.due(false).is_empty());
        g.data(1, &seat(11, IN_WORLD, 1, 100, 200, &[])).unwrap();
        assert_eq!(g.due(false).iter().map(|t| t.tick).collect::<Vec<_>>(), [10]);
        assert_eq!(g.due(true).iter().map(|t| t.tick).collect::<Vec<_>>(), [11]);
    }

    #[test]
    fn a_close_ends_a_seats_stream_and_controls_go_alone_once_waited_for() {
        let mut g = Gather::new(1);
        g.data(1, &seat(3, IN_WORLD, 1, 100, 200, &[])).unwrap();
        g.data(2, &seat(3, IN_WORLD, 2, 100, 200, &[])).unwrap();
        g.due(false);
        g.data(2, &control(CLOSED, 2)).unwrap();
        g.data(1, &seat(4, IN_WORLD, 1, 100, 200, &[])).unwrap();
        let t = g.due(false);
        assert_eq!((t.len(), t[0].controls[0]), (1, Control { kind: CLOSED, seat: 2, code: 2 }), "seat 2 is let be");
        g.control(Control { kind: CLOSED, seat: 1, code: 4 });
        assert!(g.due(false).is_empty());
        let alone = g.due(true);
        assert_eq!((alone.len(), alone[0].tick, alone[0].seats.len(), alone[0].controls.len()), (1, 4, 0, 1));
        assert!(g.data(1, &message(9, &[])).is_err(), "no type of the server's");
    }

    #[test]
    fn a_channels_rules_tell_its_worlds_idle_timer() {
        let mut g = Gather::new(1);
        g.data(3, &rules(90_000)).unwrap();
        g.data(4, &rules(300_000)).unwrap();
        assert_eq!(g.rules(), [(3, 90_000), (4, 300_000)]);
        assert!(g.rules().is_empty(), "taken once");
        assert!(!g.waiting(), "no tick for it");
        assert!(g.data(3, &message(RULES, &[0, 1])).is_err(), "a u32");
    }
}
