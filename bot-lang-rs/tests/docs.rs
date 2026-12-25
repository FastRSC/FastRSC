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

/// Units as a script's author reads them (the lab's game/cpu.ts `cpu`): whole CPU, a unit each, its thousands grouped.
fn cpu(units: u32) -> String {
    let digits = units.to_string();
    let mut grouped = String::new();
    for (i, d) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            grouped.push(',');
        }
        grouped.push(d);
    }
    format!("{grouped} CPU")
}

/// An amount the docs give as about so much: `cpu`, to the hundred.
fn about(units: u32) -> String {
    cpu((units + 50) / 100 * 100)
}

/// A bot's fact's cost: its node and the host's, `BOT_ASK` with it where its question is kept (api.rs `ask_cost`).
fn fact(name: &str) -> u32 {
    NODE + Name::of(name).map_or(0, |n| ask_cost(n, false))
}

/// The facts of `bot` that answer a list.
const BOT_LISTS: &[&str] = &["inventory", "worn", "menu", "messages", "privateMessages", "tradeRequests"];

/// The facts of `bot` that list what it sees, read from the view's tables (api.rs `VIEW_CELL`).
const VIEW_LISTS: &[&str] = &["scenery", "walls", "npcs", "players", "groundItems"];

/// The facts of `bot` that look a tile up in the view's tables.
const VIEW_ATS: &[&str] = &["sceneryAt", "wallsAt", "npcsAt", "groundItemsAt", "playersAt"];

/// The facts of `bot` that take one def or a list of them.
const BOT_DEFS: &[&str] =
    &["item", "count", "wearing", "banked", "nearestScenery", "nearestWall", "nearestNpc", "nearestGroundItem"];

/// The facts of what the bot sees and of defs that answer a list.
const MEMBER_LISTS: &[&str] = &["commands", "gives", "gives2", "tiles", "theirs", "ours"];

/// The types whose properties and methods are the host's to answer: defs, their lookups, what the bot sees, its slots,
/// a route's steps and their tiles, the trade, its requests and its items, and private messages.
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
    "RouteUseOnItem",
    "RouteBuy",
    "TradeRequest",
    "TradeWindow",
    "TradeItem",
    "PrivateMessage",
];

/// The types of `HOST_TYPES` that are defs and their lookups, whose facts the host answers as data: the others are the
/// host's things (handles), a fact of which asked of the host costs `MEMBER_ASK` more.
const DEF_TYPES: &[&str] = &["ItemDef", "NpcDef", "SceneryDef", "WallDef", "PrayerDef", "SpellDef", "Defs"];

/// Whether a fact of `ty` is a thing's (a handle's), asked of the host as `member`.
fn thing(ty: &str) -> bool {
    HOST_TYPES.contains(&ty) && !DEF_TYPES.contains(&ty)
}

/// A fact of `ty`'s cost asked of the host: its node and the host's, and `MEMBER_ASK` for a thing's, `BOT_ASK` for the
/// bot's (api.rs `ask_cost`); a def's, its node and `host_cost`.
fn fact_of(ty: &str, name: &str) -> u32 {
    match Name::of(name) {
        Some(n) if DEF_TYPES.contains(&ty) => NODE + host_cost(n),
        Some(n) => NODE + ask_cost(n, thing(ty)),
        None => NODE,
    }
}

/// What each item of an answered list adds.
fn per_answer() -> String {
    format!("+{} per item answered", cpu(ANSWER_ITEM))
}

fn answered(base: u32) -> String {
    format!("{}, +{} per item answered", cpu(base), cpu(ANSWER_ITEM))
}

fn given(base: u32) -> String {
    format!("{}, +{} per def in a list given", cpu(base), cpu(ARG_ITEM))
}

/// What reading the view's tables adds: the cells read and the things in them.
fn read_cells() -> String {
    format!("+{} per cell of 8 tiles read (25 at most) and +{} per thing in them", cpu(VIEW_CELL), cpu(VIEW_ITEM))
}

/// The `nearest*` that take defs; `nearestPlayer` takes none.
const NEAREST: &[&str] = &["nearestScenery", "nearestWall", "nearestNpc", "nearestGroundItem"];

