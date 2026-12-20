//! The cost lines of the script type files (web/frontend/src/lab/bots/scripts), as api.rs and the interpreter make
//! them: every member a script can use has one in its doc, `@cost …`, in bot.d.ts and language.d.ts; `bot.cpu` has its
//! budget in words, and language.d.ts a note on the extras its lines name. A file whose lines are other than these
//! fails, and a member this file has no cost for stops it; `DOCS=write cargo test --test docs` writes them.

use bot_lang::api::*;

const SCRIPTS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../web/frontend/src/lab/bots/scripts");

/// The widest a line of the files is, as prettier writes them.
const WIDTH: usize = 80;

/// A node, as the runtime counts each step: what a read or a call costs besides the host's.
const NODE: u32 = STEP;

/// Units as a script's author reads them (the lab's game/budget.ts `cpu`): whole mCPU below a CPU, else CPU to a tenth.
fn cpu(units: u32) -> String {
    if units < UNITS_PER_CPU {
        return format!("{units} mCPU");
    }
    let tenths = ((units as f64 * 10.0) / UNITS_PER_CPU as f64).round() as u32;
    if tenths % 10 == 0 { format!("{} CPU", tenths / 10) } else { format!("{}.{} CPU", tenths / 10, tenths % 10) }
}

fn mcpu(units: u32) -> String {
    format!("{units} mCPU")
}

/// A fact's cost: its node and the host's.
fn fact(name: &str) -> u32 {
    NODE + Name::of(name).map_or(0, host_cost)
}

/// The facts of `bot` that answer a list.
const BOT_LISTS: &[&str] = &["inventory", "worn", "menu", "messages"];

/// The facts of `bot` that list what it sees, read from the view's tables (api.rs `VIEW_CELL`).
const VIEW_LISTS: &[&str] = &["scenery", "walls", "npcs", "players", "groundItems"];

/// The facts of `bot` that look a tile up in the view's tables.
const VIEW_ATS: &[&str] = &["sceneryAt", "wallsAt", "npcsAt", "groundItemsAt", "playersAt"];

/// The facts of `bot` that take one def or a list of them.
const BOT_DEFS: &[&str] =
    &["item", "count", "wearing", "banked", "nearestScenery", "nearestWall", "nearestNpc", "nearestGroundItem"];

/// The facts of what the bot sees and of defs that answer a list.
const MEMBER_LISTS: &[&str] = &["commands", "gives", "gives2", "tiles"];

/// The types whose properties and methods are the host's to answer: defs, their lookups, what the bot sees, its slots,
/// a route's steps and their tiles.
const HOST_TYPES: &[&str] = &[
    "ItemDef",
    "NpcDef",
    "SceneryDef",
    "WallDef",
    "PrayerDef",
    "SpellDef",
    "Defs",
    "Tile",
    "Seen",
    "Scenery",
    "Wall",
    "Npc",
    "Player",
    "GroundItem",
    "InventoryItem",
    "RouteStepOf",
    "RouteWalk",
    "RouteNpcBlocking",
    "RouteInteract",
    "RouteTalk",
    "RouteUse",
    "RouteEquip",
    "RouteUnequip",
    "RouteAnswer",
    "RouteCast",
    "RouteItemCommand",
];

/// What each item of an answered list adds.
fn per_answer() -> String {
    format!("+{} per item answered", mcpu(ANSWER_ITEM))
}

fn answered(base: u32) -> String {
    format!("{}, +{} per item answered", mcpu(base), mcpu(ANSWER_ITEM))
}

fn given(base: u32) -> String {
    format!("{}, +{} per def in a list given", mcpu(base), mcpu(ARG_ITEM))
}

/// What reading the view's tables adds: the cells read and the things in them.
fn read_cells() -> String {
    format!("+{} per cell of 8 tiles read (25 at most) and +{} per thing in them", mcpu(VIEW_CELL), mcpu(VIEW_ITEM))
}

/// The `nearest*` that take defs; `nearestPlayer` takes none.
const NEAREST: &[&str] = &["nearestScenery", "nearestWall", "nearestNpc", "nearestGroundItem"];

/// A walker search's cost: its fact's, and the search's work (api.rs `nearest_units`).
fn nearest(name: &str) -> String {
    format!("{} + the search's work, {}", mcpu(fact(name)), read_cells())
}

/// A `nearest*`'s cost: a walker search's, and its fact's alone when the same question is asked again in the tick,
/// which answers as it did (the lab's game/facts.ts, the ruler's host.rs).
fn nearest_asked(name: &str) -> String {
    format!("{}; {} asked again this tick", nearest(name), mcpu(fact(name)))
}

