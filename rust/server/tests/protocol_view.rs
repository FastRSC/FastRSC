//! The view generators against the Java server's: the scripts `ViewVectorsTest.java` writes from the Java classes
//! (`tests/vectors/protocol/view-<FAMILY>.tsv.gz`, gzipped), each replayed here on the family's generator and one outbox, and
//! every `take` held to the bytes the Java outbox gave.
//!
//! A script is a line a step, its fields tab-separated:
//!
//! - `# ...`: a comment.
//! - `family <FAMILY>` and `frame <version>`: the family, and the client version the outbox is framed for, its ISAAC
//!   keys four zeros.
//! - `world <name> <notes>`: from here on a new generator, `codecs::view_generator(family, notes)`, and a new outbox.
//! - `epoch <n>`: the epoch the update calls are given from here on.
//! - `player <handle> key=value...`: the state of the player the calls name `handle`, as [`ViewPlayer`] gives it from
//!   here on. A line holds only the keys whose values differ from the player line before it, whatever that one's
//!   handle. The keys: `index`; `name` (quoted); `hash`; `appearanceId`; `version`, `skinLimit` and `maxPacket` (the
//!   profile is `ClientProfile::of(version, limits of max_skin_color skinLimit, false)`, whose `max_packet_length`
//!   is `maxPacket`); `admin`; `staff` (`has_elevated_privileges`); `known` (the known player pids); `bubble`;
//!   `damage`; `hp` (`hp_update`); `levels`; `maxLevels`; `chatTo` (`-` for none, `P<index>` a player, `N<index>` an
//!   NPC), `chatMuted` and `chat` (the message quoted, `null` for no line); `x` and `y` (what `in_bounds` tests);
//!   `npcLook` (`impersonating_npc`); `possessing`; `worn`; `hair`, `top` and `trousers` (the shown colours); `skin`
//!   (`shown_skin_colour`: one value for every limit, or a list by limit); `skulled`; `invisible` and `invulnerable`
//!   (`cache_bool` of each with false); `pkMode` (`cache_int("pk_mode", 0)`); `group`; `icon`; `iconAuthentic`;
//!   `combat` (the combat level, or `!` and the class thrown); `clan` (quoted, or `null`); `muted`; `shot` (`-`, or
//!   the victim as `chatTo` names a mob, a colon and the type).
//! - `npc <handle> key=value...`: an NPC, likewise against the NPC line before it: `index`; `damage`; `hits`;
//!   `maxHits`; `chatTo`; `chatMuted`; `chat`; `shot`.
//! - `call <method> <arguments>`: the Java method's name and its arguments in order, without the outbox: a player or
//!   an NPC by its handle, a list in brackets. `playerUpdates` has the viewer, then the bubbles, chats, damages,
//!   projectiles, appearances, first appearances and hp updates; `npcUpdates` the viewer, then the chats, the damaged
//!   and the projectiles.
//! - `!<class>`: the call on the line before threw this in Java. Here it returns a fault of that exception; a call
//!   whose signature has no fault panics instead.
//! - `returns <boolean>`: what the `boundaryRemoved` before it returned.
//! - `deferred [...]`: what the `playerUpdates` before it left deferred, each by its place in the appearances.
//! - `take <hex>`: what the outbox takes here, `-` for nothing.
//!
//! A missing file fails its test.

#![forbid(unsafe_code)]

use fastrsc_prelogin::isaac::Isaac;
use fastrsc_server::Fault;
use fastrsc_server::protocol::client_profile::{ClientProfile, Family, LoginLimits};
use fastrsc_server::protocol::codecs::{self, Framing};
use fastrsc_server::protocol::generator::Generator;
use fastrsc_server::protocol::outbox::Outbox;
use fastrsc_server::protocol::text::Value;
use fastrsc_server::protocol::view_generator::{
    ChatLine, MobKey, PlayerUpdates, Shot, ViewGenerator, ViewNpc, ViewPlayer,
};
use std::collections::HashMap;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::PathBuf;
use std::rc::Rc;

type Fields = HashMap<String, String>;

fn field<'a>(f: &'a Fields, key: &str) -> &'a str {
    f.get(key).unwrap_or_else(|| panic!("a line without {key}, and none before it"))
}

