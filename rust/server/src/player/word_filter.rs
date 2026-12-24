//! Upstream's `MessageFilter` (util/MessageFilter.java) as `fastrsc.server.player.WordFilter` keeps it: the good,
//! bad and alert words, read from the data root's `goodwords.txt`, `badwords.txt` and `alertwords.txt` as upstream
//! reads them from its working directory, and the filter public chat, private messages and global chat go through.
//! Upstream's lists are static, one per process; here they are the world's, so a staff command changes its own
//! world's lists and file. In a deployment the files' place is the deployment's store ([`WordFilter::load_shared`]).
//! Game thread.
//!
//! A line is worked on as Java works on its `String`: in UTF-16 code units, every index one of those.

use crate::model::{GameWorld, PlayerId};
use crate::ops::ops_event::OpsEvent;
use crate::persist::Completion;
use crate::social::staff_order::FilterWordsChanged;
use fastrsc_java::regex::Pattern;
use fastrsc_java::string as jstr;
use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap};
use std::sync::OnceLock;

/// The three lists, as the commands name them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Kind {
    Bad,
    Good,
    Alert,
}

impl Kind {
    pub const VALUES: [Kind; 3] = [Kind::Bad, Kind::Good, Kind::Alert];

    /// The list's file in a data root.
    pub fn file(self) -> &'static str {
        match self {
            Kind::Bad => "badwords.txt",
            Kind::Good => "goodwords.txt",
            Kind::Alert => "alertwords.txt",
        }
    }

    /// Its `filter_words.kind`: `bad`, `good`, `alert`.
    pub fn key(self) -> &'static str {
        match self {
            Kind::Bad => "bad",
            Kind::Good => "good",
            Kind::Alert => "alert",
        }
    }

    /// The kind a `filter_words` row names.
    pub fn of_key(key: &str) -> Result<Kind, crate::fault::Fault> {
        Kind::VALUES
            .into_iter()
            .find(|k| k.key() == key)
            .ok_or_else(|| crate::fault::Fault::illegal_argument(format!("no word list is named {key}")))
    }
}

/// The data root's side of the lists: a world on its own keeps its three files there.
pub trait Files {
    /// `Files.readAllLines` of the list's file; none for a file missing or unreadable.
    fn read(&self, file: &str) -> Option<Vec<String>>;
    /// `Files.write` of the lines; whether it was written.
    fn write(&self, file: &str, lines: &[String]) -> bool;
}

/// The lists' files in a data root on disk.
pub struct DiskFiles {
    root: std::path::PathBuf,
}

impl DiskFiles {
    pub fn new(root: std::path::PathBuf) -> DiskFiles {
        DiskFiles { root }
    }
}

impl Files for DiskFiles {
    fn read(&self, file: &str) -> Option<Vec<String>> {
        // `Files.readAllLines`: UTF-8, a line ended by a line feed, a carriage return or both.
        let text = std::fs::read_to_string(self.root.join(file)).ok()?;
        let mut lines: Vec<String> = Vec::new();
        let mut rest = text.as_str();
        while !rest.is_empty() {
            let end = rest.find(['\n', '\r']).unwrap_or(rest.len());
            lines.push(rest[..end].to_string());
            rest = &rest[end..];
            rest = rest.strip_prefix("\r\n").or_else(|| rest.strip_prefix(['\n', '\r'])).unwrap_or(rest);
        }
        Some(lines)
    }

    fn write(&self, file: &str, lines: &[String]) -> bool {
        let mut text = String::new();
        for line in lines {
            text.push_str(line);
            text.push('\n');
        }
        std::fs::write(self.root.join(file), text).is_ok()
    }
}

/// A deployment's side of the lists, a deliberate deviation (design §2, D-filter-words-shared).
pub trait Shared {
    /// What a sync on this world changed of the kind's list, the words taken off (each once, as many times as it
    /// was) and put on, in the list's order, by the staff member `issuer` (none for none): written to the store,
    /// and sent, with the kind's version, to every world, this one among them. This world's lists have it already.
    /// The write (`WordListStore.change`, GameServer.java:494), which the filter hands its [`WriteAnswered`].
    fn synced(&mut self, kind: Kind, removed: Vec<String>, added: Vec<String>, issuer: Option<&str>) -> Completion<()>;
}