/// A `nearest*`'s cost asked other than again in the tick: its fact's and `NEAREST_FRESH`, the cells it reads, and its
/// search's work (api.rs `nearest_units`): `nearestScenery`'s and `nearestWall`'s read off their sites' baked
/// distances, a term each, the others' the near search's flood, which grows with the distance it searches.
fn nearest(name: &str) -> String {
    let fresh = cpu(fact(name) + NEAREST_FRESH);
    let sited = match name {
        "nearestScenery" => Some("scenery"),
        "nearestWall" => Some("wall"),
        _ => None,
    };
    if let Some(thing) = sited {
        let term = |work: u32| cpu(nearest_units(work as u64));
        format!(
            "{fresh}, +{} per {thing} of `defs` in view, +{} per one near enough that its distances are read, +{} \
             per tile of the walk to the nearest, {}",
            term(NEAREST_SITE_TARGET),
            term(NEAREST_SITE_LOOKUP),
            term(NEAREST_WALK_TILE),
            read_cells()
        )
    } else {
        format!(
            "{fresh} + the search's work, which grows with the distance it searches (~{} for a whole \
             {NEAREST_STEPS}-step search), {}",
            about(NEAREST_FLOOD_WORK),
            read_cells()
        )
    }
}

/// A `nearest*`'s cost: as `nearest` has it, and its fact's alone when the same question is asked again in the tick,
/// which answers as it did (the engine's host.rs).
fn nearest_asked(name: &str) -> String {
    format!("{}; {} asked again this tick", nearest(name), cpu(fact(name)))
}

/// `bot.seenBy`'s work beside its cost, as sight.rs charges it.
fn sight() -> String {
    format!(
        "{}, +{} per NPC in view and group of options, +{} per tile and NPC that passes them, +{} per sight walk, \
         +{} per item of a list given",
        read_cells(),
        cpu(SIGHT_TEST),
        cpu(SIGHT_TEST),
        cpu(SIGHT_WALK),
        cpu(ARG_ITEM)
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
         a call. A tile a walk of {NEAR_WALK} steps reaches needs no new route; one within {NEAR_WALK} tiles that \
         no such walk reaches is planned the call after, the call that looked for the walk answering a wait at a \
         step's cost.",
        cpu(again),
        cpu(step),
        about(ROUTE_STEP_WORK),
        cpu(ROUTE_PLAN),
        cpu(step),
        cpu(ROUTE_PLAN),
    )
}

/// `bot.cpu`'s doc: the budget.
fn budget() -> String {
    format!(
        "The CPU this tick may spend. A CPU is about a third of a nanosecond of the reference machine's work, \
         whatever machine runs the bot. A bot earns {} a tick it runs, into a bucket that holds {}, a new \
         character's full; a tick spends what the bucket holds, {} at most, its routes too. The first question a tick \
         asks of the game costs {} more, once a tick: the bot's state read cold. A tick that would spend more is \
         stopped and undone, and the bot sits out until its bucket holds {}; stopped again then, the script stops. \
         Neither method wakes the script, but `remaining` when its answer changes.",
        cpu(EARN),
        cpu(BUCKET),
        cpu(BUDGET),
        cpu(TICK_FEE),
        cpu(BUCKET),
    )
}

/// A `bot.packet` call's cost: `bot.logout()`'s and its command's bytes (api.rs `command_cost`), and what its lists and
/// texts add, their items `ARG_ITEM` each, nested ones too, and their bytes `PACKET_BYTE` each.
fn packet(name: &str) -> String {
    let c = Command::of(&format!("packet.{name}")).unwrap_or_else(|| panic!("bot.packet.{name}: no command of api.rs"));
    let base = NODE + command_cost(c);
    let text = format!("+{} per UTF-8 byte of", cpu(PACKET_BYTE));
    match name {
        "walk" | "walkToEntity" => {
            format!("{}, +{} per step", cpu(base), cpu(PACKET_STEP_BYTES * PACKET_BYTE + 3 * ARG_ITEM))
        }
        "tradeOffer" | "duelOffer" => {
            format!("{}, +{} per item", cpu(base), cpu(PACKET_OFFER_BYTES * PACKET_BYTE + 4 * ARG_ITEM))
        }
        "appearance" => cpu(base + 10 * ARG_ITEM),
        // "cancel", the client's own text, in place of a PIN's 4 digits.
        "bankPin" => format!("{}, +{} with no PIN", cpu(base), cpu(2 * PACKET_BYTE)),
        "sleepWord" => format!("{}, {text} the word", cpu(base)),
        "chat" | "command" => format!("{}, {text} the line", cpu(base)),
        "privateMessage" => format!("{}, {text} the name and the line", cpu(base)),
        _ if name.starts_with("friend") || name.starts_with("ignore") => format!("{}, {text} the name", cpu(base)),
        _ => cpu(base),
    }
}

