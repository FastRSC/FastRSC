//! The names a script may use besides its own, from the lab's `lang/api.ts` (build.rs), the library's module, and the
//! defs it names, both realms', from the lab's `gamedata/defs.ts` (build.rs).

/// How many arguments a name takes, the fewest and the most.
pub type Arity = (u32, u32);

include!(concat!(env!("OUT_DIR"), "/api.rs"));

/// One kind of def: by id, its name and its commands (an item's list; the rest's two slots, "" where a slot has none).
pub struct DefTable {
    pub kind: &'static str,
    /// The stock game's count of defs of the kind: those from it on are Kimchi's own.
    pub stock: u32,
    pub names: &'static [&'static str],
    pub commands: &'static [&'static [&'static str]],
    /// The stock defs whose commands Kimchi's conf changes, by id, as Kimchi has them.
    pub kimchi: &'static [(u32, &'static [&'static str])],
    /// By id, the facts of each def the compiler knows (build.rs `facts`), by their names.
    pub facts: &'static [&'static [(&'static str, Fact)]],
    /// The stock defs' facts as Kimchi has them where its conf changes them, by id.
    pub kimchi_facts: &'static [(u32, &'static [(&'static str, Fact)])],
    pub constants: &'static [(&'static str, u32)],
}

/// A fact of a def, as the host answers it: a number, a flag, a text, or a skill by its id (`Set::Skill`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Fact {
    Num(f64),
    Bool(bool),
    Text(&'static str),
    Skill(u16),
}

include!(concat!(env!("OUT_DIR"), "/defs.rs"));

impl DefTable {
    /// The def's commands in the realm, Kimchi's when `kimchi`.
    pub fn commands_of(&self, id: u32, kimchi: bool) -> &'static [&'static str] {
        if kimchi && let Some((_, c)) = self.kimchi.iter().find(|(i, _)| *i == id) {
            return c;
        }
        self.commands.get(id as usize).copied().unwrap_or(&[])
    }

    /// The def's fact `name` where it is the same on every realm that has the def, as the host would answer it: its
    /// id, and its facts of `facts` but those Kimchi's conf changes; None for any other, and for Kimchi's own defs.
    pub fn known(&self, id: u32, name: &str) -> Option<Fact> {
        if name == "id" {
            return Some(Fact::Num(id as f64));
        }
        if id >= self.stock {
            return None;
        }
        let of = |facts: &[(&str, Fact)]| facts.iter().find(|(n, _)| *n == name).map(|(_, f)| *f);
        let radium = of(self.facts.get(id as usize)?)?;
        match self.kimchi_facts.iter().find(|(i, _)| *i == id) {
            Some((_, k)) if of(k) != Some(radium) => None,
            _ => Some(radium),
        }
    }

    /// The constant's id; None when the kind has no such constant.
    pub fn constant(&self, name: &str) -> Option<u32> {
        self.constants.iter().find(|(n, _)| *n == name).map(|(_, id)| *id)
    }

    /// The ids of the defs named `name`, of either realm.
    pub fn named(&self, name: &str) -> Vec<u32> {
        self.names.iter().enumerate().filter(|(_, x)| **x == name).map(|(i, _)| i as u32).collect()
    }

    /// The constants of a def, or its id when it has none: how an error names it.
    pub fn called(&self, id: u32, of: &str) -> String {
        let names: Vec<String> =
            self.constants.iter().filter(|(_, i)| *i == id).map(|(n, _)| format!("{of}.{n}")).collect();
        if names.is_empty() { format!("{of}.byId({id})") } else { names.join(" or ") }
    }
}

/// A name's arguments in one of the tables; None when it is not there.
pub fn arity(table: &[(&str, Arity)], name: &str) -> Option<Arity> {
    table.iter().find(|(n, _)| *n == name).map(|(_, a)| *a)
}

/// The built-in library's module, as a script imports it.
pub const LIBRARY_MODULE: &str = "@fastrsc/library";
