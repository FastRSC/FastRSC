//! The plugin classes upstream acts on as it loads a data root's `plugins.jar`, in load order, with the triggers
//! each implements: the reference draws one `plugin-order` value per class with triggers at boot (reference
//! `PluginHandler.java:125-126`), which decides each one's place in a trigger's order, and fastrsc draws the same.
//!
//! Upstream loads every top-level class of the jar in entry order (`PluginJarLoader.java:43-55`), takes the first
//! `DefaultHandler` aside, and for every other class registers a minigame and a quest with the world, runs a
//! registrar's `init`, and makes an instance of one whose type hierarchy implements a trigger
//! (`PluginHandler.java:76-133`). A class that does none of these is never made. Hierarchies are read from the class
//! files. Of the core supertypes plugins extend, only `AbstractShop` implements triggers (`AbstractShop.java:12`).

use fastrsc_world::io::zip::ZipFile;
use std::collections::{BTreeSet, HashMap, HashSet};

const TRIGGERS: &str = "com/openrsc/server/plugins/triggers/";
const DEFAULT_HANDLER: &str = "com/openrsc/server/plugins/DefaultHandler";
/// The core types whose classes the loader registers with the world or runs (PluginHandler.java:82-94).
const REGISTERING: [&str; 3] = [
    "com/openrsc/server/plugins/MiniGameInterface",
    "com/openrsc/server/plugins/QuestInterface",
    "com/openrsc/server/plugins/AbstractRegistrar",
];
/// The core supertype plugins extend that implements triggers, and its triggers (AbstractShop.java:12).
const ABSTRACT_SHOP: &str = "com/openrsc/server/plugins/AbstractShop";
const ABSTRACT_SHOP_TRIGGERS: [&str; 2] =
    ["com/openrsc/server/plugins/triggers/OpNpcTrigger", "com/openrsc/server/plugins/triggers/TalkNpcTrigger"];

struct ClassInfo {
    name: String,
    super_name: Option<String>,
    interfaces: Vec<String>,
}

/// A plugin class the loader acts on: its binary name, the simple names of the triggers it implements (none for a
/// minigame, quest or registrar with no trigger), and whether it is a minigame, a quest or a registrar.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Instance {
    pub name: String,
    pub triggers: BTreeSet<String>,
    pub registers: bool,
}

/// A census as [`text`] writes it, in a data root that carries it in place of its `plugins.jar`.
pub const FILE: &str = "plugins.census";

/// `instances` as text, one a line in their order: the name, whether it registers (`1` or `0`), and its triggers
/// joined by commas, tab-separated. [`parse`] reads back what it was given.
pub fn text(instances: &[Instance]) -> String {
    let mut out = String::new();
    for i in instances {
        out.push_str(&i.name);
        out.push('\t');
        out.push(if i.registers { '1' } else { '0' });
        out.push('\t');
        out.push_str(&i.triggers.iter().map(String::as_str).collect::<Vec<_>>().join(","));
        out.push('\n');
    }
    out
}

/// The instances of a census's [`text`].
pub fn parse(text: &str) -> Result<Vec<Instance>, String> {
    let mut out = Vec::new();
    for line in text.split('\n') {
        if line.is_empty() {
            continue;
        }
        let f: Vec<&str> = line.split('\t').collect();
        if f.len() != 3 || !(f[1] == "0" || f[1] == "1") {
            return Err(format!("not a census line: {line}"));
        }
        let mut triggers = BTreeSet::new();
        if !f[2].is_empty() {
            // `String.split(",")` drops trailing empty strings.
            let mut parts: Vec<&str> = f[2].split(',').collect();
            while parts.last().is_some_and(|p| p.is_empty()) {
                parts.pop();
            }
            triggers.extend(parts.into_iter().map(str::to_string));
        }
        out.push(Instance { name: f[0].to_string(), triggers, registers: f[1] == "1" });
    }
    Ok(out)
}

