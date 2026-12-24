//! `fastrsc.server.ops.InboundTool`: the inbound log on disk ([`crate::ops::inbound_log`]), from the command line:
//! `inbound-tool <inbound_log_dir or segments>... [--player <name or #id>] [--world <n>] [--opcode <n>]
//! [--from <instant>] [--to <instant>] [--ticks <a>-<b>] [--limit <n>]` prints the packets that match, oldest first,
//! each with its time, world, tick, player and fields as the player's client family parses it.

use super::inbound_log_writer;
use crate::ops::inbound_records::{self, Rec};
use crate::ops::instant;
use std::collections::HashMap;
use std::io::Write;
use std::path::{Path, PathBuf};

/// What a query asks for; each none matches anything.
struct Query {
    player: Option<String>,
    player_id: Option<i64>,
    world: Option<i32>,
    opcode: Option<i32>,
    from: Option<i64>,
    to: Option<i64>,
    tick_from: Option<i64>,
    tick_to: Option<i64>,
    limit: i64,
}

impl Query {
    fn matches(&self, w: i32, tick: i64, wall_ms: i64, database_id: i64, opcode: i32, name: &str) -> bool {
        self.world.is_none_or(|x| x == w)
            && self.opcode.is_none_or(|x| x == opcode)
            && self.player_id.is_none_or(|x| x == database_id)
            && self.player.as_ref().is_none_or(|x| fastrsc_java::string::equals_ignore_case(x, name))
            && self.from.is_none_or(|x| wall_ms >= x)
            && self.to.is_none_or(|x| wall_ms <= x)
            && self.tick_from.is_none_or(|x| tick >= x)
            && self.tick_to.is_none_or(|x| tick <= x)
    }
}

/// `Long.parseLong`'s and `Integer.parseInt`'s refusal.
fn number<T: std::str::FromStr>(s: &str) -> Result<T, String> {
    s.parse::<T>().map_err(|_| format!("For input string: \"{s}\""))
}

/// InboundTool.java:37-104: the exit status.
pub fn run(args: &[String], out: &mut dyn Write) -> Result<i32, String> {
    let io = |e: std::io::Error| e.to_string();
    let mut inputs: Vec<PathBuf> = Vec::new();
    let mut q = Query {
        player: None,
        player_id: None,
        world: None,
        opcode: None,
        from: None,
        to: None,
        tick_from: None,
        tick_to: None,
        limit: i64::MAX,
    };
    let parsed = (|| -> Result<(), String> {
        let mut i = 0;
        let next = |i: &mut usize| -> Result<String, String> {
            *i += 1;
            args.get(*i).cloned().ok_or_else(|| format!("Index {} out of bounds for length {}", *i, args.len()))
        };
        while i < args.len() {
            match args[i].as_str() {
                "--player" => {
                    let v = next(&mut i)?;
                    match v.strip_prefix('#') {
                        Some(id) => q.player_id = Some(number(id)?),
                        None => q.player = Some(v),
                    }
                }
                "--world" => q.world = Some(number(&next(&mut i)?)?),
                "--opcode" => q.opcode = Some(number(&next(&mut i)?)?),
                "--from" => q.from = Some(instant::parse(&next(&mut i)?)?),
                "--to" => q.to = Some(instant::parse(&next(&mut i)?)?),
                "--ticks" => {
                    let v = next(&mut i)?;
                    let r = fastrsc_java::string::split(&v, '-');
                    let first = r.first().ok_or_else(|| "Index 0 out of bounds for length 0".to_string())?;
                    let from: i64 = number(first)?;
                    q.tick_from = Some(from);
                    q.tick_to = Some(if r.len() > 1 { number(r[1])? } else { from });
                }
                "--limit" => q.limit = number(&next(&mut i)?)?,
                other => inputs.push(PathBuf::from(other)),
            }
            i += 1;
        }
        Ok(())
    })();
    if let Err(e) = parsed {
        writeln!(out, "bad arguments: {e}").map_err(io)?;
        inputs.clear();
    }
    if inputs.is_empty() {
        writeln!(
            out,
            "usage: InboundTool <inbound_log_dir or segment>... [--player <name or #id>] [--world <n>] [--opcode <n>] \
             [--from <instant>] [--to <instant>] [--ticks <a>-<b>] [--limit <n>]"
        )
        .map_err(io)?;
        return Ok(2);
    }
    let mut segments: Vec<PathBuf> = Vec::new();
    for p in inputs {
        if p.is_dir() {
            segments.extend(inbound_log_writer::segments(&p).map_err(io)?);
        } else {
            segments.push(p);
        }
    }
    let mut shown = 0i64;
    for s in &segments {
        if shown >= q.limit {
            break;
        }
        read(s, &q, out, &mut shown).map_err(io)?;
    }
    writeln!(out, "{shown} packets").map_err(io)?;
    Ok(0)
}

fn read(segment: &Path, q: &Query, out: &mut dyn Write, shown: &mut i64) -> std::io::Result<()> {
    let mut names: HashMap<i64, String> = HashMap::new();
    let mut families: HashMap<i64, i32> = HashMap::new();
    let mut world = -1;
    let mut config = 0;
    let mut lines: Vec<String> = Vec::new();
    let read = std::fs::File::open(segment)
        .and_then(|f| zstd::stream::read::Decoder::new(std::io::BufReader::new(f)))
        .map_err(|e| e.to_string())
        .and_then(|mut input| {
            inbound_records::read(&mut input, &mut |r| match r {
                Rec::Segment { world: w, config_flags, .. } => {
                    world = w;
                    config = config_flags;
                }
                Rec::Player { database_id, family, name, .. } => {
                    names.insert(database_id, name);
                    families.insert(database_id, family);
                }
                Rec::Lost { packets } => lines.push(format!("-- the log lost {packets} packets here --")),
                Rec::Session { tick, database_id, attached, ordinal, .. } => {
                    let name = names.get(&database_id).cloned().unwrap_or_else(|| format!("#{database_id}"));
                    let what = if attached { " attached" } else { " let go of" };
                    lines.push(format!("-- t{tick} {name}{what} the session of connection {ordinal} --"));
                }
                Rec::Packet { tick, wall_ms, index, database_id, opcode, flags, length, payload } => {
                    let name = names.get(&database_id).cloned().unwrap_or_else(|| format!("#{database_id}"));
                    if *shown < q.limit && q.matches(world, tick, wall_ms, database_id, opcode, &name) {
                        *shown += 1;
                        let family = families.get(&database_id).copied().unwrap_or(-1);
                        lines.push(format!(
                            "{} w{world} t{tick} {name} (#{database_id}, index {index}) {}",
                            instant::to_string(wall_ms),
                            inbound_records::show(opcode, flags, length, &payload, family, config)
                        ));
                    }
                }
                Rec::Tick { .. } => {}
            })
        });
    for l in lines {
        writeln!(out, "{l}")?;
    }
    if let Err(e) = read {
        // A segment's end that was being written as it was read, or as the world stopped: what came before stands.
        let name = segment.file_name().map_or_else(String::new, |n| n.to_string_lossy().into_owned());
        writeln!(out, "-- {name} ends early: {e} --")?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bad_arguments_print_the_usage() {
        let mut out = Vec::new();
        let args: Vec<String> = ["dir", "--limit", "x"].iter().map(|s| s.to_string()).collect();
        assert_eq!(run(&args, &mut out).unwrap(), 2);
        let text = String::from_utf8(out).unwrap();
        assert!(text.starts_with("bad arguments: For input string: \"x\"\nusage: InboundTool "), "{text}");
    }
}