/// `SqlLane.writeAnswered` (SqlLane.java:274-286) as the server hands it a sync's write (GameServer.java:494-499): a
/// failure logged as "could not write a chat filter list's change: {e}"; then, where the game thread waits for its
/// work, true for the filter to put its copy back ([`WordFilter::unsynced`]) at once, else `unsynced` run on the
/// game thread once the answer has come.
pub type WriteAnswered = Box<dyn Fn(Completion<()>, Unsynced) -> bool>;

/// [`WordFilter::unsynced`] of the change, for the server to run once a write's failure has come.
pub type Unsynced = Box<dyn FnOnce(&mut crate::game_server::GameServer) + Send>;

/// A kind's list as a deployment's store holds it, a file's lines in their order, and the kind's version it is as
/// of.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Stored {
    pub words: Vec<String>,
    pub version: i64,
}

/// How long a change held early waits for the one before it, which a bus that lost it never brings, in wall ms.
pub const GAP_MS: i64 = 30_000;

#[derive(Default)]
pub struct WordFilter {
    files: Option<Box<dyn Files>>,
    /// `SERVER_SIDED_WORD_SPACE_FILTERING` as it stands: a field of upstream's config that `::togglespacefiltering`
    /// flips in play (Moderator.java:171-177) and each message reads (MessageFilter.java:207, :233), so content
    /// sets its own here; none reads the config's.
    pub space_filtering: Option<bool>,
    badwords: Vec<String>,
    goodwords: Vec<String>,
    alertwords: Vec<String>,
    /// The deployment the lists are shared with; none for a world on its own, which keeps the files.
    shared: Option<Box<dyn Shared>>,
    /// With a deployment: where the syncs' writes go, set by the server; none joins each.
    pub write: Option<WriteAnswered>,
    /// With a deployment: this world's number, whose own syncs come back to it.
    world: i32,
    /// With a deployment: each list as the store holds it, in place of the files' lines.
    stored: BTreeMap<Kind, Vec<String>>,
    /// With a deployment: the last version of each kind's changes this world holds, the store's order of their
    /// commits.
    versions: BTreeMap<Kind, i64>,
    /// With a deployment: each kind's changes come ahead of one before them, held until it comes.
    early: BTreeMap<Kind, BTreeMap<i64, FilterWordsChanged>>,
    /// With a deployment: the wall time each kind's first change held early came, while any is.
    early_since: BTreeMap<Kind, i64>,
    /// Each word's [`de1337`], which the bad words' leet pass asks for of every word at every line.
    leet_words: RefCell<HashMap<String, Vec<u16>>>,
    /// Each word's [`alpha_numeric`], asked for of every bad word, and of its leet spelling, at every line.
    plain_words: RefCell<HashMap<Vec<u16>, Vec<u16>>>,
}

fn units(s: &str) -> Vec<u16> {
    s.encode_utf16().collect()
}

fn text(u: &[u16]) -> String {
    String::from_utf16_lossy(u)
}

/// `String.toLowerCase` of a string that may hold a surrogate alone, which stays as it is.
fn lower(u: &[u16]) -> Vec<u16> {
    let mut out = Vec::with_capacity(u.len());
    let mut run = String::new();
    for c in char::decode_utf16(u.iter().copied()) {
        match c {
            Ok(c) => run.push(c),
            Err(e) => {
                out.extend(jstr::to_lower_case(&run).encode_utf16());
                run.clear();
                out.push(e.unpaired_surrogate());
            }
        }
    }
    out.extend(jstr::to_lower_case(&run).encode_utf16());
    out
}

/// `String.indexOf(str, fromIndex)`.
fn index_of(hay: &[u16], needle: &[u16], from: usize) -> Option<usize> {
    if from > hay.len() || needle.len() > hay.len() - from {
        return if needle.is_empty() && from <= hay.len() { Some(from) } else { None };
    }
    (from..=hay.len() - needle.len()).find(|&i| hay[i..i + needle.len()] == *needle)
}