/// Whether the compiler answers a def's fact in place where the script names the def (compile's api.rs
/// `DefTable::known`, build.rs `facts`).
fn known(ty: &str, name: &str) -> bool {
    let facts: &[&str] = match ty {
        "ItemDef" => &["stackable", "members", "wearable", "value", "wieldLevel", "wieldSkill", "heals"],
        "NpcDef" => &["attack", "strength", "defense", "hits", "combatLevel"],
        "SceneryDef" => &["width", "height"],
        "PrayerDef" | "SpellDef" => &["level"],
        "WallDef" => &[],
        _ => return false,
    };
    name == "id" || name == "name" || facts.contains(&name)
}

/// The types of bot.d.ts that only TypeScript reads: a script names none of their members.
const TS_ONLY: &[&str] = &["Skills", "Command", "DoneType", "SeenByOptions", "PlayerFilters", "Bank", "BankArea", "Loadout"];

/// The cost line of `name`, a member of `ty` declared as `decl` ("" for a function); None for `bot.cpu`, whose doc is
/// the budget, and the members of `TS_ONLY`'s types.
fn cost(ty: &str, name: &str, decl: &str) -> Option<String> {
    let method = decl.trim_start().trim_start_matches("readonly ").starts_with(&format!("{name}("))
        || decl.trim_start().starts_with(&format!("{name}<"));
    let line = match ty {
        "Bot" => Some(match name {
            "cpu" | "packet" => return None,
            "route" => route(),
            "setStatus" => format!("{}, +{} per value", cpu(NODE + NOTE), cpu(NOTE_HOLE)),
            "log" => format!("{}, +{} per value", cpu(NODE + NOTE + LOG_ENTRY), cpu(NOTE_HOLE)),
            "heardAt" => format!(
                "{}, +{} per line looked through and +{} per {} bytes of them, the lines heard since the text was \
                 last asked; for a text not among the last {} asked, every line and +{}",
                cpu(fact(name)),
                cpu(HEARD_LINE),
                cpu(HEARD_SCAN),
                1 << TEXT_SHIFT,
                HEARD_TEXTS,
                cpu(HEARD_FRESH)
            ),
            "seenBy" if decl.contains("tiles:") => {
                format!("{}, +{} per tile, {}", cpu(fact("seenBy")), cpu(3 * ARG_ITEM + ANSWER_ITEM), sight())
            }
            "seenBy" => format!("{}, {}", cpu(fact("seenBy")), sight()),
            "ensureLoadout" => format!(
                "{}, +{} per band, +{} per item it names, +{} per bank listed, +{} per item carried, worn and, at the \
                 open bank, banked, +{} per command it makes, +{} per NPC in view at the bank; on the way to the bank \
                 as `bot.route`, beside its own",
                cpu(NODE + command_cost(Command::EnsureLoadout)),
                cpu(LOADOUT_BAND),
                cpu(LOADOUT_REF),
                cpu(LOADOUT_BANK),
                cpu(LOADOUT_ITEM),
                cpu(LOADOUT_PACKET),
                cpu(VIEW_ITEM)
            ),
            "openBank" => format!(
                "{}, +{} per bank listed, +{} per NPC in view at the bank; on the way to the bank as `bot.route`, \
                 beside its own",
                cpu(NODE + command_cost(Command::OpenBank)),
                cpu(LOADOUT_BANK),
                cpu(VIEW_ITEM)
            ),
            "openShop" => format!(
                "{}, +{} per keeper listed, and the keeper's `nearestNpc` when it looks for one",
                cpu(NODE + command_cost(Command::OpenShop)),
                cpu(ARG_ITEM)
            ),
            "walkTo" => format!(
                "{} standing on the tile; else {}, +{} per packet it sends, and the step's work as `bot.route` \
                 charges it beyond its own",
                cpu(NODE + command_cost(Command::WalkTo)),
                cpu(NODE + command_cost(Command::WalkTo) + host_cost(Name::Route)),
                cpu(LOADOUT_PACKET)
            ),
            "walk" if decl.contains("tiles:") => {
                format!("{}, +{} per tile", cpu(NODE + command_cost(Command::Walk)), cpu(ARG_ITEM))
            }
            _ if method && let Some(c) = Command::of(name) => cpu(NODE + command_cost(c)),
            "reachable" => format!("{} + the search's work", cpu(fact(name))),
            "nearestPlayer" => nearest_asked(name),
            "players" if decl.contains("filters:") => format!(
                "{}, {}, {}, +{} per filter given and player it tests ({} for `notFriends`, {} against a list of more \
                 than {} names, {} for a line of fire from or to a tile outside the Wilderness), +{} per name of \
                 `nameIn` and `nameNotIn`, +{} per player sorted",
                cpu(fact(name)),
                if decl.contains("names:") {
                    format!("+{} per name given", cpu(ARG_ITEM + VIEW_AT))
                } else {
                    read_cells()
                },
                per_answer(),
                cpu(PLAYER_TEST),
                cpu(PLAYER_FRIEND),
                cpu(PLAYER_NAMES_LARGE),
                PLAYER_NAMES_SMALL,
                cpu(PLAYER_LINE_WALK),
                cpu(ARG_ITEM + PLAYER_NAME),
                cpu(PLAYER_SORTED)
            ),
            "players" if decl.contains("names:") => {
                format!("{}, +{} per name given, {}", cpu(fact(name)), cpu(ARG_ITEM + VIEW_AT), per_answer())
            }
            _ if VIEW_LISTS.contains(&name) && (decl.contains("indices") || decl.contains("names")) => format!(
                "{}, +{} per {} given and per item answered",
                cpu(fact(name)),
                cpu(ARG_ITEM),
                if name == "npcs" { "index" } else { "name" }
            ),
            _ if VIEW_LISTS.contains(&name) && decl.contains("?: OneOrMany") => format!(
                "{}, {}, {}, +{} per def in a list given",
                cpu(fact(name)),
                read_cells(),
                per_answer(),
                cpu(ARG_ITEM)
            ),
            _ if VIEW_LISTS.contains(&name) => format!("{}, {}, {}", cpu(fact(name)), read_cells(), per_answer()),
            "sceneryAt" => format!(
                "{}, +{} per thing on the tile, +{} per def in a list given",
                cpu(fact(name)),
                cpu(VIEW_ITEM),
                cpu(ARG_ITEM)
            ),
            "playersAt" => {
                format!("{}, +{} per thing on the tile, {}", cpu(fact(name)), cpu(VIEW_ITEM), per_answer())
            }
            _ if VIEW_ATS.contains(&name) => format!(
                "{}, +{} per thing on the tile, {}, +{} per def in a list given",
                cpu(fact(name)),
                cpu(VIEW_ITEM),
                per_answer(),
                cpu(ARG_ITEM)
            ),
            "npc" | "player" => cpu(NODE + VIEW_AT),
            "memory" => bot_memory(),
            "worldMemory" => format!("{}; its objects as bot.memory's", cpu(NODE)),
            "userMemory" => cpu(NODE),
            "nearestGroundItem" => format!(
                "{}, +{} per def in a list given, +{} per item carried with `fits` and a full pack",
                nearest_asked(name),
                cpu(ARG_ITEM),
                cpu(VIEW_ITEM)
            ),
            "freeTileBeside" => format!("{}, +{} per NPC in view where NPCs block", cpu(fact(name)), cpu(VIEW_ITEM)),
            _ if NEAREST.contains(&name) => {
                format!("{}, +{} per def in a list given", nearest_asked(name), cpu(ARG_ITEM))
            }
            _ if BOT_LISTS.contains(&name) => answered(fact(name)),
            _ if BOT_DEFS.contains(&name) => given(fact(name)),
            _ => {
                assert!(Name::of(name).is_some(), "bot.{name}: no fact of api.rs");
                cpu(fact(name))
            }
        }),
        "Bot.cpu" | "Tick" => Some(cpu(NODE)),
        "BotPacket" => Some(packet(name)),
        "UserMemory" | "MemoryRequest" => memory_cost(ty, name, decl),
        "" if let Some(c) = Command::of(name) => Some(cpu(NODE + command_cost(c))),
        "" => Some(match name {
            "list" => cpu(NODE),
            // A note is written as a template writes it (run.rs `done`).
            // The condition that led to a warning is the trace's words, read as it read and charged nothing.
            "done" if decl.contains("DoneType") => {
                format!("{}, +{STEP} CPU per {} characters of `why`", cpu(NODE), 1 << TEXT_SHIFT)
            }
            "done" => format!("{}, +{STEP} CPU per {} characters of the note", cpu(NODE), 1 << TEXT_SHIFT),
            _ => panic!("{name}: no cost in docs.rs: say what it costs there"),
        }),
        _ if TS_ONLY.contains(&ty) => None,
        _ if HOST_TYPES.contains(&ty) => Some(match name {
            "byId" | "byName" => cpu(NODE + FACT),
            "kind" if !ty.starts_with("Route") => cpu(NODE + KIND),
            _ if known(ty, name) => format!(
                "{}; {} of a def written in place (`ItemId.SHARK`) where every realm has it alike",
                cpu(fact_of(ty, name)),
                cpu(NODE)
            ),
            _ if MEMBER_LISTS.contains(&name) => answered(fact_of(ty, name)),
            "sees" => format!("{}, +{} for its sight walk", cpu(fact_of(ty, name)), cpu(SIGHT_TEST + SIGHT_WALK)),
            _ => {
                assert!(Name::of(name).is_some(), "{ty}.{name}: no fact of api.rs");
                cpu(fact_of(ty, name))
            }
        }),
        _ => panic!("{ty}.{name}: no cost in docs.rs: say what it costs there, or name {ty} in TS_ONLY"),
    };
    line.map(|l| asked_again_line(ty, name, decl, l))
}