fn int(s: &str) -> i32 {
    s.parse().unwrap_or_else(|e| panic!("{s} is no int: {e}"))
}

fn flag(s: &str) -> bool {
    match s {
        "true" => true,
        "false" => false,
        _ => panic!("{s} is no boolean"),
    }
}

/// A bracketed list's items.
fn items(s: &str) -> Vec<&str> {
    let inner = s.strip_prefix('[').and_then(|s| s.strip_suffix(']')).unwrap_or_else(|| panic!("{s} is no list"));
    inner.split(',').filter(|i| !i.is_empty()).collect()
}

fn ints(s: &str) -> Vec<i32> {
    items(s).into_iter().map(int).collect()
}

/// A quoted string, none for `null`.
fn string(s: &str) -> Option<String> {
    match Value::parse(s) {
        Ok(Value::Str(s)) => Some(s),
        Ok(Value::Null) => None,
        other => panic!("{s} is no string: {other:?}"),
    }
}

/// A mob by its index: `-` for none, `P<index>` a player, `N<index>` an NPC.
fn mob(s: &str) -> Option<MobKey> {
    match s.as_bytes()[0] {
        b'-' => None,
        b'P' => Some(MobKey { npc: false, index: int(&s[1..]) }),
        b'N' => Some(MobKey { npc: true, index: int(&s[1..]) }),
        _ => panic!("{s} names no mob"),
    }
}

struct Line {
    to: Option<MobKey>,
    muted: bool,
    message: String,
}

fn line(f: &Fields) -> Option<Line> {
    string(field(f, "chat")).map(|message| Line {
        to: mob(field(f, "chatTo")),
        muted: flag(field(f, "chatMuted")),
        message,
    })
}

fn chat_line(chat: &Option<Line>) -> ChatLine<'_> {
    let l = chat.as_ref().expect("the script gives this mob no chat line");
    ChatLine { recipient: l.to, muted: l.muted, message: &l.message }
}

/// The victim and the type of `shot`'s value.
fn shot(s: &str) -> Option<(MobKey, i32)> {
    if s == "-" {
        return None;
    }
    let (victim, kind) = s.split_once(':').unwrap_or_else(|| panic!("{s} is no projectile"));
    Some((mob(victim).expect("a projectile's victim"), int(kind)))
}

/// The fault a Java exception of `class` is here.
fn fault(class: &str) -> Fault {
    match class {
        "java.lang.UnsupportedOperationException" => Fault::not_built("divided good and evil skills are not modelled"),
        _ => panic!("no fault for a {class}"),
    }
}

struct Player {
    index: i32,
    name: String,
    hash: i64,
    appearance_id: i32,
    profile: ClientProfile,
    admin: bool,
    staff: bool,
    known: Vec<i32>,
    bubble: i32,
    damage: i32,
    hp: i32,
    levels: Vec<i32>,
    max_levels: Vec<i32>,
    chat: Option<Line>,
    x: i32,
    y: i32,
    npc_look: bool,
    possessing: bool,
    worn: Vec<i32>,
    hair: i32,
    top: i32,
    trousers: i32,
    /// One colour for every limit, or a colour a limit from 0.
    skin: Vec<i32>,
    skulled: bool,
    invisible: bool,
    invulnerable: bool,
    pk_mode: i32,
    group: i32,
    icon: i32,
    icon_authentic: i32,
    combat: Result<i32, String>,
    clan: Option<String>,
    muted: bool,
    shot: Option<(MobKey, i32)>,
}