fn contains(hay: &[u16], needle: &[u16]) -> bool {
    index_of(hay, needle, 0).is_some()
}

/// A `StringIndexOutOfBoundsException` or a `PatternSyntaxException`: what makes the line "Cabbage".
struct Thrown(String);

/// `String.substring(begin, end)`.
fn substring(s: &[u16], begin: usize, end: usize) -> Result<&[u16], Thrown> {
    if end > s.len() || begin > end {
        return Err(Thrown(format!(
            "java.lang.StringIndexOutOfBoundsException: begin {begin}, end {end}, length {}",
            s.len()
        )));
    }
    Ok(&s[begin..end])
}

/// `String.substring(begin)`.
fn tail(s: &[u16], begin: usize) -> Result<&[u16], Thrown> {
    substring(s, begin, s.len())
}

fn stars(n: usize) -> Vec<u16> {
    vec![u16::from(b'*'); n]
}

/// MessageFilter.java:298-300.
fn replace_at_index_with_asterisks(message: &[u16], index: usize, n: usize) -> Result<Vec<u16>, Thrown> {
    let mut out = substring(message, 0, index)?.to_vec();
    out.extend(stars(n));
    out.extend_from_slice(tail(message, index + n)?);
    Ok(out)
}

/// MessageFilter.java:285-290.
fn insert_at_position(message: &[u16], index: usize, insert: &[u16]) -> Vec<u16> {
    let at = index.min(message.len());
    let mut out = message[..at].to_vec();
    out.extend_from_slice(insert);
    out.extend_from_slice(&message[at..]);
    out
}

/// `alphaNumericMessageContains` (MessageFilter.java:292-296) is `alphaNumeric(message)` holding
/// `alphaNumeric(search)`: every character but a to z and 0 to 9 taken out.
fn alpha_numeric(s: &[u16]) -> Vec<u16> {
    s.iter().copied().filter(|&c| is_alpha_numeric(c)).collect()
}

fn is_alpha_numeric(c: u16) -> bool {
    (u16::from(b'a')..=u16::from(b'z')).contains(&c) || (u16::from(b'0')..=u16::from(b'9')).contains(&c)
}

/// `String.replace(target, replacement)` of two characters by two.
fn replace_pair(s: &mut [u16], target: &[u8; 2], with: &[u8; 2]) {
    let mut i = 0;
    while i + 1 < s.len() {
        if s[i] == u16::from(target[0]) && s[i + 1] == u16::from(target[1]) {
            s[i] = u16::from(with[0]);
            s[i + 1] = u16::from(with[1]);
            i += 2;
        } else {
            i += 1;
        }
    }
}

/// MessageFilter.java:363-394: common leet spellings to letters, in this order: upstream's 24 `replaceAll` passes,
/// each a literal: the five two-character ones, which match left to right without overlap, then the single
/// characters, which no pass's output feeds, so they are one mapping in one pass.
pub fn de1337(message: &[u16]) -> Vec<u16> {
    let mut s = lower(message);
    replace_pair(&mut s, b"13", b" b");
    replace_pair(&mut s, b"()", b"o ");
    replace_pair(&mut s, b")(", b"x ");
    replace_pair(&mut s, b"ph", b" f");
    replace_pair(&mut s, b"vv", b"w ");
    for c in &mut s {
        let Ok(b) = u8::try_from(*c) else { continue };
        let m = match b {
            b'3' => b'e',
            b'7' => b't',
            b'4' | b'@' => b'a',
            b'0' => b'o',
            b'y' | b'l' | b'j' | b'!' | b':' | b';' | b'1' => b'i',
            b'5' | b'z' | b'$' => b's',
            b'(' => b'c',
            b'v' => b'u',
            b'9' | b'6' => b'g',
            other => other,
        };
        *c = u16::from(m);
    }
    s
}