/// A fact's line with its price asked again in the tick, of the same arguments, where that is less than its own
/// (api.rs `again_cost`); a `nearest*`'s line says it already.
fn asked_again_line(ty: &str, name: &str, decl: &str, line: String) -> String {
    let fact = ty == "Bot" || HOST_TYPES.contains(&ty);
    let command = decl.trim_start().starts_with(&format!("{name}(")) && Command::of(name).is_some();
    match Name::of(name) {
        Some(n)
            if fact
                && !command
                && !name.starts_with("nearest")
                && asked_again(n)
                && NODE + again_cost(n, again_extra(decl), thing(ty)) < fact_of(ty, name) =>
        {
            format!("{line}; {} asked again this tick", cpu(NODE + again_cost(n, again_extra(decl), thing(ty))))
        }
        _ => line,
    }
}

/// What a fact declared as `decl` adds to its price asked again with all its arguments (asks.rs `again_extra`):
/// `AGAIN_TEXT` a text of them and of its answer, `AGAIN_ARG` another argument. A fixed set's name (`Skill`, `Realm`,
/// src/sets.rs) is no text here: the runtime asks with its id.
fn again_extra(decl: &str) -> u32 {
    let text = |ty: &str| ty.trim().trim_end_matches(';').trim() == "string";
    let (params, answer) = match (decl.find('('), decl.rfind("):")) {
        (Some(open), Some(close)) if open < close => (&decl[open + 1..close], &decl[close + 2..]),
        _ => ("", decl.split_once(':').map_or("", |(_, ty)| ty)),
    };
    let (mut depth, mut from, mut each) = (0, 0, Vec::new());
    for (i, c) in params.char_indices() {
        match c {
            '(' | '<' | '{' | '[' => depth += 1,
            ')' | '>' | '}' | ']' => depth -= 1,
            ',' if depth == 0 => {
                each.push(&params[from..i]);
                from = i + 1;
            }
            _ => {}
        }
    }
    each.push(&params[from..]);
    let args: u32 = each
        .iter()
        .filter(|a| !a.trim().is_empty())
        .map(|a| if a.split_once(':').is_some_and(|(_, ty)| text(ty)) { AGAIN_TEXT } else { AGAIN_ARG })
        .sum();
    args + if text(answer) { AGAIN_TEXT } else { 0 }
}

