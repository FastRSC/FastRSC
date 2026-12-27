//! `bot.userMemory`: one user's memory, shared by every bot of the user on every world and realm. A world's bots read it
//! as it stood when their tick began (a snapshot, `UserMemory::read`), and their tick's requests change it at the
//! tick's end, all of them at once and in the order sent, against what it holds then (`UserMemory::ask`), as no other
//! world's change can come between them. Another world's change is read at its next tick.
//!
//! The engine and the keeper speak in plain data: a user's requests in order (`Request`), each answered (`Answer`),
//! with the memory after them and its version; and the memory where it changed since a version a fleet read
//! (`read`), the change's notice. A keeper beyond the process (several engines, docs/hosted-engine.md §10) takes the
//! same: its answers come a tick or more later, its notices as the changes of other engines come.
//!
//! `Users` keeps it for one process, every world's fleets sharing one, and only while a fleet holds the user (`hold`,
//! `release`): a fleet holds each user it has bots of, and lets go of them with their last bot, once that bot's last
//! save went to its world. The last fleet to let go drops the user's memory; the user's next bot loads it again from
//! what its world kept (docs/hosted-engine.md §10).

use bot_lang::mem::{self, Kv, Op, UserRequest, apply};
use bot_lang::memtree::{self, Edited};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

/// A request of one user's memory.
#[derive(Clone, Debug)]
pub enum Request {
    /// A script's change or read of a key (`mem::apply`), with its arguments.
    Op { op: Op, key: String, args: Vec<Vec<u8>> },
    /// The memory editor's edits (docs/hosted-engine.md §10.1), JSON: made all or none, to the memory as it is then.
    Edit(Vec<u8>),
}

/// What a request came to.
#[derive(Debug)]
pub enum Answer {
    /// An op's: whether it did, and what it gives.
    Op(bool, mem::Answer),
    /// An edit's: done, or why it was refused; None for edits that are not the format.
    Edit(Option<Result<(), String>>),
}

/// The answers to a user's requests, in their order, and the memory after them: its version, moved on where one
/// changed it, and its bytes (`Kv::to_bytes`).
pub struct Answers {
    pub version: u64,
    pub bytes: Arc<[u8]>,
    pub answers: Vec<Answer>,
}

/// A keeper of each user's `bot.userMemory`, by the user's name. A user is read, asked and loaded only while held.
pub trait UserMemory: Send + Sync {
    /// A fleet holds `user`: their memory is kept until it lets go, made empty (version 0) where none held it.
    fn hold(&self, user: &str);
    /// A fleet lets go of `user`, held by it: the last to let go drops their memory.
    fn release(&self, user: &str);
    /// The user's memory where it changed since `version` (0 for never read): its version now and its bytes.
    fn read(&self, user: &str, version: u64) -> Option<(u64, Arc<[u8]>)>;
    /// `requests` done to the user's memory in their order, nothing else between them, each answered. None where no
    /// fleet holds the user.
    fn ask(&self, user: &str, requests: Vec<Request>) -> Option<Answers>;
    /// The user's memory as the world kept it, at `version` (`Kv::to_bytes`' bytes): taken where this holds an earlier
    /// version, as a process that started since does. Whether it was.
    fn load(&self, user: &str, version: u64, bytes: &[u8]) -> bool;
}

/// Every held user's memory in this process.
#[derive(Default)]
pub struct Users {
    by: Mutex<HashMap<String, Arc<Mutex<Held>>>>,
    /// The least version a change makes (`for_process`).
    floor: u64,
}

struct Held {
    /// The fleets holding the user.
    holders: usize,
    version: u64,
    bytes: Arc<[u8]>,
}

impl Users {
    pub fn new() -> Users {
        Users::default()
    }

    /// The keeper of a process of its own beside the worlds (`fastrsc-hosted`): a change's version is at least the
    /// process's start's milliseconds since the epoch, times 2^20, so every version a process makes is past any an
    /// earlier process made (a process makes at most a change a user a world tick, far under 2^20 a millisecond), and a
    /// version names one memory whichever world kept it (docs/hosted-engine.md §10).
    pub fn for_process() -> Users {
        let ms = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64);
        Users { floor: ms << 20, ..Users::default() }
    }

    /// The version a change of a memory at `version` makes.
    fn next(&self, version: u64) -> u64 {
        (version + 1).max(self.floor)
    }

    /// The users held.
    pub fn len(&self) -> usize {
        self.by.lock().unwrap_or_else(|e| e.into_inner()).len()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    fn of(&self, user: &str) -> Arc<Mutex<Held>> {
        self.held(user).unwrap_or_else(|| panic!("user {user:?} used while no fleet holds them"))
    }

    fn held(&self, user: &str) -> Option<Arc<Mutex<Held>>> {
        self.by.lock().unwrap_or_else(|e| e.into_inner()).get(user).cloned()
    }
}