/// MessageFilter.java:302-353: each run of the word's letters with fillers between them starred, fillers too.
fn filter_spaces(message: &[u16], badword: &[u16], leetspeak: bool) -> Result<Vec<u16>, Thrown> {
    let mut message = message.to_vec();
    let mut message_lowercase = lower(&message);
    let mut badword = badword.to_vec();
    if leetspeak {
        message_lowercase = de1337(&message_lowercase);
        badword = de1337(&badword);
    }
    let message_length = message.len() as i64;
    let first = substring(&badword, 0, 1)?.to_vec();
    let mut offset = 0usize;
    let mut candidates = Vec::new();
    while let Some(candidate) = index_of(&message_lowercase, &first, offset) {
        if offset as i64 >= message_length - 1 {
            break;
        }
        candidates.push(candidate);
        offset = candidate + 1;
    }
    for candidate in candidates {
        let mut valid = true;
        let mut length = 0usize;
        let mut at = 0usize;
        for &character in tail(&message_lowercase, candidate)? {
            let Some(&wanted) = badword.get(at) else { break };
            if !is_alpha_numeric(character) {
                length += 1;
                continue;
            }
            if jstr::compare_utf16_ignore_case(&[character], &[wanted]) != 0 {
                valid = false;
                break;
            }
            length += 1;
            at += 1;
        }
        if valid {
            message = replace_at_index_with_asterisks(&message, candidate, length)?;
        }
    }
    Ok(message)
}

fn format_codes() -> &'static Pattern {
    static P: OnceLock<Pattern> = OnceLock::new();
    P.get_or_init(|| Pattern::compile("@...@|~...~").expect("a constant pattern"))
}

impl WordFilter {
    /// The filter of a world whose data root is read through `files`.
    pub fn new(files: Box<dyn Files>) -> WordFilter {
        WordFilter { files: Some(files), ..WordFilter::default() }
    }

    fn list(&self, kind: Kind) -> &Vec<String> {
        match kind {
            Kind::Bad => &self.badwords,
            Kind::Good => &self.goodwords,
            Kind::Alert => &self.alertwords,
        }
    }

    fn list_mut(&mut self, kind: Kind) -> &mut Vec<String> {
        match kind {
            Kind::Bad => &mut self.badwords,
            Kind::Good => &mut self.goodwords,
            Kind::Alert => &mut self.alertwords,
        }
    }

    /// `loadGoodAndBadWordsFromDisk` (MessageFilter.java:27-102): each list made anew from its file, a line
    /// lower-cased and kept from three characters, a missing or unreadable file an empty list; then each sorted
    /// longest first, so a longer word matches before a word inside it. The counts: good, alert, bad.
    pub fn load(&mut self, log: &dyn Fn(&str)) -> [usize; 3] {
        self.badwords = self.read(Kind::Bad, log);
        self.goodwords = self.read(Kind::Good, log);
        self.alertwords = self.read(Kind::Alert, log);
        for kind in [Kind::Good, Kind::Bad, Kind::Alert] {
            self.list_mut(kind).sort_by_key(|w| std::cmp::Reverse(jstr::length(w)));
        }
        [self.goodwords.len(), self.alertwords.len(), self.badwords.len()]
    }

    /// `load` for a world of a deployment: each list as the store holds it in place of its file's lines, read as
    /// the file's are; and `shared` told of every sync from here on. The counts as [`WordFilter::load`]'s.
    pub fn load_shared(
        &mut self,
        lists: BTreeMap<Kind, Stored>,
        world: i32,
        shared: Box<dyn Shared>,
        log: &dyn Fn(&str),
    ) -> [usize; 3] {
        self.shared = Some(shared);
        self.world = world;
        for (k, s) in lists {
            self.stored.insert(k, s.words);
            self.versions.insert(k, s.version);
            self.early.insert(k, BTreeMap::new());
        }
        self.load(log)
    }