/// `bot.seenBy`'s work beside its cost, as sight.rs charges it.
fn sight() -> String {
    format!(
        "{}, +{} per NPC in view and group of options, +{} per tile and NPC that passes them, +{} per sight walk, \
         +{} per item of a list given",
        read_cells(),
        mcpu(SIGHT_TEST),
        mcpu(SIGHT_TEST),
        mcpu(SIGHT_WALK),
        mcpu(ARG_ITEM)
    )
}

/// `bot.route`'s cost in each of its cases (the lab's game/route.ts, the ruler's host.rs).
fn route() -> String {
    let again = fact("route");
    let step = again + ROUTE_STEP;
    format!(
        "{} when following its route, asked again this tick, or where it stood when it answered no route; {} when it \
         steps, plus the walker's work in the step (its near walk and the route it reads), up \
         to ~{}; {} when it plans a new route, one a tick \
         (another tile that needs one that tick, or one the bucket does not cover, waits at {}); never more than {} \
         a call. A tile a near walk of {NEAR_WALK} steps reaches needs no new route.",
        mcpu(again),
        mcpu(step),
        cpu(ROUTE_STEP_WORK),
        cpu(ROUTE_PLAN),
        mcpu(step),
        cpu(ROUTE_PLAN),
    )
}

/// `bot.cpu`'s doc: the budget.
fn budget() -> String {
    format!(
        "The CPU this tick may spend. A mCPU is about a nanosecond of the reference machine's work, whatever machine \
         runs the bot, and a CPU a microsecond. A bot earns {} a tick it runs, into a bucket that holds {}, a new \
         character's full; a tick spends what the bucket holds, {} at most, its routes too. A tick that would spend more is \
         stopped and undone, and the bot sits out until its bucket holds {}; stopped again then, the script stops. \
         Neither method wakes the script, but `remaining` when its answer changes.",
        cpu(EARN),
        cpu(BUCKET),
        cpu(BUDGET),
        cpu(BUCKET),
    )
}

/// The types of bot.d.ts that only TypeScript reads: a script names none of their members.
const TS_ONLY: &[&str] = &["Skills", "Command", "DoneType", "SeenByOptions"];