impl UserMemory for Users {
    fn hold(&self, user: &str) {
        let mut by = self.by.lock().unwrap_or_else(|e| e.into_inner());
        let h = by.entry(user.to_owned()).or_insert_with(|| {
            Arc::new(Mutex::new(Held { holders: 0, version: 0, bytes: Kv::default().to_bytes().into() }))
        });
        h.lock().unwrap_or_else(|e| e.into_inner()).holders += 1;
    }

    fn release(&self, user: &str) {
        let mut by = self.by.lock().unwrap_or_else(|e| e.into_inner());
        let h = by.get(user).unwrap_or_else(|| panic!("user {user:?} let go of while no fleet holds them"));
        let left = {
            let mut h = h.lock().unwrap_or_else(|e| e.into_inner());
            h.holders -= 1;
            h.holders
        };
        if left == 0 {
            by.remove(user);
        }
    }

    fn read(&self, user: &str, version: u64) -> Option<(u64, Arc<[u8]>)> {
        let h = self.of(user);
        let h = h.lock().unwrap_or_else(|e| e.into_inner());
        (h.version != version).then(|| (h.version, h.bytes.clone()))
    }

    fn ask(&self, user: &str, requests: Vec<Request>) -> Option<Answers> {
        let h = self.held(user)?;
        let mut h = h.lock().unwrap_or_else(|e| e.into_inner());
        if h.holders == 0 {
            return None;
        }
        let mut kv = Kv::from_bytes(&h.bytes).expect("a user's memory as Kv::to_bytes wrote it");
        let mut changed = false;
        let answers = requests
            .into_iter()
            .map(|r| match r {
                Request::Op { op, key, args } => {
                    changed = true;
                    let args: Vec<&[u8]> = args.iter().map(|a| &a[..]).collect();
                    let (ok, a) = apply(&mut kv, op, &key, &args).unwrap_or((false, mem::Answer::Bytes(None)));
                    Answer::Op(ok, a)
                }
                Request::Edit(edits) => Answer::Edit(match memtree::edit_kv(&kv, &edits) {
                    Some(Edited::Done(after, _)) => {
                        kv = after;
                        changed = true;
                        Some(Ok(()))
                    }
                    Some(Edited::Refused(why, _)) => Some(Err(why)),
                    None => None,
                }),
            })
            .collect();
        if changed {
            h.version = self.next(h.version);
            h.bytes = kv.to_bytes().into();
        }
        Some(Answers { version: h.version, bytes: h.bytes.clone(), answers })
    }

    fn load(&self, user: &str, version: u64, bytes: &[u8]) -> bool {
        let h = self.of(user);
        let mut h = h.lock().unwrap_or_else(|e| e.into_inner());
        if h.version >= version || Kv::from_bytes(bytes).is_none() {
            return false;
        }
        h.version = version;
        h.bytes = bytes.into();
        true
    }
}