impl Player {
    fn of(f: &Fields) -> Player {
        let version = int(field(f, "version"));
        let skin_limit = int(field(f, "skinLimit"));
        let profile =
            ClientProfile::of(version, LoginLimits { max_skin_color: skin_limit, ..LoginLimits::NONE }, false)
                .unwrap_or_else(|| panic!("no profile of version {version}"));
        assert_eq!(profile.max_skin_color, skin_limit, "the skin limit of a client of {version}");
        assert_eq!(profile.max_packet_length, int(field(f, "maxPacket")), "the buffer of a client of {version}");
        let skin = field(f, "skin");
        let combat = field(f, "combat");
        Player {
            index: int(field(f, "index")),
            name: string(field(f, "name")).expect("a name"),
            hash: field(f, "hash").parse().expect("a hash"),
            appearance_id: int(field(f, "appearanceId")),
            profile,
            admin: flag(field(f, "admin")),
            staff: flag(field(f, "staff")),
            known: ints(field(f, "known")),
            bubble: int(field(f, "bubble")),
            damage: int(field(f, "damage")),
            hp: int(field(f, "hp")),
            levels: ints(field(f, "levels")),
            max_levels: ints(field(f, "maxLevels")),
            chat: line(f),
            x: int(field(f, "x")),
            y: int(field(f, "y")),
            npc_look: flag(field(f, "npcLook")),
            possessing: flag(field(f, "possessing")),
            worn: ints(field(f, "worn")),
            hair: int(field(f, "hair")),
            top: int(field(f, "top")),
            trousers: int(field(f, "trousers")),
            skin: if skin.starts_with('[') { ints(skin) } else { vec![int(skin)] },
            skulled: flag(field(f, "skulled")),
            invisible: flag(field(f, "invisible")),
            invulnerable: flag(field(f, "invulnerable")),
            pk_mode: int(field(f, "pkMode")),
            group: int(field(f, "group")),
            icon: int(field(f, "icon")),
            icon_authentic: int(field(f, "iconAuthentic")),
            combat: match combat.strip_prefix('!') {
                Some(class) => Err(class.to_string()),
                None => Ok(int(combat)),
            },
            clan: string(field(f, "clan")),
            muted: flag(field(f, "muted")),
            shot: shot(field(f, "shot")),
        }
    }
}

impl ViewPlayer for Player {
    fn index(&self) -> i32 {
        self.index
    }

    fn username(&self) -> &str {
        &self.name
    }

    fn username_hash(&self) -> i64 {
        self.hash
    }

    fn appearance_id(&self) -> i32 {
        self.appearance_id
    }

    fn profile(&self) -> &ClientProfile {
        &self.profile
    }

    fn is_admin(&self) -> bool {
        self.admin
    }

    fn has_elevated_privileges(&self) -> bool {
        self.staff
    }

    fn known_player(&self, index: i32) -> bool {
        self.known.contains(&index)
    }

    fn action_bubble(&self) -> i32 {
        self.bubble
    }

    fn damage_update(&self) -> i32 {
        self.damage
    }

    fn hp_update(&self) -> i32 {
        self.hp
    }

    fn level(&self, skill: usize) -> i32 {
        self.levels[skill]
    }

    fn max_level(&self, skill: usize) -> i32 {
        self.max_levels[skill]
    }

    fn chat(&self) -> ChatLine<'_> {
        chat_line(&self.chat)
    }

    fn in_bounds(&self, x1: i32, y1: i32, x2: i32, y2: i32) -> bool {
        self.x >= x1 && self.x <= x2 && self.y >= y1 && self.y <= y2
    }

    fn impersonating_npc(&self) -> bool {
        self.npc_look
    }

    fn possessing(&self) -> bool {
        self.possessing
    }

    fn worn_items(&self) -> &[i32] {
        &self.worn
    }

    fn shown_hair_colour(&self) -> i32 {
        self.hair
    }

    fn shown_top_colour(&self) -> i32 {
        self.top
    }

    fn shown_trouser_colour(&self) -> i32 {
        self.trousers
    }

    fn shown_skin_colour(&self, limit: i32) -> i32 {
        if self.skin.len() == 1 {
            return self.skin[0];
        }
        let at = usize::try_from(limit).unwrap_or_else(|_| panic!("a skin limit of {limit}"));
        *self.skin.get(at).unwrap_or_else(|| panic!("the script holds no skin colour within a limit of {limit}"))
    }

    fn skulled(&self) -> bool {
        self.skulled
    }

    fn cache_bool(&self, key: &str, default: bool) -> bool {
        assert!(!default, "the script holds {key} as read with false");
        match key {
            "invisible" => self.invisible,
            "invulnerable" => self.invulnerable,
            _ => panic!("the script holds no cache value {key}"),
        }
    }

    fn cache_int(&self, key: &str, default: i32) -> i32 {
        assert!(key == "pk_mode" && default == 0, "the script holds no cache value {key} read with {default}");
        self.pk_mode
    }

    fn group_id(&self) -> i32 {
        self.group
    }

    fn icon(&self) -> i32 {
        self.icon
    }

    fn icon_authentic(&self) -> i32 {
        self.icon_authentic
    }

    fn combat_level(&self) -> Result<i32, Fault> {
        match &self.combat {
            Ok(level) => Ok(*level),
            Err(class) => Err(fault(class)),
        }
    }

    fn clan_tag(&self) -> Option<String> {
        self.clan.clone()
    }

    fn is_muted(&self) -> bool {
        self.muted
    }
}