/// The cost line of `name`, a member of `ty` declared as `decl` ("" for a function); None for `bot.cpu`, whose doc is
/// the budget, and the members of `TS_ONLY`'s types.
fn cost(ty: &str, name: &str, decl: &str) -> Option<String> {
    let method = decl.trim_start().trim_start_matches("readonly ").starts_with(&format!("{name}("))
        || decl.trim_start().starts_with(&format!("{name}<"));
    match ty {
        "Bot" => Some(match name {
            "cpu" => return None,
            "route" => route(),
            "seenBy" if decl.contains("tiles:") => {
                format!("{}, +{} per tile, {}", mcpu(fact("seenBy")), mcpu(3 * ARG_ITEM + ANSWER_ITEM), sight())
            }
            "seenBy" => format!("{}, {}", mcpu(fact("seenBy")), sight()),
            "walk" if decl.contains("tiles:") => {
                format!("{}, +{} per tile", mcpu(NODE + command_cost(Command::Walk)), mcpu(ARG_ITEM))
            }
            _ if method && let Some(c) = Command::of(name) => mcpu(NODE + command_cost(c)),
            "reachable" => format!("{} + the search's work", mcpu(fact(name))),
            "nearestPlayer" => nearest_asked(name),
            _ if VIEW_LISTS.contains(&name) && (decl.contains("indices") || decl.contains("names")) => format!(
                "{}, +{} per {} given and per item answered",
                mcpu(fact(name)),
                mcpu(ARG_ITEM),
                if name == "npcs" { "index" } else { "name" }
            ),
            _ if VIEW_LISTS.contains(&name) && decl.contains("?: OneOrMany") => format!(
                "{}, {}, {}, +{} per def in a list given",
                mcpu(fact(name)),
                read_cells(),
                per_answer(),
                mcpu(ARG_ITEM)
            ),
            _ if VIEW_LISTS.contains(&name) => format!("{}, {}, {}", mcpu(fact(name)), read_cells(), per_answer()),
            "sceneryAt" => format!(
                "{}, +{} per thing on the tile, +{} per def in a list given",
                mcpu(fact(name)),
                mcpu(VIEW_ITEM),
                mcpu(ARG_ITEM)
            ),
            "playersAt" => {
                format!("{}, +{} per thing on the tile, {}", mcpu(fact(name)), mcpu(VIEW_ITEM), per_answer())
            }
            _ if VIEW_ATS.contains(&name) => format!(
                "{}, +{} per thing on the tile, {}, +{} per def in a list given",
                mcpu(fact(name)),
                mcpu(VIEW_ITEM),
                per_answer(),
                mcpu(ARG_ITEM)
            ),
            "npc" | "player" => mcpu(NODE + VIEW_AT),
            _ if NEAREST.contains(&name) => {
                format!("{}, +{} per def in a list given", nearest_asked(name), mcpu(ARG_ITEM))
            }
            _ if BOT_LISTS.contains(&name) => answered(fact(name)),
            _ if BOT_DEFS.contains(&name) => given(fact(name)),
            _ => {
                assert!(Name::of(name).is_some(), "bot.{name}: no fact of api.rs");
                mcpu(fact(name))
            }
        }),
        "Bot.cpu" | "Tick" => Some(mcpu(NODE)),
        "BotMemory" | "MemoryReads" | "WorldMemory" | "UserMemory" | "Memory" | "MemoryRequest" => {
            memory_cost(ty, name, decl)
        }
        "" if let Some(c) = Command::of(name) => Some(mcpu(NODE + command_cost(c))),
        "" => Some(match name {
            "list" => mcpu(NODE),
            // A note is written as a template writes it (run.rs `done`).
            // The condition that led to a warning is the trace's words, read as it read and charged nothing.
            "done" if decl.contains("DoneType") => {
                format!("{}, +{STEP} mCPU per {} characters of `why`", mcpu(NODE), 1 << TEXT_SHIFT)
            }
            "done" => format!("{}, +{STEP} mCPU per {} characters of the note", mcpu(NODE), 1 << TEXT_SHIFT),
            _ => panic!("{name}: no cost in docs.rs: say what it costs there"),
        }),
        _ if TS_ONLY.contains(&ty) => None,
        _ if HOST_TYPES.contains(&ty) => Some(match name {
            "byId" | "byName" => mcpu(NODE + FACT),
            _ if MEMBER_LISTS.contains(&name) => answered(fact(name)),
            _ => {
                assert!(Name::of(name).is_some(), "{ty}.{name}: no fact of api.rs");
                mcpu(fact(name))
            }
        }),
        _ => panic!("{ty}.{name}: no cost in docs.rs: say what it costs there, or name {ty} in TS_ONLY"),
    }
}

/// A memory's method's cost (mem.rs, run.rs's memrun.rs): a key found or set as a Map's, a value copied in or out by
/// its bytes as saved, a request of `memory.user` sent.
fn memory_cost(ty: &str, name: &str, decl: &str) -> Option<String> {
    let key = format!("+{STEP} mCPU per {} characters of the key", 1 << (TEXT_SHIFT - 1));
    let copy = |each: bool| {
        format!(
            "copying {} in: +{STEP} mCPU, +{STEP} mCPU per value it holds, +{COPY_OBJECT} mCPU per list, Set or Map, \
             +{STEP} mCPU per {} bytes as saved",
            if each { "each value" } else { "the value" },
            1 << COPY_SHIFT,
        )
    };
    let read = format!(
        "copying the value out: +{STEP} mCPU, +{READ_VALUE} mCPU per value it holds, +{READ_TEXT} mCPU more per text, \
         +{READ_OBJECT} mCPU per list, Set or Map, +{STEP} mCPU per {} bytes as saved",
        1 << COPY_SHIFT
    );
    let words = |base: u32, rest: &[&str]| {
        std::iter::once(mcpu(base)).chain(rest.iter().map(|s| s.to_string())).collect::<Vec<_>>().join(", ")
    };
    let change = if ty == "UserMemory" { NODE + REQUEST } else { NODE + ENTRY };
    let answered = format!("+{STEP} mCPU per key answered and per {} of its characters", 1 << TEXT_SHIFT);
    Some(match (ty, name) {
        ("BotMemory", "has" | "get" | "delete") => words(NODE + FIND, &[&key]),
        ("BotMemory", "set") => words(NODE + PUT, &[&key]),
        ("BotMemory", "clear") => format!("{STEP} mCPU, +{STEP} mCPU per entry"),
        ("BotMemory", "keys") => {
            format!("{STEP} mCPU, +{STEP} mCPU per entry; with a prefix, +{} mCPU, {answered}", 2 * STEP)
        }
        ("MemoryReads", "has") => words(NODE + FIND, &[&key]),
        ("MemoryReads", "get") => words(NODE + FIND, &[&key, &read]),
        ("MemoryReads", "keys") => format!("{} mCPU, {answered}", 2 * STEP),
        ("WorldMemory" | "UserMemory", "clear") if ty == "WorldMemory" => {
            format!("{} mCPU, +{STEP} mCPU per key", 2 * STEP)
        }
        ("UserMemory", "clear") => mcpu(change),
        (_, "set" | "setIfAbsent") => words(change, &[&key, &copy(false)]),
        (_, "getAndSet" | "compareAndSet") => words(change, &[&key, &copy(true)]),
        (_, "delete" | "getAndIncrement" | "incrementAndGet" | "getAndAdd") => words(change, &[&key]),
        ("Memory", "of") => {
            format!("{}, +{STEP} mCPU per {} characters of the name", mcpu(NODE + FIND), 1 << TEXT_SHIFT)
        }
        ("MemoryRequest", "value") => format!("{STEP} mCPU; once done, {read}"),
        ("MemoryRequest", "done" | "ok") => mcpu(NODE),
        _ => {
            assert!(decl.contains("readonly"), "{ty}.{name}: no cost of memory's");
            mcpu(NODE)
        }
    })
}