    fn read(&self, kind: Kind, log: &dyn Fn(&str)) -> Vec<String> {
        let file = kind.file();
        let lines = if self.shared.is_some() {
            self.stored.get(&kind).cloned().unwrap_or_default()
        } else {
            match self.files.as_ref().and_then(|f| f.read(file)) {
                Some(lines) => lines,
                None => {
                    log(&format!("Could not find {file} near server config file."));
                    return Vec::new();
                }
            }
        };
        let mut words = Vec::new();
        for line in lines {
            let line = jstr::to_lower_case(&line);
            if jstr::length(&line) >= 3 {
                words.push(line);
            } else {
                log(&format!("Skipped word \"{line}\" for being too short."));
            }
        }
        log(&format!("Successfully loaded {} {}.", words.len(), &file[..file.len() - 4]));
        words
    }

    /// `addBadWord` and the rest (MessageFilter.java:104-126): lower-cased onto the end, unsorted.
    pub fn add(&mut self, kind: Kind, word: &str) -> bool {
        self.list_mut(kind).push(jstr::to_lower_case(word));
        true
    }

    /// `removeBadWord` and the rest: the first equal to it lower-cased.
    pub fn remove(&mut self, kind: Kind, word: &str) -> bool {
        let word = jstr::to_lower_case(word);
        let list = self.list_mut(kind);
        match list.iter().position(|w| *w == word) {
            Some(i) => {
                list.remove(i);
                true
            }
            None => false,
        }
    }

    /// `badwordsContains` and the rest (MessageFilter.java:396-404): as given, not lower-cased.
    pub fn contains(&self, kind: Kind, word: &str) -> bool {
        self.list(kind).iter().any(|w| w == word)
    }

    /// `syncBadwordsToDisk` and the rest (MessageFilter.java:406-431): the list as it stands, a line a word, by
    /// the staff member `issuer`. In a deployment the store's list is made the list as it stands,
    /// a deliberate deviation (design §2, D-filter-words-shared):
    /// this world's copy at once, and the store by what changed, the words taken off and those put on, so a change
    /// another world made meanwhile stays.
    pub fn sync(&mut self, kind: Kind, issuer: Option<&str>, log: &dyn Fn(&str)) {
        if self.shared.is_none() {
            let file = kind.file();
            if !self.files.as_ref().is_some_and(|f| f.write(file, self.list(kind))) {
                log(&format!("Unable to save {file}!"));
            }
            return;
        }
        let was = self.stored.get(&kind).cloned().unwrap_or_default();
        let now = self.list(kind).clone();
        let mut left: HashMap<&str, i32> = HashMap::new();
        for w in &was {
            *left.entry(w).or_insert(0) += 1;
        }
        let mut added = Vec::new();
        for w in &now {
            match left.get_mut(w.as_str()) {
                Some(n) if *n > 0 => *n -= 1,
                _ => added.push(w.clone()),
            }
        }
        let mut removed = Vec::new();
        for w in &was {
            if let Some(n) = left.get_mut(w.as_str())
                && *n > 0
            {
                *n -= 1;
                removed.push(w.clone());
            }
        }
        self.stored.insert(kind, now);
        if (!removed.is_empty() || !added.is_empty())
            && let Some(shared) = self.shared.as_mut()
        {
            let f = shared.synced(kind, removed.clone(), added.clone(), issuer);
            let failed_now = match &self.write {
                Some(write) => {
                    let (r, a) = (removed.clone(), added.clone());
                    write(
                        f,
                        Box::new(move |server: &mut crate::game_server::GameServer| {
                            server.world.social.word_filter.unsynced(kind, &r, &a)
                        }),
                    )
                }
                None => f.join().is_err(),
            };
            if failed_now {
                self.unsynced(kind, &removed, &added);
            }
        }
    }

