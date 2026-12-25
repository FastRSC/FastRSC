//! The recorder's events: each kind's number, name, tier and fields, one table that every chunk carries as text, so a
//! recording reads without the binary that wrote it.
//!
//! An event is 64-bit words: a header (the kind in the low 16 bits, the count of field words in the next 16), the
//! counter's stamp ([`crate::clock`]), then its fields, each an `i64`. A kind whose last field is `...` takes any
//! number of words there (a sample's frames, a text's bytes).

/// Where a kind's events go.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tier {
    /// To the repository on disk each second.
    Always,
    /// To a ring in memory only, which a dump writes out.
    Detail,
}

pub struct Kind {
    pub id: u16,
    pub name: &'static str,
    pub tier: Tier,
    pub fields: &'static [&'static str],
}

/// One tick of a world, stamped as it ends: `FASTRSC_TICK_TRACE`'s row, the world's number first. `start_ms` is the
/// wall clock as it began; `cpu` and `wait` the game thread's nanoseconds on a CPU and on a run queue over it; `allocated`
/// its bytes allocated, -1 where the allocator does not count them; then the phases' nanoseconds and the counts.
pub const TICK: u16 = 1;
/// A thread's CPU and run-queue nanoseconds over the last second, from its schedstat.
pub const THREAD_CPU: u16 = 2;
/// The allocator's figures, the process's: bytes allocated, active, resident, retained and of its metadata.
pub const ALLOCATOR: u16 = 3;
/// Something that happened: [`Mark`]'s number, the world (0 for the process), two figures that depend on it.
pub const MARK: u16 = 4;
/// Text beside the last mark of the thread: its UTF-8 bytes, eight to a word, little-endian.
pub const TEXT: u16 = 5;
/// A CPU sample of a thread: its id, then the return addresses from the innermost frame out.
pub const SAMPLE: u16 = 6;
/// The recorder's own figures over the last second: words lost to full rings, chunk bytes written (compressed), the
/// repository's bytes.
pub const RECORDER: u16 = 7;
/// A tick's packets, all players': how many, their handlers' nanoseconds in all, the slowest's.
pub const TICK_PACKETS: u16 = 8;
/// A packet's handler that took longer than [`SLOW_HANDLER_NS`].
pub const SLOW_PACKET: u16 = 9;
/// Each packet's handler.
pub const PACKET: u16 = 10;
/// Each player's turn in a tick.
pub const PLAYER_TURN: u16 = 11;

/// A handler at least this slow is kept on disk.
pub const SLOW_HANDLER_NS: i64 = 2_000_000;

pub static KINDS: &[Kind] = &[
    Kind {
        id: TICK,
        name: "tick",
        tier: Tier::Always,
        fields: &[
            "world",
            "tick",
            "start_ms",
            "nanos",
            "cpu",
            "wait",
            "allocated",
            "players",
            "npcs",
            "between",
            "events",
            "npc_ai",
            "player_ticks",
            "global",
            "logouts",
            "updates",
            "cleanup",
            "flushed",
            "scenery_settled",
            "scenery_cell",
            "scenery_regions",
            "scenery_objects",
        ],
    },
    Kind { id: THREAD_CPU, name: "thread_cpu", tier: Tier::Always, fields: &["tid", "cpu", "wait"] },
    Kind {
        id: ALLOCATOR,
        name: "allocator",
        tier: Tier::Always,
        fields: &["allocated", "active", "resident", "retained", "metadata"],
    },
    Kind { id: MARK, name: "mark", tier: Tier::Always, fields: &["what", "world", "a", "b"] },
    Kind { id: TEXT, name: "text", tier: Tier::Always, fields: &["bytes", "..."] },
    Kind { id: SAMPLE, name: "sample", tier: Tier::Always, fields: &["tid", "..."] },
    Kind { id: RECORDER, name: "recorder", tier: Tier::Always, fields: &["lost", "written", "repository"] },
    Kind { id: TICK_PACKETS, name: "tick_packets", tier: Tier::Always, fields: &["world", "count", "nanos", "max"] },
    Kind { id: SLOW_PACKET, name: "slow_packet", tier: Tier::Always, fields: &["world", "player", "opcode", "nanos"] },
    Kind { id: PACKET, name: "packet", tier: Tier::Detail, fields: &["world", "player", "opcode", "nanos"] },
    Kind { id: PLAYER_TURN, name: "player_turn", tier: Tier::Detail, fields: &["world", "player", "nanos"] },
];

/// What a [`MARK`] says happened.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(i64)]
pub enum Mark {
    /// The recorder started: `a` the process's id.
    Start = 1,
    /// A world booted: `a` its tick length in ms.
    Boot = 2,
    /// The process's stop began: `a` the signal or status.
    Stop = 3,
    /// A world stopped.
    WorldStopped = 4,
    /// A panic in a player's turn that the world played on past: `a` the player's index.
    PlayerPanic = 5,
    /// A world failed fast.
    FailFast = 6,
    /// A world's tick stalled: `a` the seconds since its last tick ended.
    Stall = 7,
    /// A dump was written.
    Dump = 8,
    /// A CPU sampling began (`a` its rate a second) or ended (`a` 0).
    Sampling = 9,
}

impl Mark {
    pub fn name(what: i64) -> &'static str {
        match what {
            1 => "start",
            2 => "boot",
            3 => "stop",
            4 => "world_stopped",
            5 => "player_panic",
            6 => "fail_fast",
            7 => "stall",
            8 => "dump",
            9 => "sampling",
            _ => "?",
        }
    }
}

pub fn kind(id: u16) -> Option<&'static Kind> {
    KINDS.iter().find(|k| k.id == id)
}

/// The table as a chunk carries it: a line a kind, `id name tier field,field,…`, tab-separated.
pub fn text() -> String {
    let mut out = String::new();
    for k in KINDS {
        let tier = if k.tier == Tier::Always { "always" } else { "detail" };
        out.push_str(&format!("{}\t{}\t{tier}\t{}\n", k.id, k.name, k.fields.join(",")));
    }
    out
}

/// A kind as a chunk's table names it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Described {
    pub id: u16,
    pub name: String,
    pub detail: bool,
    pub fields: Vec<String>,
}

/// [`text`] read back.
pub fn parse(text: &str) -> Result<Vec<Described>, String> {
    let mut out = Vec::new();
    for line in text.lines().filter(|l| !l.is_empty()) {
        let f: Vec<&str> = line.split('\t').collect();
        if f.len() != 4 {
            return Err(format!("the event table's line {line:?}"));
        }
        out.push(Described {
            id: f[0].parse().map_err(|_| format!("the event table's id {:?}", f[0]))?,
            name: f[1].to_string(),
            detail: f[2] == "detail",
            fields: f[3].split(',').filter(|s| !s.is_empty()).map(str::to_string).collect(),
        });
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_table_reads_back_as_written() {
        let read = parse(&text()).unwrap();
        assert_eq!(read.len(), KINDS.len());
        for (k, d) in KINDS.iter().zip(&read) {
            assert_eq!(
                (k.id, k.name, k.tier == Tier::Detail, k.fields.len()),
                (d.id, d.name.as_str(), d.detail, d.fields.len())
            );
        }
        let mut ids: Vec<u16> = KINDS.iter().map(|k| k.id).collect();
        ids.dedup();
        assert_eq!(ids.len(), KINDS.len(), "each kind its own number");
    }
}