struct Npc {
    index: i32,
    damage: i32,
    hits: i32,
    max_hits: i32,
    chat: Option<Line>,
    shot: Option<(MobKey, i32)>,
}

impl Npc {
    fn of(f: &Fields) -> Npc {
        Npc {
            index: int(field(f, "index")),
            damage: int(field(f, "damage")),
            hits: int(field(f, "hits")),
            max_hits: int(field(f, "maxHits")),
            chat: line(f),
            shot: shot(field(f, "shot")),
        }
    }
}

impl ViewNpc for Npc {
    fn index(&self) -> i32 {
        self.index
    }

    fn chat(&self) -> ChatLine<'_> {
        chat_line(&self.chat)
    }

    fn damage_update(&self) -> i32 {
        self.damage
    }

    fn hits(&self) -> i32 {
        self.hits
    }

    fn max_hits(&self) -> i32 {
        self.max_hits
    }

    fn shot(&self) -> Shot {
        let (victim, kind) = self.shot.expect("the script gives this NPC no projectile");
        Shot { caster: self.index, victim, kind }
    }
}

/// The mobs the script has given, by handle.
#[derive(Default)]
struct Mobs {
    players: HashMap<String, Player>,
    npcs: HashMap<String, Npc>,
}

impl Mobs {
    fn player(&self, handle: &str) -> &dyn ViewPlayer {
        self.players.get(handle).unwrap_or_else(|| panic!("no player {handle}"))
    }

    fn npc(&self, handle: &str) -> &dyn ViewNpc {
        self.npcs.get(handle).unwrap_or_else(|| panic!("no NPC {handle}"))
    }

    fn players(&self, list: &str) -> Vec<&dyn ViewPlayer> {
        items(list).into_iter().map(|h| self.player(h)).collect()
    }

    fn npcs(&self, list: &str) -> Vec<&dyn ViewNpc> {
        items(list).into_iter().map(|h| self.npc(h)).collect()
    }

    /// The projectile of the caster `handle` names, a player or an NPC.
    fn shot(&self, handle: &str) -> Shot {
        if handle.starts_with('n') {
            return self.npc(handle).shot();
        }
        let p = self.players.get(handle).unwrap_or_else(|| panic!("no player {handle}"));
        let (victim, kind) = p.shot.expect("the script gives this player no projectile");
        Shot { caster: p.index, victim, kind }
    }
}

/// What a call gave back.
enum Done {
    Nothing,
    Told(bool),
    Deferred(Vec<usize>),
}