/// What the extras language.d.ts's lines name cost (run.rs, obj.rs `Keep`): its header, a line and then each extra.
fn language() -> (String, Vec<String>) {
    let text = 1 << TEXT_SHIFT;
    (
        format!(
            "A step is {STEP} mCPU: a value read, an operation, a call, a statement, a loop's turn. A member's line \
             is what it costs beside the steps of what it is read on and of its arguments, and names the extras that \
             apply:"
        ),
        vec![
            format!(
                "text: +{STEP} mCPU per {text} characters of text written (a template, `+`, a note), compared (the \
                 shorter of two) or kept; a number written with a fraction, +{FRACTION} mCPU; a list written, +{STEP} \
                 mCPU per item."
            ),
            format!("first change: a list made this tick, as it is first changed: +{STEP} mCPU per item."),
            format!("kept change: a list, Set or Map from an earlier tick, changed: +{KEPT_CHANGE} mCPU."),
            format!(
                "keeping: what a top-level variable, or a list, Set or Map kept, comes to hold: its text as text; a \
                 list, Set or Map kept for the first time, +{KEEP_LIST} mCPU and +{STEP} mCPU per item (a Map's \
                 entry, {}), once however many hold it.",
                2 * STEP
            ),
        ],
    )
}

/// The marker of language.d.ts's last part, what only TypeScript reads: no line goes past it.
const TS_ONLY_PART: &str = "// TypeScript needs these to check a script; no script calls them.";

