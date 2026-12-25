//! What the engine hands the flight recorder (`fastrsc-frec`) with the host's side built in: each packet's handler and
//! each player's turn, timed, into the game thread's detail ring, a handler past [`fastrsc_frec::schema::SLOW_HANDLER_NS`]
//! kept on disk, and each tick's packets summed for its tick event. Nothing without the host's side, nor with the
//! recorder off: a stamp is then 0 and nothing is kept.

#[cfg(feature = "host")]
mod on {
    use fastrsc_frec::schema;
    use std::cell::Cell;

    thread_local! {
        /// This tick's packets: how many, their handlers' nanoseconds, the slowest's.
        static PACKETS: Cell<[i64; 3]> = const { Cell::new([0; 3]) };
    }

    #[inline]
    pub fn start() -> u64 {
        fastrsc_frec::now()
    }

    #[inline]
    pub fn packet(world: i32, player: i64, opcode: i32, start: u64) {
        if start == 0 {
            return;
        }
        let nanos = fastrsc_frec::since(start);
        let fields = [i64::from(world), player, i64::from(opcode), nanos];
        fastrsc_frec::event(schema::PACKET, &fields);
        if nanos >= schema::SLOW_HANDLER_NS {
            fastrsc_frec::event(schema::SLOW_PACKET, &fields);
        }
        PACKETS.with(|p| {
            let [n, sum, max] = p.get();
            p.set([n + 1, sum + nanos, max.max(nanos)]);
        });
    }

    #[inline]
    pub fn player_turn(world: i32, player: i64, start: u64) {
        if start != 0 {
            fastrsc_frec::event(schema::PLAYER_TURN, &[i64::from(world), player, fastrsc_frec::since(start)]);
        }
    }

    /// This tick's packets, counted afresh from here.
    pub fn take_packets() -> [i64; 3] {
        PACKETS.with(|p| p.replace([0; 3]))
    }
}

#[cfg(not(feature = "host"))]
mod on {
    #[inline]
    pub fn start() -> u64 {
        0
    }
    #[inline]
    pub fn packet(_world: i32, _player: i64, _opcode: i32, _start: u64) {}
    #[inline]
    pub fn player_turn(_world: i32, _player: i64, _start: u64) {}
    pub fn take_packets() -> [i64; 3] {
        [0; 3]
    }
}

pub use on::*;