/// One `call` line, `f` its fields from the method's name on.
fn call(g: &mut dyn ViewGenerator, o: &mut Outbox, mobs: &Mobs, epoch: i32, f: &[&str]) -> Result<Done, Fault> {
    let n = |i: usize| int(f[i]);
    let b = |i: usize| flag(f[i]);
    match f[0] {
        "appearanceKeepalive" => g.appearance_keepalive(o),
        "playersBegin" => g.players_begin(o, n(1), n(2), n(3), n(4)),
        "retroPlayersBegin" => g.retro_players_begin(o, n(1), n(2), n(3), n(4))?,
        "playerAdded" => g.player_added(o, mobs.player(f[1]), n(2), n(3), n(4), n(5)),
        "npcsBegin" => g.npcs_begin(o, n(1)),
        "npcAdded" => g.npc_added(o, n(1), n(2), n(3), n(4), n(5)),
        "kept" => g.kept(o),
        "moved" => g.moved(o, n(1)),
        "turned" => g.turned(o, n(1)),
        "removed" => g.removed(o),
        "mobsEnd" => g.mobs_end(o),
        "mobsCleared" => g.mobs_cleared(o, b(1), &ints(f[2]))?,
        "playerUpdates" => {
            let mut u = PlayerUpdates::new();
            u.bubbles = mobs.players(f[2]);
            u.chats = mobs.players(f[3]);
            u.damages = mobs.players(f[4]);
            u.projectiles = items(f[5]).into_iter().map(|h| mobs.shot(h)).collect();
            u.appearances = mobs.players(f[6]);
            u.first_appearances = mobs.players(f[7]);
            u.hp_updates = mobs.players(f[8]);
            let shown = u.appearances.clone();
            g.player_updates(o, mobs.player(f[1]), &mut u, epoch)?;
            let places = u
                .deferred
                .iter()
                .map(|d| {
                    shown
                        .iter()
                        .position(|a| std::ptr::addr_eq(*a, *d))
                        .expect("a player deferred that was not among the appearances")
                })
                .collect();
            return Ok(Done::Deferred(places));
        }
        "npcUpdates" => {
            g.npc_updates(o, mobs.player(f[1]), &mobs.npcs(f[2]), &[], &mobs.npcs(f[3]), &mobs.npcs(f[4]), epoch)?
        }
        "sceneryBegin" => g.scenery_begin(o),
        "sceneryAdded" => g.scenery_added(o, n(1), n(2), n(3), n(4)),
        "sceneryRemoved" => g.scenery_removed(o, n(1), n(2), n(3)),
        "boundariesBegin" => g.boundaries_begin(o),
        "boundaryAdded" => g.boundary_added(o, n(1), n(2), n(3), n(4)),
        "boundaryRemoved" => return Ok(Done::Told(g.boundary_removed(o, n(1), n(2), n(3)))),
        "itemsBegin" => g.items_begin(o),
        "itemAdded" => g.item_added(o, n(1), n(2), n(3), b(4)),
        "itemRemoved" => g.item_removed(o, n(1), n(2), n(3), b(4)),
        "itemOutOfRange" => g.item_out_of_range(o, n(1), n(2), n(3), b(4)),
        "handlerEnd" => g.handler_end(o, b(1)),
        "clearsBegin" => g.clears_begin(o),
        "clear" => g.clear(o, n(1), n(2)),
        "clearsEnd" => g.clears_end(o),
        other => panic!("no method {other}"),
    }
    Ok(Done::Nothing)
}

/// An outbox framed for a client of `family`, an ISAAC family's under keys of zeros. A frame's bytes are the
/// framing's alone, so a family without ISAAC is given the custom generator, which no view packet goes through.
fn outbox(family: Family) -> Outbox {
    let mut o = Outbox::new();
    let framing = codecs::framing(family);
    if framing == Framing::Isaac {
        o.authentic(Isaac::new(&[0, 0, 0, 0]), family);
    } else if framing != Framing::Custom {
        let generator: Rc<dyn Generator> = Rc::new(fastrsc_server::protocol::custom::Generator);
        o.plain(framing, generator);
    }
    o
}

fn hex(b: &[u8]) -> String {
    if b.is_empty() {
        return "-".to_string();
    }
    b.iter().map(|v| format!("{v:02x}")).collect()
}

/// The lines that differ from the Java server's, the first twenty shown.
struct Differences {
    what: String,
    held: usize,
    shown: Vec<String>,
    count: usize,
}

impl Differences {
    fn hold(&mut self, at: usize, input: &str, ours: &str, theirs: &str) {
        self.held += 1;
        if ours == theirs {
            return;
        }
        self.count += 1;
        if self.shown.len() < 20 {
            let cut = |s: &str| s.chars().take(300).collect::<String>();
            let from = ours.bytes().zip(theirs.bytes()).take_while(|(a, b)| a == b).count();
            self.shown.push(format!(
                "line {}: {}\n  differ from character {from} (lengths {} and {})\n  rust {}\n  java {}",
                at + 1,
                cut(input),
                ours.len(),
                theirs.len(),
                cut(&ours[from.saturating_sub(40)..]),
                cut(&theirs[from.saturating_sub(40)..])
            ));
        }
    }