/// The cost line of `name`, a member of language.d.ts's `ty` ("" at the top level); None for a top-level name that is
/// not a value (`Set`, `Map`, `Math`).
fn language_cost(ty: &str, name: &str) -> Option<String> {
    let list = ty == "ReadonlyArray" || ty == "Array";
    let coll = matches!(ty, "ReadonlySet" | "ReadonlyMap" | "Set" | "Map");
    let map = ty == "ReadonlyMap" || ty == "Map";
    // A text key is hashed and compared: twice its text's cost.
    let per_key = 1 << (TEXT_SHIFT - 1);
    let key = format!("+{STEP} mCPU per {per_key} characters of a text key");
    // An add that grows the index makes it again (run.rs `coll_put`): each place, an entry or one deleted and not yet
    // packed away, and each text key hashed again; one made before the tick is copied whole for undoing (`snapshot`).
    let copied = format!(
        "on one kept from an earlier tick, +{STEP} mCPU more per entry and per one deleted, as it is copied to undo"
    );
    let grows = format!(
        "now and then, as its index grows, +{REHASH} mCPU per entry and per one deleted since it last grew, and \
         +{STEP} mCPU per {per_key} characters of each text key; {copied}"
    );
    // Deleted places come to outnumber the entries: packed away (run.rs `pack`), the delete or clear paying, or the
    // for…of going through it as it ends.
    let packs = format!(
        "now and then, as the deleted outnumber the entries, +{STEP} mCPU per entry and per one deleted, and \
         +{STEP} mCPU per {per_key} characters of each text key; {copied}; while a for…of goes through it, that \
         for…of pays this as it ends"
    );
    let changes = "extras: first change, kept change";
    Some(match (ty, name) {
        ("", "Infinity") => mcpu(NODE),
        ("", "Set" | "Map" | "Math") => return None,
        ("String", "length") => format!("{STEP} mCPU, +{STEP} mCPU per {} characters", 1 << TEXT_SHIFT),
        ("String", "includes" | "indexOf") => {
            format!("{STEP} mCPU, +{STEP} mCPU per {} characters of both texts", 1 << SEARCH_SHIFT)
        }
        (_, "length" | "at") if list => mcpu(NODE),
        ("ReadonlyArray", "[n") => mcpu(NODE),
        ("Array", "[n") => {
            format!("{STEP} mCPU; written (`a[i] = x`), +{STEP} mCPU per item it adds past the end; {changes}, keeping")
        }
        (_, "[Symbol") if list => format!("{STEP} mCPU per item, a for…of's turn or a spread's"),
        (_, "includes" | "indexOf") if list => {
            format!(
                "{STEP} mCPU, +{STEP} mCPU per {} items; seeking a text, that times 1 + its characters / 8",
                1 << SCAN_SHIFT
            )
        }
        ("Array", "push" | "unshift") => format!("{STEP} mCPU, +{STEP} mCPU per item given; {changes}, keeping"),
        ("Array", "pop" | "shift") => format!("{STEP} mCPU; {changes}"),
        (_, "size") if coll => mcpu(NODE),
        (_, "has") if coll => format!("{} mCPU, {key}", NODE + FIND),
        ("ReadonlyMap", "get") => format!("{} mCPU, {key}", NODE + FIND),
        (_, "keys" | "values") if coll => format!("{STEP} mCPU, +{STEP} mCPU per entry"),
        (_, "entries") if coll => format!("{STEP} mCPU, +{} mCPU per entry", STEP + PAIR),
        (_, "[Symbol") if map => {
            format!("{} mCPU per entry, a for…of's turn or a spread's, as its pair is made", STEP + PAIR)
        }
        (_, "[Symbol") if coll => format!("{STEP} mCPU per entry, a for…of's turn or a spread's"),
        ("Set", "add") => {
            format!("{} mCPU, {key}; for a key not there, extras: kept change, keeping; and {grows}", NODE + PUT)
        }
        ("Map", "set") => format!("{} mCPU, {key}; extras: kept change, keeping; for a new key, {grows}", NODE + PUT),
        (_, "delete") if coll => {
            format!("{} mCPU, {key}; where it was there, extras: kept change; and {packs}", NODE + FIND)
        }
        (_, "clear") if coll => {
            format!(
                "{} mCPU, +{STEP} mCPU per entry and per one deleted since it last grew; extras: kept change",
                2 * STEP
            )
        }
        ("SetConstructor", "new") => format!(
            "{STEP} mCPU, +{ENTRY} mCPU per entry given, {key}; given a Map, +{PAIR} mCPU more per entry, as its \
             pair is made"
        ),
        ("MapConstructor", "new") => format!("{STEP} mCPU, +{ENTRY} mCPU per entry given, {key}"),
        ("Math", _) => mcpu(NODE),
        _ => panic!(
            "language.d.ts's {ty}.{name}: no cost in docs.rs: say what it costs there, or move it after \
             {TS_ONLY_PART:?}"
        ),
    })
}

/// `text` as lines of at most `width` characters, words kept whole.
fn wrap(text: &str, width: usize) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut line = String::new();
    for w in text.split_whitespace() {
        if !line.is_empty() && line.len() + 1 + w.len() > width {
            out.push(std::mem::take(&mut line));
        }
        if !line.is_empty() {
            line.push(' ');
        }
        line.push_str(w);
    }
    if !line.is_empty() {
        out.push(line);
    }
    out
}

/// A doc's text lines, without its `/**`, `*/` and ` * `.
fn doc_text(lines: &[String]) -> Vec<String> {
    if lines.len() == 1 {
        let l = lines[0].trim();
        return vec![l.trim_start_matches("/**").trim_end_matches("*/").trim().to_owned()];
    }
    lines[1..lines.len() - 1]
        .iter()
        .map(|l| {
            let l = l.trim_start();
            l.strip_prefix("* ").or_else(|| l.strip_prefix('*')).unwrap_or(l).to_owned()
        })
        .collect()
}