    /// A list's change another world, or the admin module, made, at this world's tick boundary: the words taken
    /// off this world's lists and its copy of the store's, each the first equal to it, and those put on at their
    /// ends, as the issuing world's sync left its own. A world's own change comes back to it too, which it holds
    /// already, as does an order the store's version says this world holds. Every change of a kind takes the
    /// kind's next version, so the versions have no gaps: one that comes ahead of an earlier one is held until
    /// the earlier comes ([`WordFilter::boundary`]). `now` is the wall time.
    pub fn changed_elsewhere(&mut self, o: FilterWordsChanged, now: i64) {
        if self.shared.is_none() {
            return;
        }
        let k = o.kind;
        let version = self.versions.get(&k).copied().unwrap_or(0);
        if o.version <= version {
            return;
        }
        if o.version > version + 1 {
            let early = self.early.entry(k).or_default();
            if early.is_empty() {
                self.early_since.insert(k, now);
            }
            early.insert(o.version, o);
            return;
        }
        self.take(o);
        loop {
            let next = self.versions.get(&k).copied().unwrap_or(0) + 1;
            let Some(o) = self.early.get_mut(&k).and_then(|e| e.remove(&next)) else { break };
            self.take(o);
        }
        if self.early.get(&k).is_none_or(BTreeMap::is_empty) {
            self.early_since.remove(&k);
        }
    }

    fn take(&mut self, o: FilterWordsChanged) {
        self.versions.insert(o.kind, o.version);
        if o.world == self.world {
            return;
        }
        fn first_out(list: &mut Vec<String>, w: &str) {
            if let Some(i) = list.iter().position(|x| x == w) {
                list.remove(i);
            }
        }
        for w in &o.removed {
            first_out(self.stored.entry(o.kind).or_default(), w);
            first_out(self.list_mut(o.kind), w);
        }
        for w in &o.added {
            self.stored.entry(o.kind).or_default().push(w.clone());
            self.list_mut(o.kind).push(w.clone());
        }
    }

    /// At each tick boundary, after the orders: a kind's changes held early past [`GAP_MS`] for one that has not
    /// come, which a bus that lost it never brings, are applied in their order, the missing ones logged as passed
    /// over, so the world follows the store's later changes; a world's boot reads the whole store again.
    pub fn boundary(&mut self, now: i64, log: &dyn Fn(&str)) {
        if self.shared.is_none() || self.early_since.is_empty() {
            return;
        }
        for k in Kind::VALUES {
            let Some(since) = self.early_since.get(&k).copied() else { continue };
            if now - since < GAP_MS {
                continue;
            }
            let held = self.early.remove(&k).unwrap_or_default();
            let version = self.versions.get(&k).copied().unwrap_or(0);
            log(&format!(
                "the {} words' changes {} to {} never came; taking the {} after them, the list may lack what they changed until a boot",
                k.key(),
                version + 1,
                held.keys().next().copied().unwrap_or(0) - 1,
                held.len()
            ));
            for (_, o) in held {
                self.take(o);
            }
            self.early.insert(k, BTreeMap::new());
            self.early_since.remove(&k);
        }
    }

    /// A sync's change the store could not take: this world's copy of the store's list is put back as it was, so
    /// the next sync writes it again, as upstream's next sync writes its whole file again
    /// (MessageFilter.java:406-431).
    pub fn unsynced(&mut self, kind: Kind, removed: &[String], added: &[String]) {
        let file = self.stored.entry(kind).or_default();
        for w in added {
            if let Some(i) = file.iter().position(|x| x == w) {
                file.remove(i);
            }
        }
        file.extend(removed.iter().cloned());
    }

    /// The kind's list as the filter reads it, in its order.
    pub fn words(&self, kind: Kind) -> Vec<String> {
        self.list(kind).clone()
    }

    /// With a deployment, the kind's list as this world holds the store's, in its order; else empty.
    pub fn stored_words(&self, kind: Kind) -> Vec<String> {
        self.stored.get(&kind).cloned().unwrap_or_default()
    }

    fn plain(&self, word: &[u16]) -> Vec<u16> {
        self.plain_words.borrow_mut().entry(word.to_vec()).or_insert_with(|| alpha_numeric(word)).clone()
    }

    fn leet(&self, word: &str) -> Vec<u16> {
        self.leet_words.borrow_mut().entry(word.to_string()).or_insert_with(|| de1337(&units(word))).clone()
    }
}