/// `bot.memory`'s cost, and what a memory's objects cost beside an object's (run.rs `touch`, `entry_saved`,
/// `save_bytes`, `copy_into`, store.rs `movable`).
fn bot_memory() -> String {
    format!(
        "{}; its fields as an object's, and: a field, or a Set's or Map's entry, of a memory set or deleted, \
         +{SAVE_ENTRY} CPU and +{STEP} CPU per {} characters of its key, as it is saved; a list of a memory \
         changed, +{SAVE_LIST} CPU as it is first changed in a tick and +{SAVE_ITEM} CPU per item added, taken off \
         or written, as it is saved; a Set or Map of a memory cleared, or a list of one sorted, reversed, spliced or cut \
         short, +{RESAVE} CPU and +{STEP} CPU per {ITEM_BYTES} bytes it held, as it is saved again; each value \
         written, +{STEP} CPU per {} bytes of it as saved, whether it was there already or not; a value put in, \
         +{KEEP_LIST} CPU per object it moves in and +{STEP} CPU per item; one of another memory, copied first, \
         +{COPY_OBJECT} CPU per object and +{STEP} CPU per item",
        cpu(NODE),
        1 << TEXT_SHIFT,
        1 << SAVE_SHIFT
    )
}

/// `bot.userMemory`'s methods' costs (mem.rs, memrun.rs): a key found as a Map's, a value copied in or out by its
/// bytes as saved, a request sent.
fn memory_cost(ty: &str, name: &str, decl: &str) -> Option<String> {
    let key = format!("+{STEP} CPU per {} characters of the key", 1 << (TEXT_SHIFT - 1));
    let copy = |each: bool| {
        format!(
            "copying {} in: +{STEP} CPU, +{STEP} CPU per value it holds, +{COPY_OBJECT} CPU per list, Set or Map, \
             +{STEP} CPU per {} bytes as saved",
            if each { "each value" } else { "the value" },
            1 << COPY_SHIFT,
        )
    };
    let read = format!(
        "copying the value out: +{STEP} CPU, +{READ_VALUE} CPU per value it holds, +{READ_TEXT} CPU more per text, \
         +{READ_OBJECT} CPU per list, Set or Map, +{STEP} CPU per {} bytes as saved",
        1 << COPY_SHIFT
    );
    let words = |base: u32, rest: &[&str]| {
        std::iter::once(cpu(base)).chain(rest.iter().map(|s| s.to_string())).collect::<Vec<_>>().join(", ")
    };
    let change = NODE + REQUEST;
    let answered = format!("+{STEP} CPU per key answered and per {} of its characters", 1 << TEXT_SHIFT);
    Some(match (ty, name) {
        ("UserMemory", "has") => words(NODE + FIND, &[&key]),
        ("UserMemory", "get") => words(NODE + FIND, &[&key, &read]),
        ("UserMemory", "keys") => format!("{} CPU, {answered}", 2 * STEP),
        ("UserMemory", "clear") => cpu(change),
        ("UserMemory", "set" | "setIfAbsent") => words(change, &[&key, &copy(false)]),
        ("UserMemory", "getAndSet" | "compareAndSet") => words(change, &[&key, &copy(true)]),
        ("UserMemory", "delete" | "getAndIncrement" | "incrementAndGet" | "getAndAdd") => words(change, &[&key]),
        ("MemoryRequest", "value") => format!("{STEP} CPU; once done, {read}"),
        ("MemoryRequest", "done" | "ok") => cpu(NODE),
        _ => {
            assert!(decl.contains("readonly"), "{ty}.{name}: no cost of memory's");
            cpu(NODE)
        }
    })
}