/// The doc of a member at `indent` of `text`'s lines, `cost` its cost line, or the whole of it where `whole`.
fn doc(indent: usize, text: Vec<String>, cost: Option<&str>, whole: Option<&str>) -> Vec<String> {
    let pad = " ".repeat(indent);
    let lines: Vec<String> = match whole {
        Some(w) => wrap(w, WIDTH - indent - 3),
        None => {
            // Its words but the cost line and what goes on from it, to the next tag.
            let mut kept = Vec::new();
            let mut in_cost = false;
            for l in text {
                if l.starts_with("@cost") {
                    in_cost = true;
                } else if l.starts_with('@') {
                    in_cost = false;
                }
                if !in_cost {
                    kept.push(l);
                }
            }
            if let Some(c) = cost {
                kept.extend(wrap(&format!("@cost {c}"), WIDTH - indent - 3));
            }
            kept
        }
    };
    if lines.len() == 1 && indent + 4 + lines[0].len() + 3 <= WIDTH {
        return vec![format!("{pad}/** {} */", lines[0])];
    }
    let mut out = vec![format!("{pad}/**")];
    out.extend(lines.iter().map(|l| if l.is_empty() { format!("{pad} *") } else { format!("{pad} * {l}") }));
    out.push(format!("{pad} */"));
    out
}

/// The member a line declares, at `indent`: its name.
fn member(line: &str, indent: usize) -> Option<&str> {
    let rest = line.strip_prefix(&" ".repeat(indent))?;
    if rest.starts_with(' ') {
        return None;
    }
    let rest = rest.strip_prefix("readonly ").unwrap_or(rest);
    let end = rest.find(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))?;
    let name = &rest[..end];
    let next = rest[end..].chars().next()?;
    (!name.is_empty() && matches!(next, '(' | '<' | ':' | '?')).then_some(name)
}

/// How far `s` opens brackets: its `(`, `{`, `[` and `<` less its closers, arrows aside.
fn depth(s: &str) -> i32 {
    let s = s.replace("=>", "");
    s.chars()
        .map(|c| match c {
            '(' | '{' | '[' | '<' => 1,
            ')' | '}' | ']' | '>' => -1,
            _ => 0,
        })
        .sum()
}

/// The start of the doc just above line `at`: None when there is none.
fn doc_above(lines: &[String], at: usize) -> Option<usize> {
    let above = lines.get(at.checked_sub(1)?)?;
    if !above.trim_end().ends_with("*/") {
        return None;
    }
    (0..at).rev().find(|&i| lines[i].trim_start().starts_with("/**"))
}

/// bot.d.ts as it should be: each host read's and command's doc with its cost line, and `bot.cpu`'s the budget.
fn costed(src: &str) -> String {
    let lines: Vec<String> = src.lines().map(str::to_owned).collect();
    let mut out: Vec<String> = Vec::new();
    // The type whose body the line is in ("" at the top level, "Bot.cpu" in `bot.cpu`), and its members' indent.
    let mut ty = String::new();
    let mut indent = 0;
    let mut i = 0;
    while i < lines.len() {
        let line = &lines[i];
        let t = line.trim_start();
        if indent == 0 || line.len() - t.len() <= indent {
            if let Some(rest) = line.strip_prefix("interface ").or_else(|| line.strip_prefix("declare interface ")) {
                ty = rest.split(|c: char| !(c.is_ascii_alphanumeric() || c == '_')).next().unwrap_or("").to_owned();
                indent = 4;
                out.push(line.clone());
                i += 1;
                continue;
            }
            if line == "}" {
                (ty, indent) = (String::new(), 0);
            } else if ty == "Bot.cpu" && line == "    };" {
                (ty, indent) = ("Bot".to_owned(), 4);
            }
        }
        let name = if ty.is_empty() {
            line.strip_prefix("declare function ").and_then(|r| r.split(['(', '<']).next())
        } else if !t.starts_with("//") && !t.starts_with('*') && !t.starts_with("/*") {
            member(line, indent)
        } else {
            None
        };
        let Some(name) = name else {
            out.push(line.clone());
            i += 1;
            continue;
        };
        // The declaration: to its `;`, or the `{` of `bot.cpu`'s methods.
        let mut end = i;
        let mut open = depth(line);
        let nested = ty == "Bot" && name == "cpu";
        while !nested && (open > 0 || !lines[end].trim_end().ends_with(';')) && end + 1 < lines.len() {
            end += 1;
            open += depth(&lines[end]);
        }
        let decl = lines[i..=end].join("\n");
        let c = cost(&ty, name, &decl);
        let whole = nested.then(budget);
        if c.is_some() || whole.is_some() {
            let from = doc_above(&lines, i);
            let text = from.map_or(Vec::new(), |f| doc_text(&lines[f..i]));
            if let Some(f) = from {
                out.truncate(out.len() - (i - f));
            }
            let at = if ty.is_empty() { 0 } else { indent };
            out.extend(doc(at, text, c.as_deref(), whole.as_deref()));
        }
        if nested {
            out.push(line.clone());
            (ty, indent) = ("Bot.cpu".to_owned(), 8);
            i += 1;
            continue;
        }
        out.extend(lines[i..=end].iter().cloned());
        i = end + 1;
    }
    out.join("\n") + "\n"
}