/// What a line's filtering found for the world to report.
struct Found {
    alerts: Vec<String>,
    problems: Vec<String>,
}

/// `getDiscordService() != null` (Server.java:276-285): a world that wants any of Discord's webhooks or its bot
/// reports to its event sink what the filter otherwise logs or keeps to itself.
pub fn discord(world: &GameWorld) -> bool {
    crate::ops::ops_event::wanted(&world.config.discord)
}

/// `filter` (MessageFilter.java:128-283): with `server_sided_word_filtering`, the format codes taken out, alert
/// words reported, good words held aside, bad words starred (and, with `server_sided_word_space_filtering`, spelt
/// with fillers between their letters), then again under common leet spellings; the good words and the codes put
/// back, a code that holds a short bad word starred. What throws makes the line "Cabbage". `context` names the
/// line in an alert.
pub fn filter(world: &mut GameWorld, sender: PlayerId, message: &str, context: &str) -> String {
    if !world.config.game.server_sided_word_filtering {
        return message.to_string();
    }
    if message.is_empty() {
        return "Cabbage".to_string();
    }
    let space_filtering =
        world.social.word_filter.space_filtering.unwrap_or(world.config.game.server_sided_word_space_filtering);
    let wants_discord = discord(world);
    let mut found = Found { alerts: Vec::new(), problems: Vec::new() };
    let done = world.social.word_filter.filtered(&units(message), space_filtering, &mut found);
    let player = world.player(sender);
    let (username, x, y) = (player.username.clone(), player.mob.x, player.mob.y);
    let (world_name, at) = (world.config.game.server_name.clone(), world.wall_time());
    let mut events = Vec::new();
    if let Some(first) = found.alerts.first() {
        if wants_discord {
            events.push(OpsEvent::AlertWords {
                at,
                world: world_name.clone(),
                player: username.clone(),
                x,
                y,
                context: context.to_string(),
                typed: message.to_string(),
                words: found.alerts.clone(),
            });
        } else {
            world.log(&format!("Alertword \"{first}\" found in message sent by \"{username}\": {message}"));
        }
    }
    let sent = match done {
        Ok(sent) => text(&sent),
        Err(Thrown(why)) => {
            world.log(&format!("error filtering {context} from {username}: {why}"));
            if wants_discord {
                found.problems.push(format!("error filtering string: {why}"));
            }
            "Cabbage".to_string()
        }
    };
    if !found.problems.is_empty() && wants_discord {
        events.push(OpsEvent::FilteredMessage {
            at,
            world: world_name,
            player: username,
            x,
            y,
            context: context.to_string(),
            typed: message.to_string(),
            sent: sent.clone(),
            problems: found.problems,
        });
    }
    for event in events {
        world.ops_events.accept(event);
    }
    sent
}