/// The plugin classes upstream acts on from the jar whose bytes are `jar`, in load order; none when there is no
/// jar.
pub fn instances(jar: Option<Vec<u8>>) -> Result<Vec<Instance>, String> {
    let Some(jar) = jar else { return Ok(Vec::new()) };
    let zip = ZipFile::open(jar).map_err(|e| e.to_string())?;
    let mut loaded: Vec<String> = Vec::new();
    let mut by_name: HashMap<String, ClassInfo> = HashMap::new();
    for name in zip.names() {
        if !name.ends_with(".class") {
            continue;
        }
        let bytes = zip.read(&name, usize::MAX).map_err(|e| e.to_string())?.expect("an entry the directory names");
        let info = read(&bytes)?;
        if !name.contains('$') {
            loaded.push(info.name.clone());
        }
        by_name.insert(info.name.clone(), info);
    }
    let mut instances = Vec::new();
    let mut default_taken = false;
    for c in &loaded {
        let types = hierarchy(c, &by_name);
        if !default_taken && types.contains(DEFAULT_HANDLER) {
            default_taken = true;
            continue;
        }
        let triggers: BTreeSet<String> =
            types.iter().filter_map(|t| t.strip_prefix(TRIGGERS)).map(str::to_string).collect();
        let registers = REGISTERING.iter().any(|r| types.contains(*r));
        if !triggers.is_empty() || registers {
            instances.push(Instance { name: c.replace('/', "."), triggers, registers });
        }
    }
    Ok(instances)
}

fn hierarchy(name: &str, by_name: &HashMap<String, ClassInfo>) -> HashSet<String> {
    let mut out = HashSet::new();
    let mut todo: Vec<Option<String>> = vec![Some(name.to_string())];
    while let Some(t) = todo.pop() {
        let Some(t) = t else { continue };
        if !out.insert(t.clone()) {
            continue;
        }
        if let Some(info) = by_name.get(&t) {
            todo.push(info.super_name.clone());
            todo.extend(info.interfaces.iter().cloned().map(Some));
        }
        if t == ABSTRACT_SHOP {
            todo.extend(ABSTRACT_SHOP_TRIGGERS.iter().map(|s| Some(s.to_string())));
        }
    }
    out
}

struct In<'a> {
    bytes: &'a [u8],
    at: usize,
}

impl In<'_> {
    fn take(&mut self, n: usize) -> Result<&[u8], String> {
        let end = self.at.checked_add(n).filter(|&e| e <= self.bytes.len()).ok_or("java.io.EOFException")?;
        let s = &self.bytes[self.at..end];
        self.at = end;
        Ok(s)
    }

    fn u8(&mut self) -> Result<usize, String> {
        Ok(self.take(1)?[0] as usize)
    }

    fn u16(&mut self) -> Result<usize, String> {
        let b = self.take(2)?;
        Ok(u16::from_be_bytes([b[0], b[1]]) as usize)
    }
}

/// A class file's own name, superclass and interfaces (JVMS §4.1), from its constant pool. A name is read as UTF-8:
/// a class name with a character the class file's modified UTF-8 writes otherwise (U+0000, or one past the basic
/// plane) would read differently, and no plugin has one.
fn read(bytes: &[u8]) -> Result<ClassInfo, String> {
    let mut i = In { bytes, at: 0 };
    i.take(4)?;
    i.u16()?;
    i.u16()?;
    let n = i.u16()?;
    let mut utf8: Vec<Option<String>> = vec![None; n];
    let mut class_index = vec![0usize; n];
    let mut k = 1;
    while k < n {
        let tag = i.u8()?;
        match tag {
            1 => {
                let len = i.u16()?;
                utf8[k] = Some(String::from_utf8_lossy(i.take(len)?).into_owned());
            }
            3 | 4 => {
                i.take(4)?;
            }
            5 | 6 => {
                i.take(8)?;
                k += 1;
            }
            7 => class_index[k] = i.u16()?,
            8 | 16 | 19 | 20 => {
                i.u16()?;
            }
            9 | 10 | 11 | 12 | 17 | 18 => {
                i.take(4)?;
            }
            15 => {
                i.u8()?;
                i.u16()?;
            }
            _ => return Err(format!("constant pool tag {tag}")),
        }
        k += 1;
    }
    i.u16()?;
    let name_at = |at: usize| -> Result<String, String> {
        let index = *class_index.get(at).ok_or("a class index past the constant pool")?;
        utf8.get(index).cloned().flatten().ok_or_else(|| "a class with no name".to_string())
    };
    let this = i.u16()?;
    let name = name_at(this)?;
    let sup = i.u16()?;
    let super_name = if sup == 0 { None } else { Some(name_at(sup)?) };
    let count = i.u16()?;
    let mut interfaces = Vec::with_capacity(count);
    for _ in 0..count {
        let at = i.u16()?;
        interfaces.push(name_at(at)?);
    }
    Ok(ClassInfo { name, super_name, interfaces })
}