/// language.d.ts's header note, as `//` lines: `@cost`'s line, then each extra as an item.
fn language_header() -> Vec<String> {
    let (lead, extras) = language();
    let mut out: Vec<String> = wrap(&format!("@cost {lead}"), WIDTH - 3)
        .into_iter()
        .enumerate()
        .map(|(k, l)| if k == 0 { format!("// {l}") } else { format!("//   {l}") })
        .collect();
    for x in extras {
        out.extend(
            wrap(&x, WIDTH - 7)
                .into_iter()
                .enumerate()
                .map(|(k, l)| if k == 0 { format!("//   - {l}") } else { format!("//     {l}") }),
        );
    }
    out
}

/// language.d.ts as it should be: its header note after its header, and each member's line, up to the part only
/// TypeScript reads.
fn languaged(src: &str) -> String {
    let lines: Vec<String> = src.lines().map(str::to_owned).collect();
    let mut out: Vec<String> = Vec::new();
    let header = language_header();
    let mut placed = false;
    let mut ts_only = false;
    let mut ty = String::new();
    let mut i = 0;
    while i < lines.len() {
        let line = &lines[i];
        if line.starts_with("// @cost") {
            if out.last().is_some_and(|l| l == "//") {
                out.pop();
            }
            i += 1;
            while i < lines.len() && lines[i].starts_with("//   ") {
                i += 1;
            }
            continue;
        }
        if !placed && !line.starts_with("//") {
            // After the header's last line, before the blank line that ends it.
            if out.last().is_some_and(|l| l.is_empty()) {
                out.pop();
            }
            out.push("//".to_owned());
            out.extend(header.iter().cloned());
            out.push(String::new());
            placed = true;
            if line.is_empty() {
                i += 1;
                continue;
            }
        }
        ts_only |= line == TS_ONLY_PART;
        if let Some(rest) = line.strip_prefix("interface ") {
            ty = rest.split(|c: char| !c.is_ascii_alphanumeric()).next().unwrap_or("").to_owned();
        } else if line == "}" {
            ty.clear();
        }
        let name = match line.strip_prefix("    ") {
            _ if ts_only => None,
            _ if ty.is_empty() => line
                .strip_prefix("declare const ")
                .or_else(|| line.strip_prefix("declare var "))
                .and_then(|r| r.split(':').next()),
            Some(r) if r.starts_with("new <") || r.starts_with("new(") => Some("new"),
            Some(r) if r.starts_with("[Symbol.iterator]") => Some("[Symbol"),
            Some(r) if r.trim_start_matches("readonly ").starts_with("[n: number]") => Some("[n"),
            _ => member(line, 4),
        };
        if let Some(c) = name.and_then(|n| language_cost(&ty, n)) {
            let from = doc_above(&lines, i);
            let text = from.map_or(Vec::new(), |f| doc_text(&lines[f..i]));
            if let Some(f) = from {
                out.truncate(out.len() - (i - f));
            }
            out.extend(doc(if ty.is_empty() { 0 } else { 4 }, text, Some(&c), None));
        }
        out.push(line.clone());
        i += 1;
    }
    out.join("\n") + "\n"
}

/// Checks `file` against what `make` makes of it, or writes that where `DOCS=write`.
fn check(file: &str, make: fn(&str) -> String) {
    let path = format!("{SCRIPTS}/{file}");
    let src = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path}: {e}"));
    let want = make(&src);
    if std::env::var("DOCS").as_deref() == Ok("write") {
        if want != src {
            std::fs::write(&path, &want).unwrap_or_else(|e| panic!("{path}: {e}"));
        }
        return;
    }
    if want != src {
        let (a, b): (Vec<_>, Vec<_>) = (src.lines().collect(), want.lines().collect());
        let at = a.iter().zip(&b).position(|(x, y)| x != y).unwrap_or(a.len().min(b.len()));
        let show = |l: &[&str]| l[at..(at + 6).min(l.len())].join("\n");
        panic!(
            "{file}'s cost lines are not api.rs's from line {}: DOCS=write cargo test --test docs\n--- the file\n{}\n--- \
             api.rs's\n{}",
            at + 1,
            show(&a),
            show(&b)
        );
    }
}