impl WordFilter {
    fn filtered(&self, typed: &[u16], space_filtering: bool, found: &mut Found) -> Result<Vec<u16>, Thrown> {
        let (at, tilde) = (u16::from(b'@'), u16::from(b'~'));
        let mut message = typed.to_vec();
        let mut codes: BTreeMap<usize, Vec<u16>> = BTreeMap::new();
        let mut i = 0usize;
        while (i as i64) < message.len() as i64 - 4 {
            if (message[i] == at && message[i + 4] == at) || (message[i] == tilde && message[i + 4] == tilde) {
                codes.insert(i, message[i..i + 5].to_vec());
                i += 4;
            }
            i += 1;
        }
        message = format_codes().replace_all_utf16(&message, &[]).map_err(|e| Thrown(e.to_string()))?;
        let mut message_lowercase = lower(&message);

        for alertword in &self.alertwords {
            let word = units(alertword);
            let quote = u16::from(b'"');
            let exact = word.first() == Some(&quote) && word.last() == Some(&quote);
            if exact {
                let wanted = substring(&word, 1, word.len() - 1)?;
                let letter = |c: u16| (u16::from(b'a')..=u16::from(b'z')).contains(&c);
                let mut next = index_of(&message_lowercase, wanted, 0);
                while let Some(index) = next {
                    if index >= message.len() {
                        break;
                    }
                    let preceding = index < 1 || !letter(substring(&message_lowercase, index - 1, index)?[0]);
                    let end = index + wanted.len();
                    let proceeding =
                        end >= message_lowercase.len() || !letter(substring(&message_lowercase, end, end + 1)?[0]);
                    if preceding && proceeding {
                        found.alerts.push(alertword.clone());
                    }
                    next = index_of(&message_lowercase, wanted, end);
                }
            } else if contains(&message_lowercase, &word) {
                found.alerts.push(alertword.clone());
            }
        }

        let mut goodwords_replacements: fastrsc_java::map::HashMap<i32, Vec<u16>> = fastrsc_java::map::HashMap::new();
        for goodword in &self.goodwords {
            let word = units(goodword);
            while let Some(index) = index_of(&message_lowercase, &word, 0) {
                let original = substring(&message, index, index + word.len())?.to_vec();
                goodwords_replacements.put(index as i32, original.clone());
                // The typed text is the pattern here, as upstream's is.
                let pattern = Pattern::compile(&text(&original)).map_err(|e| Thrown(e.to_string()))?;
                message =
                    pattern.replace_first_utf16(&message, &stars(original.len())).map_err(|e| Thrown(e.to_string()))?;
                message_lowercase = lower(&message);
            }
        }

        for badword in &self.badwords {
            let word = units(badword);
            while let Some(bad_index) = index_of(&message_lowercase, &word, 0) {
                found.problems.push(format!("badword: {badword}"));
                message = replace_at_index_with_asterisks(&message, bad_index, word.len())?;
                message_lowercase = lower(&message);
            }
            if contains(&alpha_numeric(&message_lowercase), &self.plain(&word)) {
                found.problems.push(format!("b a d w o r d: {badword}"));
                if space_filtering {
                    message = filter_spaces(&message, &word, false)?;
                }
            }
        }

        let mut de1337ed_message = de1337(&message);
        if jstr::compare_utf16_ignore_case(&de1337ed_message, &message) != 0 {
            for goodword in &self.goodwords {
                let pattern = Pattern::compile(goodword).map_err(|e| Thrown(e.to_string()))?;
                de1337ed_message = pattern
                    .replace_all_utf16(&de1337ed_message, &stars(jstr::length(goodword)))
                    .map_err(|e| Thrown(e.to_string()))?;
            }
            for badword in &self.badwords {
                let word_length = jstr::length(badword);
                let de1337_badword = self.leet(badword);
                let mut bad_index = index_of(&de1337ed_message, &de1337_badword, 0);
                while let Some(index) = bad_index {
                    found.problems.push(format!("1337 badword: {badword}"));
                    message = replace_at_index_with_asterisks(&message, index, word_length)?;
                    de1337ed_message = de1337(&message);
                    bad_index = index_of(&de1337ed_message, &de1337_badword, 0);
                }
                if contains(&alpha_numeric(&de1337(&message)), &self.plain(&de1337_badword)) {
                    found.problems.push(format!("1 3 3 7   b a d w o r d: {badword}"));
                    if space_filtering {
                        message = filter_spaces(&message, &units(badword), true)?;
                    }
                }
            }
        }

        for (index, original) in goodwords_replacements.iter() {
            let index = *index as usize;
            let mut restored = substring(&message, 0, index)?.to_vec();
            restored.extend_from_slice(original);
            restored.extend_from_slice(tail(&message, index + original.len())?);
            message = restored;
        }

        for (index, code) in codes {
            let mut code = code;
            for badword in &self.badwords {
                let word = units(badword);
                if word.len() > 5 {
                    continue;
                }
                if contains(&code, &word) || contains(&de1337(&code), &de1337(&word)) {
                    found.problems.push(format!("format code badword: {badword}"));
                    code = units(if code.first() == Some(&at) { "@***@" } else { "~***~" });
                }
            }
            message = insert_at_position(&message, index, &code);
        }
        Ok(message)
    }
}
