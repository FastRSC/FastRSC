//! A record's components by their Java names, and the text the world image's dump writes a value as: what the Java
//! module's `RecordShape`s give it without reflection, a macro gives here.

use std::collections::BTreeSet;

/// A value as the dump writes it.
pub trait Dump {
    /// On one line: a number in decimal, a double as its bits, text between quotes, a record as `{name=value,...}`, a
    /// list as `[a,b]`, a map as `{key:value,...}`, a null as `null`.
    fn dump(&self, out: &mut String);

    /// Under `path`: a collection an element a line after its size, in its iteration order; any other value on one line.
    fn dump_lines(&self, path: &str, out: &mut String) {
        out.push_str(path);
        out.push('=');
        self.dump(out);
        out.push('\n');
    }
}

/// A record: its components' Java names, in order.
pub trait Record: Dump {
    fn names() -> &'static [String];

    /// Each component under `path` and its name.
    fn dump_fields(&self, path: &str, out: &mut String);
}

/// The Java name of a field: `explicit`'s when it gives one, else the field's name in camel case.
pub fn java_name(field: &str, explicit: &[&str]) -> String {
    if let Some(name) = explicit.first() {
        return name.to_string();
    }
    let mut out = String::new();
    let mut upper = false;
    for c in field.strip_prefix("r#").unwrap_or(field).chars() {
        if c == '_' {
            upper = true;
        } else if upper {
            out.push(c.to_ascii_uppercase());
            upper = false;
        } else {
            out.push(c);
        }
    }
    out
}

/// A struct that is a Java record: its components in declaration order, each named in snake case for the record's
/// camel-case component, or `as "name"` where the two differ otherwise.
macro_rules! record {
    ($(#[$meta:meta])* $vis:vis struct $name:ident {
        $($(#[$fmeta:meta])* $fvis:vis $field:ident $(as $java:literal)? : $ty:ty),* $(,)?
    }) => {
        $(#[$meta])*
        #[derive(Clone, Debug, PartialEq, Default)]
        $vis struct $name {
            $($(#[$fmeta])* $fvis $field: $ty),*
        }

        impl $crate::shape::Record for $name {
            fn names() -> &'static [String] {
                static NAMES: std::sync::OnceLock<Vec<String>> = std::sync::OnceLock::new();
                NAMES.get_or_init(|| vec![$($crate::shape::java_name(stringify!($field), &[$($java)?])),*])
            }

            fn dump_fields(&self, path: &str, out: &mut String) {
                let mut names = <Self as $crate::shape::Record>::names().iter();
                $(
                    let name = names.next().expect("a name a field");
                    $crate::shape::Dump::dump_lines(&self.$field, &format!("{path}.{name}"), out);
                )*
            }
        }

        impl $crate::shape::Dump for $name {
            fn dump(&self, out: &mut String) {
                let mut names = <Self as $crate::shape::Record>::names().iter();
                let mut separator = '{';
                $(
                    out.push(separator);
                    separator = ',';
                    out.push_str(names.next().expect("a name a field"));
                    out.push('=');
                    $crate::shape::Dump::dump(&self.$field, out);
                )*
                let _ = separator;
                out.push('}');
            }
        }
    };
}
pub(crate) use record;

/// A [`record!`] that is also read from definition XML, an element a field.
macro_rules! xml_record {
    ($(#[$meta:meta])* $vis:vis struct $name:ident {
        $($(#[$fmeta:meta])* $fvis:vis $field:ident $(as $java:literal)? : $ty:ty),* $(,)?
    }) => {
        $crate::shape::record! {
            $(#[$meta])*
            $vis struct $name {
                $($(#[$fmeta])* $fvis $field $(as $java)? : $ty),*
            }
        }

        impl $crate::defs::defs_xml::XmlObject for $name {
            const SIMPLE_NAME: &'static str = stringify!($name);

            fn set(&mut self, tag_name: &str, e: &$crate::xml::Element) -> Result<bool, $crate::error::WorldError> {
                let mut names = <Self as $crate::shape::Record>::names().iter();
                $(
                    if names.next().expect("a name a field") == tag_name {
                        self.$field = $crate::defs::defs_xml::XmlValue::value(e)?;
                        return Ok(true);
                    }
                )*
                Ok(false)
            }
        }
    };
}
pub(crate) use xml_record;

/// Text between quotes: printable ASCII as it is, a quote, a backslash and every other UTF-16 unit as `\uXXXX`.
pub fn quote(s: &str, out: &mut String) {
    out.push('"');
    for u in s.encode_utf16() {
        if !(0x20..=0x7e).contains(&u) || u == b'"' as u16 || u == b'\\' as u16 {
            out.push_str(&format!("\\u{u:04x}"));
        } else {
            out.push(u as u8 as char);
        }
    }
    out.push('"');
}

macro_rules! dump_integers {
    ($($t:ty),*) => {$(
        impl Dump for $t {
            fn dump(&self, out: &mut String) {
                out.push_str(&self.to_string());
            }
        }
    )*};
}

dump_integers!(i16, i32, i64, usize, bool);

/// A double's bits, sixteen hex digits.
impl Dump for f64 {
    fn dump(&self, out: &mut String) {
        out.push_str(&format!("{:016x}", self.to_bits()));
    }
}

impl Dump for String {
    fn dump(&self, out: &mut String) {
        quote(self, out);
    }
}

impl Dump for &str {
    fn dump(&self, out: &mut String) {
        quote(self, out);
    }
}

/// A reference that may be null.
impl<T: Dump> Dump for Option<T> {
    fn dump(&self, out: &mut String) {
        match self {
            Some(v) => v.dump(out),
            None => out.push_str("null"),
        }
    }

    fn dump_lines(&self, path: &str, out: &mut String) {
        match self {
            Some(v) => v.dump_lines(path, out),
            None => out.push_str(&format!("{path}=null\n")),
        }
    }
}

pub(crate) fn dump_sequence<'a, T: Dump + 'a>(items: impl Iterator<Item = &'a T>, out: &mut String) {
    out.push('[');
    for (i, v) in items.enumerate() {
        if i > 0 {
            out.push(',');
        }
        v.dump(out);
    }
    out.push(']');
}

pub(crate) fn dump_sequence_lines<'a, T: Dump + 'a>(
    size: usize,
    items: impl Iterator<Item = &'a T>,
    path: &str,
    out: &mut String,
) {
    out.push_str(&format!("{path}.size={size}\n"));
    for (i, v) in items.enumerate() {
        out.push_str(&format!("{path}[{i}]="));
        v.dump(out);
        out.push('\n');
    }
}

impl<T: Dump> Dump for Vec<T> {
    fn dump(&self, out: &mut String) {
        dump_sequence(self.iter(), out);
    }

    fn dump_lines(&self, path: &str, out: &mut String) {
        dump_sequence_lines(self.len(), self.iter(), path, out);
    }
}

impl<T: Dump> Dump for [T] {
    fn dump(&self, out: &mut String) {
        dump_sequence(self.iter(), out);
    }

    fn dump_lines(&self, path: &str, out: &mut String) {
        dump_sequence_lines(self.len(), self.iter(), path, out);
    }
}

impl<T: Dump> Dump for BTreeSet<T> {
    fn dump(&self, out: &mut String) {
        dump_sequence(self.iter(), out);
    }

    fn dump_lines(&self, path: &str, out: &mut String) {
        dump_sequence_lines(self.len(), self.iter(), path, out);
    }
}