#[test]
fn every_host_read_and_command_says_its_cost_as_the_table_has_it() {
    check("bot.d.ts", costed);
}

#[test]
fn the_language_says_what_scales_with_length() {
    check("language.d.ts", languaged);
}

/// What `costed` writes, on a few lines of each kind.
#[test]
fn a_cost_line_goes_in_its_members_doc() {
    let src = "interface Bot {
    readonly x: number;
    /** The skill's level now. */
    level(skill: Skill): number;
    /**
     * The next step.
     * @cost 1 CPU
     */
    route(x: number, y: number): RouteStep | undefined;
    readonly cpu: {
        used(): number;
    };
    // The commands.

    walk(x: number, y: number): Action;
}
";
    let want = format!(
        "interface Bot {{
    /** @cost 70 mCPU */
    readonly x: number;
    /**
     * The skill's level now.
     * @cost 70 mCPU
     */
    level(skill: Skill): number;
    /**
     * The next step.
{}
     */
    route(x: number, y: number): RouteStep | undefined;
{}
    readonly cpu: {{
        /** @cost 14 mCPU */
        used(): number;
    }};
    // The commands.

    /** @cost 1498 mCPU */
    walk(x: number, y: number): Action;
}}
",
        wrap(&format!("@cost {}", route()), WIDTH - 7)
            .iter()
            .map(|l| format!("     * {l}"))
            .collect::<Vec<_>>()
            .join("\n"),
        doc(4, Vec::new(), None, Some(&budget())).join("\n"),
    );
    assert_eq!(costed(src), want);
    assert_eq!(costed(&want), want, "written once, the same again");
    assert!(route().starts_with("350 mCPU when following its route"), "{}", route());
    assert!(
        route().contains("168 CPU when it plans a new route") && route().contains("never more than 168 CPU a call")
    );
    assert!(budget().contains("earns 42 CPU a tick") && budget().contains("holds 336 CPU"), "{}", budget());
}

/// A member with no cost here stops the check, in either file: it is never left without a line.
#[test]
#[should_panic(expected = "bot.swim: no fact of api.rs")]
fn a_bot_member_without_a_cost_stops_it() {
    costed("interface Bot {\n    readonly swim: number;\n}\n");
}

#[test]
#[should_panic(expected = "Npc.wanders: no fact of api.rs")]
fn a_host_member_without_a_fact_stops_it() {
    costed("interface Npc {\n    readonly wanders: number;\n}\n");
}

#[test]
#[should_panic(expected = "Plans.next: no cost in docs.rs")]
fn a_new_type_without_costs_stops_it() {
    costed("interface Plans {\n    next(): number;\n}\n");
}

#[test]
#[should_panic(expected = "language.d.ts's Map.upsert: no cost in docs.rs")]
fn a_language_member_without_a_cost_stops_it() {
    languaged("// A header.\n\ninterface Map<K, V> {\n    upsert(key: K): void;\n}\n");
}

#[test]
fn what_only_typescript_reads_has_no_line() {
    let src = format!("// A header.\n\n{TS_ONLY_PART}\n\ninterface Iterator<T> {{\n    next(): T;\n}}\n");
    let out = languaged(&src);
    assert!(!out.contains("    /** @cost"), "{out}");
}

#[test]
fn units_read_as_mcpu_below_a_cpu_and_cpu_to_a_tenth_from_there() {
    assert_eq!(cpu(150), "150 mCPU");
    assert_eq!(cpu(999), "999 mCPU");
    assert_eq!(cpu(1000), "1 CPU");
    assert_eq!(cpu(2400), "2.4 CPU");
    assert_eq!(cpu(ROUTE_PLAN + 1), "168 CPU");
    assert_eq!(cpu(EARN), "42 CPU");
}

#[test]
fn the_tables_json_is_the_table() {
    let j: serde_json::Value = serde_json::from_str(&costs_json()).expect("JSON");
    assert_eq!(j["unitsPerCpu"], UNITS_PER_CPU);
    assert_eq!(j["earn"], EARN);
    assert_eq!(j["bucket"], BUCKET);
    assert_eq!(j["budget"], BUDGET);
    assert_eq!((BUCKET, BUDGET), (8 * EARN, 8 * EARN));
    assert_eq!(j["routePlan"], ROUTE_PLAN);
    for &n in Name::ALL {
        let want = host_cost(n);
        assert_eq!(j["hostCosts"].get(n.as_str()).and_then(|v| v.as_u64()).unwrap_or(0), want as u64, "{}", n.as_str());
    }
}
