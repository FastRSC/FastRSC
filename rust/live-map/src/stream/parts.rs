//! `Parts`: a record or map laid out as topic records, so that a viewer is sent only the parts that changed. Keys,
//! from which a viewer assembles the object again as Jackson would write it:
//!
//! - `name`: a field, under its JSON name and left out as Jackson would leave it out;
//! - `name[]` and `name[]/key`: a list field, one record per element;
//! - `name{}` and `name/key`: a map field, one record per entry;
//! - `name.` and `name.child`: a nested record, one record per field.

use fastrsc_java::map::LinkedHashMap;

use crate::obj::{Obj, Record};
use crate::stream::keyed::put;

/// `Parts.MARKER`.
const MARKER: i32 = 0;

pub struct Parts {
    parts: Vec<(String, Obj)>,
}

impl Parts {
    /// `Parts.of(Record)`; a value that is no record has no fields.
    pub fn of(record: &Obj) -> Parts {
        let mut p = Parts { parts: Vec::new() };
        if let Obj::Record(r) = record {
            p.add_fields("", r);
        }
        p
    }

    /// `Parts.of(Map)`.
    pub fn of_map(map: Vec<(String, Obj)>) -> Parts {
        let mut p = Parts { parts: Vec::new() };
        for (k, v) in map {
            put(&mut p.parts, k, v);
        }
        p
    }

    /// Splits the list field `name` into one record per element, keyed by `key`.
    pub fn list(mut self, name: &str, key: impl Fn(&Obj) -> String) -> Parts {
        let Some(Obj::List(list)) = self.get(name).cloned() else { return self };
        self.remove(name);
        put(&mut self.parts, format!("{name}[]"), Obj::Int(MARKER));
        let mut seen: LinkedHashMap<String, i32> = LinkedHashMap::new();
        for element in list {
            let k = key(&element);
            let n = seen.peek(&k).map_or(1, |n| n + 1);
            seen.put(k.clone(), n);
            let at = if n == 1 { k } else { format!("{k}~{n}") };
            put(&mut self.parts, format!("{name}[]/{at}"), element);
        }
        self
    }

    /// Splits the map field `name` into one record per entry.
    pub fn map(mut self, name: &str) -> Parts {
        let Some(Obj::Map(map)) = self.get(name).cloned() else { return self };
        self.remove(name);
        put(&mut self.parts, format!("{name}{{}}"), Obj::Int(MARKER));
        for (k, v) in map {
            put(&mut self.parts, format!("{name}/{k}"), v);
        }
        self
    }

    /// Splits the record field `name` into one record per field, named `name.field`.
    pub fn nest(mut self, name: &str) -> Parts {
        let Some(Obj::Record(nested)) = self.get(name).cloned() else { return self };
        self.remove(name);
        put(&mut self.parts, format!("{name}."), Obj::Int(MARKER));
        self.add_fields(&format!("{name}."), &nested);
        self
    }

    /// Leaves out the fields `names`.
    pub fn drop(mut self, names: &[&str]) -> Parts {
        for name in names {
            self.remove(name);
        }
        self
    }

    pub fn to_map(self) -> Vec<(String, Obj)> {
        self.parts
    }

    fn get(&self, name: &str) -> Option<&Obj> {
        self.parts.iter().find(|(k, _)| k == name).map(|(_, v)| v)
    }

    fn remove(&mut self, name: &str) {
        self.parts.retain(|(k, _)| k != name);
    }

    fn add_fields(&mut self, prefix: &str, record: &Record) {
        for f in record.fields.iter().filter(|f| f.written) {
            put(&mut self.parts, format!("{prefix}{}", f.name), f.value.clone());
        }
    }
}