/// What the extras language.d.ts's lines name cost (run.rs, obj.rs `Keep`): its header, a line and then each extra.
fn language() -> (String, Vec<String>) {
    let text = 1 << TEXT_SHIFT;
    (
        format!(
            "A step is {STEP} CPU: a value read, an operation, a call, a statement, a loop's turn. A member's line \
             is what it costs beside the steps of what it is read on and of its arguments, and names the extras that \
             apply:"
        ),
        vec![
            format!(
                "text: +{STEP} CPU per {text} characters of text written (a template, `+`, a note), compared (the \
                 shorter of two) or kept; a whole number written, +{DIGITS} CPU, one with a fraction, +{}; a list \
                 written, +{STEP} CPU per item.",
                cpu(FRACTION)
            ),
            format!(
                "remainder: `a % b`, +{}, or +{} where the exponent of `a` is more than {REM_NEAR_BITS} \
                 above that of `b` (`a` some 2^{} times `b` or more).",
                cpu(REM),
                cpu(REM_FAR),
                REM_NEAR_BITS + 1
            ),
            format!("first change: a list made this tick, as it is first changed: +{STEP} CPU per item."),
            format!("kept change: a list, Set or Map from an earlier tick, changed: +{KEPT_CHANGE} CPU."),
            format!(
                "object: `{{…}}`, +{LIST} CPU, and each field as it is added. While it has a shape, {MAX_SHAPED} \
                 fields at most none of which was deleted or added by a computed key, a field the code names (`o.x`) \
                 is read for +{FIELD} CPU, written for +{FIELD_SET} and added for +{FIELD_ADD}; else, and by a \
                 computed key \
                 (`o[k]`), with `in` and `delete`, a field is a Map's key: +{FIND} CPU found, +{PUT} CPU added, and \
                 +{STEP} CPU per {} characters of the key. Giving up its shape, +{REHASH} CPU per place of the \
                 index it takes.",
                1 << (TEXT_SHIFT - 1)
            ),
            format!(
                "keeping: what a top-level variable, or a list, Set or Map kept, comes to hold: its text as text; a \
                 list, Set or Map kept for the first time, +{KEEP_LIST} CPU and +{STEP} CPU per item (a Map's \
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
    let key = format!("+{STEP} CPU per {per_key} characters of a text key");
    // An add that grows the index makes it again (run.rs `coll_put`): each place, an entry or one deleted and not yet
    // packed away, and each text key hashed again; one made before the tick is copied whole for undoing (`snapshot`).
    let copied = format!(
        "on one kept from an earlier tick, +{STEP} CPU more per entry and per one deleted, as it is copied to undo"
    );
    let grows = format!(
        "now and then, as its index grows, +{REHASH} CPU per entry and per one deleted since it last grew, and \
         +{STEP} CPU per {per_key} characters of each text key; {copied}"
    );
    // Deleted places come to outnumber the entries: packed away (run.rs `pack`), the delete or clear paying, or the
    // for…of going through it as it ends.
    let packs = format!(
        "now and then, as the deleted outnumber the entries, +{STEP} CPU per entry and per one deleted, and \
         +{STEP} CPU per {per_key} characters of each text key; {copied}; while a for…of goes through it, that \
         for…of pays this as it ends"
    );
    let changes = "extras: first change, kept change";
    Some(match (ty, name) {
        ("", "Infinity") => cpu(NODE),
        ("", "Set" | "Map" | "Math") => return None,
        ("String", "length") => format!("{} CPU, +{STEP} CPU per {} characters", STEP + TEXT_METHOD, 1 << TEXT_SHIFT),
        ("String", "includes" | "indexOf") => format!(
            "{} CPU, +{STEP} CPU per {} characters of the text and per {} of what it seeks",
            STEP + TEXT_METHOD,
            1 << SEARCH_SHIFT,
            1 << (SEARCH_SHIFT - 1)
        ),
        ("ReadonlyArray", "length") | (_, "at") if list => cpu(NODE),
        ("ReadonlyArray", "[n") => cpu(NODE),
        ("Array", "[n") => {
            format!("{STEP} CPU; written (`a[i] = x`), +{STEP} CPU per item it adds past the end; {changes}, keeping")
        }
        (_, "[Symbol") if list => format!("{STEP} CPU per item, a for…of's turn or a spread's"),
        (_, "includes" | "indexOf") if list => {
            format!(
                "{STEP} CPU, +{STEP} CPU per {} items; seeking a text, that times 1 + its characters / 8",
                1 << SCAN_SHIFT
            )
        }
        ("Array", "push" | "unshift") => format!("{STEP} CPU, +{STEP} CPU per item given; {changes}, keeping"),
        ("Array", "pop" | "shift") => format!("{STEP} CPU; {changes}"),
        ("Array", "length") => {
            format!("{STEP} CPU; written (`a.length = n`), +{STEP} CPU per item it cuts off or adds; {changes}")
        }
        ("Array", "splice") => {
            format!("{} CPU, +{STEP} CPU per item from `start` on and per item given; {changes}, keeping", STEP + LIST)
        }
        ("Array", "sort") => format!(
            "{STEP} CPU, +{STEP} CPU per item, and +{SORT_ITEM} CPU per item times the bits of their count \
             (`⌈log2 n⌉`, as many as it passes over them), and each text's text extra that many times; {changes}"
        ),
        ("Array", "reverse") => format!("{STEP} CPU, +{REVERSE_ITEM} CPU per item; {changes}"),
        ("ArrayConstructor", "isArray") => cpu(NODE),
        ("", "Array") => return None,
        (_, "size") if coll => cpu(NODE),
        (_, "has") if coll => format!("{} CPU, {key}", NODE + FIND),
        ("ReadonlyMap", "get") => format!("{} CPU, {key}", NODE + FIND),
        (_, "keys" | "values") if coll => format!("{STEP} CPU, +{STEP} CPU per entry"),
        (_, "entries") if coll => format!("{STEP} CPU, +{} CPU per entry", STEP + PAIR),
        (_, "[Symbol") if map => {
            format!("{} CPU per entry, a for…of's turn or a spread's, as its pair is made", STEP + PAIR)
        }
        (_, "[Symbol") if coll => format!("{STEP} CPU per entry, a for…of's turn or a spread's"),
        ("Set", "add") => {
            format!("{} CPU, {key}; for a key not there, extras: kept change, keeping; and {grows}", NODE + PUT)
        }
        ("Map", "set") => format!("{} CPU, {key}; extras: kept change, keeping; for a new key, {grows}", NODE + PUT),
        (_, "delete") if coll => {
            format!("{} CPU, {key}; where it was there, extras: kept change; and {packs}", NODE + FIND)
        }
        (_, "clear") if coll => {
            format!(
                "{} CPU, +{STEP} CPU per entry and per one deleted since it last grew; extras: kept change",
                2 * STEP
            )
        }
        ("SetConstructor", "new") => format!(
            "{STEP} CPU, +{ENTRY} CPU per entry given, {key}; given a Map, +{PAIR} CPU more per entry, as its \
             pair is made"
        ),
        ("MapConstructor", "new") => format!("{STEP} CPU, +{ENTRY} CPU per entry given, {key}"),
        ("Math", _) => cpu(NODE),
        ("", "Object") => return None,
        ("ObjectConstructor", "keys" | "values") => format!(
            "{STEP} CPU, +{STEP} CPU per field; where a field's name is a whole number, +{STEP} CPU per field \
             times the bits of their count, as they are sorted"
        ),
        ("ObjectConstructor", "entries") => format!(
            "{STEP} CPU, +{} CPU per field; where a field's name is a whole number, +{STEP} CPU per field times \
             the bits of their count, as they are sorted",
            STEP + PAIR
        ),
        ("ObjectConstructor", "assign") => format!(
            "{STEP} CPU, +{STEP} CPU per field copied, and each set as `o[k] = v` sets it, named where the object \
             it is copied from has a shape; extras: object, kept change, keeping"
        ),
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
    /** @cost 420 CPU; 294 CPU asked again this tick */
    readonly x: number;
    /**
     * The skill's level now.
     * @cost 420 CPU
     */
    level(skill: Skill): number;
    /**
     * The next step.
{}
     */
    route(x: number, y: number): RouteStep | undefined;
{}
    readonly cpu: {{
        /** @cost 42 CPU */
        used(): number;
    }};
    // The commands.

    /** @cost 4,494 CPU */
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
    assert!(route().starts_with("1,092 CPU when following its route"), "{}", route());
    assert!(
        route().contains("500,000 CPU when it plans a new route")
            && route().contains("never more than 500,000 CPU a call")
    );
    assert!(budget().contains("earns 125,000 CPU a tick") && budget().contains("holds 1,000,000 CPU"), "{}", budget());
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
fn a_unit_reads_as_a_cpu_whole_its_thousands_grouped() {
    assert_eq!(cpu(0), "0 CPU");
    assert_eq!(cpu(150), "150 CPU");
    assert_eq!(cpu(999), "999 CPU");
    assert_eq!(cpu(1000), "1,000 CPU");
    assert_eq!(cpu(ROUTE_PLAN + 1), "500,001 CPU");
    assert_eq!(cpu(EARN), "125,000 CPU");
    assert_eq!(cpu(1_234_567), "1,234,567 CPU");
    assert_eq!(about(NEAREST_FLOOD_WORK), "189,800 CPU");
}

#[test]
fn the_tables_json_is_the_table() {
    let j: serde_json::Value = serde_json::from_str(&costs_json()).expect("JSON");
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