/// `requests`, a tick's of one user's bots on a world, done at `keeper` in the order sent and each answered; what the
/// user's memory is after them, and its version, for the world's bots to read next tick.
pub fn send(keeper: &dyn UserMemory, user: &str, requests: Vec<UserRequest>) -> (u64, Kv) {
    let asked = requests
        .iter()
        .map(|r| Request::Op { op: r.op, key: r.key.clone(), args: r.args.iter().map(|a| a.to_vec()).collect() })
        .collect();
    let a = keeper.ask(user, asked).unwrap_or_else(|| panic!("user {user:?} used while no fleet holds them"));
    for (r, answer) in requests.iter().zip(a.answers) {
        let Answer::Op(ok, answer) = answer else { unreachable!("an op's answer") };
        r.cell.answer(ok, answer);
    }
    (a.version, Kv::from_bytes(&a.bytes).expect("a user's memory as Kv::to_bytes wrote it"))
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use bot_lang::mem::num_bytes;

    /// Key `key` of `user`'s memory set to `n` at `users`, as a script's request does: the version after.
    pub(crate) fn put(users: &dyn UserMemory, user: &str, key: &str, n: f64) -> u64 {
        let set = Request::Op { op: Op::Set, key: key.into(), args: vec![num_bytes(n).to_vec()] };
        users.ask(user, vec![set]).expect("held").version
    }

    fn add(users: &Users, user: &str, n: f64) {
        let r = Request::Op { op: Op::AddAndGet, key: "n".into(), args: vec![num_bytes(n).to_vec()] };
        users.ask(user, vec![r]).expect("held");
    }

    #[test]
    fn a_change_is_read_by_every_reader_once_and_each_worlds_changes_stand() {
        let users = Users::new();
        users.hold("ann");
        users.hold("bob");
        assert!(users.read("ann", 0).is_none(), "a user never changed reads as the empty memory a fleet starts with");
        // Two worlds' ticks, each adding to one key: both stand, whichever went first.
        add(&users, "ann", 5.0);
        add(&users, "ann", 5.0);
        let (v, b) = users.read("ann", 0).expect("changed");
        assert_eq!(v, 2);
        assert_eq!(Kv::from_bytes(&b).expect("its bytes").get("n"), Some(&num_bytes(10.0)[..]));
        assert!(users.read("ann", v).is_none(), "nothing new since");
        assert!(users.read("bob", 0).is_none(), "each user's own");
    }

    #[test]
    fn requests_and_edits_are_done_in_their_order_and_each_answered() {
        let users = Users::new();
        users.hold("ann");
        let a = users
            .ask(
                "ann",
                vec![
                    Request::Op { op: Op::Set, key: "k".into(), args: vec![num_bytes(1.0).to_vec()] },
                    Request::Edit(br#"[{"at":[{"key":"k"}],"set":{"t":"text","v":"edited"}}]"#.to_vec()),
                    Request::Edit(br#"[{"at":[{"key":"nope"}],"delete":true}]"#.to_vec()),
                    Request::Edit(b"{".to_vec()),
                    Request::Op { op: Op::GetAndSet, key: "k".into(), args: vec![num_bytes(2.0).to_vec()] },
                ],
            )
            .expect("held");
        assert_eq!(a.version, 1, "one version for the requests at once");
        assert!(matches!(a.answers[0], Answer::Op(true, _)));
        assert!(matches!(a.answers[1], Answer::Edit(Some(Ok(())))), "{:?}", a.answers[1]);
        assert!(
            matches!(&a.answers[2], Answer::Edit(Some(Err(why))) if why == "No key \"nope\"."),
            "{:?}",
            a.answers[2]
        );
        assert!(matches!(&a.answers[3], Answer::Edit(Some(Err(_)))), "not JSON: {:?}", a.answers[3]);
        let Answer::Op(true, mem::Answer::Bytes(Some(v))) = &a.answers[4] else { panic!("{:?}", a.answers[4]) };
        assert_eq!(mem::show(v).as_deref(), Some("\"edited\""), "the edit is seen by the request after it");
        assert_eq!(users.read("ann", 0).map(|(v, b)| (v, b.to_vec())), Some((1, a.bytes.to_vec())));
        let none =
            users.ask("ann", vec![Request::Edit(br#"[{"at":[{"key":"x"}],"delete":true}]"#.to_vec())]).expect("held");
        assert_eq!(none.version, 1, "an edit refused changes nothing");
        assert!(users.ask("bob", Vec::new()).is_none(), "a user no fleet holds");
    }

    #[test]
    fn a_kept_memory_is_taken_only_over_an_earlier_version() {
        let users = Users::new();
        users.hold("ann");
        users.hold("bob");
        let mut kv = Kv::default();
        apply(&mut kv, Op::AddAndGet, "n", &[&num_bytes(5.0)]).expect("a number");
        assert!(users.load("ann", 7, &kv.to_bytes()), "a process that never changed it takes it");
        assert_eq!(users.read("ann", 0).map(|(v, b)| (v, b.to_vec())), Some((7, kv.to_bytes())));
        assert!(!users.load("ann", 7, &Kv::default().to_bytes()), "the same version again: what it holds stands");
        put(&users, "ann", "m", 1.0);
        assert!(!users.load("ann", 7, &kv.to_bytes()), "changed since: newer than what was kept");
        assert!(!users.load("bob", 3, &[0xff]), "bytes that are not a memory");
        assert!(users.read("bob", 0).is_none());
    }

    #[test]
    fn a_user_is_kept_while_held_and_dropped_with_the_last_holder() {
        let users = Users::new();
        users.hold("ann");
        users.hold("ann");
        put(&users, "ann", "m", 1.0);
        users.release("ann");
        assert_eq!(users.read("ann", 0).map(|(v, _)| v), Some(1), "another fleet holds them still");
        users.release("ann");
        assert!(users.is_empty(), "the last holder gone: nothing kept");
        assert!(users.ask("ann", Vec::new()).is_none(), "released");
        users.hold("ann");
        assert!(users.read("ann", 0).is_none(), "held again: empty until loaded");
        assert!(users.load("ann", 1, &Kv::default().to_bytes()), "what the world kept is taken");
        users.release("ann");
        assert!(users.is_empty());
    }

    #[test]
    fn a_process_changes_past_every_version_an_earlier_process_made() {
        let earlier = Users::for_process();
        earlier.hold("ann");
        let v = put(&earlier, "ann", "m", 1.0);
        assert!(v >= earlier.floor, "a first change starts at the floor");
        std::thread::sleep(std::time::Duration::from_millis(2));
        let users = Users::for_process();
        users.hold("ann");
        assert!(users.load("ann", v, &Kv::default().to_bytes()));
        let after = put(&users, "ann", "m", 2.0);
        assert!(after > v + 1, "past the earlier process's {v}, not one on from it");
    }

    #[test]
    #[should_panic(expected = "while no fleet holds them")]
    fn a_user_used_unheld_is_a_bug() {
        Users::new().read("ann", 0);
    }
}