    fn end(self) {
        assert!(self.held > 0, "{}: nothing to hold", self.what);
        assert!(
            self.count == 0,
            "{}: {} of {} differ from the Java server's:\n{}",
            self.what,
            self.count,
            self.held,
            self.shown.join("\n")
        );
    }
}

/// `last` with a definition line's keys laid over it.
fn define(last: &mut Fields, pairs: &[&str]) {
    for pair in pairs {
        let (key, value) = pair.split_once('=').unwrap_or_else(|| panic!("{pair} is no key and value"));
        last.insert(key.to_string(), value.to_string());
    }
}

fn replay(family: Family) {
    use std::io::Read;
    let name = format!("view-{}.tsv", family.name());
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/vectors/protocol").join(format!("{name}.gz"));
    let file = std::fs::File::open(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    let mut text = String::new();
    flate2::read::GzDecoder::new(file).read_to_string(&mut text).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    let lines: Vec<&str> = text.lines().collect();
    let mut d = Differences { what: name, held: 0, shown: Vec::new(), count: 0 };
    let mut g: Option<Box<dyn ViewGenerator>> = None;
    let mut o = outbox(family);
    let mut epoch = 0;
    let mut mobs = Mobs::default();
    let mut last_player = Fields::new();
    let mut last_npc = Fields::new();
    let mut at = 0;
    while at < lines.len() && d.shown.len() < 20 {
        let here = at;
        let line = lines[at];
        at += 1;
        let f: Vec<&str> = line.split('\t').collect();
        match f[0] {
            c if c.starts_with('#') => {}
            "family" => assert_eq!(f[1], family.name(), "the script's family"),
            "frame" => assert_eq!(Family::of(int(f[1])), Some(family), "the family of the version the outbox is for"),
            "world" => {
                g = Some(codecs::view_generator(family, flag(f[2])));
                o = outbox(family);
            }
            "epoch" => epoch = int(f[1]),
            "player" => {
                define(&mut last_player, &f[2..]);
                mobs.players.insert(f[1].to_string(), Player::of(&last_player));
            }
            "npc" => {
                define(&mut last_npc, &f[2..]);
                mobs.npcs.insert(f[1].to_string(), Npc::of(&last_npc));
            }
            "call" => {
                let generator = g.as_deref_mut().expect("a world before the first call");
                let done = match catch_unwind(AssertUnwindSafe(|| call(generator, &mut o, &mobs, epoch, &f[1..]))) {
                    Ok(Ok(done)) => Ok(done),
                    Ok(Err(fault)) => Err(fault.exception.to_string()),
                    Err(_) => Err("panic".to_string()),
                };
                let next: Vec<&str> = lines.get(at).map(|l| l.split('\t').collect()).unwrap_or_default();
                let result = next.first().copied().unwrap_or("");
                let theirs = match result {
                    r if r.starts_with('!') => {
                        at += 1;
                        r.to_string()
                    }
                    "returns" | "deferred" => {
                        at += 1;
                        next[1].to_string()
                    }
                    _ => "returned".to_string(),
                };
                let ours = match done {
                    // A panic stands for any throw: a call whose signature has no fault has no other way.
                    Err(e) if e == "panic" && theirs.starts_with('!') => theirs.clone(),
                    Err(e) => format!("!{e}"),
                    Ok(_) if theirs.starts_with('!') => "returned".to_string(),
                    Ok(Done::Nothing) => "returned".to_string(),
                    Ok(Done::Told(told)) => told.to_string(),
                    Ok(Done::Deferred(places)) => {
                        format!("[{}]", places.iter().map(usize::to_string).collect::<Vec<_>>().join(","))
                    }
                };
                d.hold(here, line, &ours, &theirs);
            }
            "take" => d.hold(here, "take", &hex(&o.take()), f[1]),
            other => panic!("{}: line {}: no step {other}", d.what, here + 1),
        }
    }
    d.end();
}

macro_rules! families {
    ($($test:ident $family:ident),*) => {
        $(#[test] fn $test() { replay(Family::$family); })*
    };
}

families!(
    custom Custom, r38 R38, r69 R69, r115 R115, r140 R140, r177 R177, r196 R196, r198 R198, r199 R199, r201 R201,
    r202 R202, r203 R203, r235 R235
);
