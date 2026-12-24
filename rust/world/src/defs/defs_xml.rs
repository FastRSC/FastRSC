//! Upstream's definition XML as XStream reads it (`util/PersistenceManager.java`, XStream 1.4.18): an element per
//! field, named after the field.
//!
//! - XStream builds objects without running a constructor, so a field the XML leaves out is zero, false or null,
//!   never its initialiser. Records read here get the same.
//! - An element naming no field is a `ConversionException`, which upstream does not catch
//!   (`PersistenceManager.java:47` catches `IOException` only), so the boot fails.
//! - An int is `Long.decode` of the text (hex and octal allowed), accepted up to `0xFFFFFFFF` and wrapped; a boolean
//!   is true only for `true` in any case.
//! - Maps are `HashMap`s: a key given twice keeps its last value.

use std::path::Path;

use fastrsc_java::{JavaHash, decimal, number, string};

use super::{RateTable, SuccessRate};
use crate::error::WorldError;
use crate::io::gzip;
use crate::ordered::OrderedMap;
use crate::xml::{self, Element};

/// The root element of `defs/<name>` under `config_dir`, or of its `.gz` when the plain file does not exist
/// (`PersistenceManager.java:32-44`).
pub fn root(config_dir: &Path, name: &str) -> Result<Element, WorldError> {
    let mut file = config_dir.join(name);
    let mut gzipped = false;
    if !file.exists() {
        file = config_dir.join(format!("{name}.gz"));
        gzipped = true;
    }
    let mut bytes = std::fs::read(&file).map_err(|e| WorldError::file(&file, &e))?;
    let unreadable = || WorldError::io(format!("unreadable {}", file.display()));
    if gzipped {
        let contents = gzip::contents(&bytes);
        match contents.refusal {
            None => {}
            // GZIPInputStream's constructor reads the first header, before the parser has the stream.
            Some(gzip::Refusal::HeaderCutShort) => {
                return Err(WorldError { exception: "java.io.EOFException", message: None });
            }
            // The parser reports the stream's EOFException as a document cut short.
            Some(gzip::Refusal::CutShort) => return Err(unreadable()),
            // The trailer is read once the parser has had every byte, so after any fault it finds in them.
            Some(gzip::Refusal::Format("Corrupt GZIP trailer")) if xml::parse(&contents.bytes).is_err() => {
                return Err(unreadable());
            }
            Some(gzip::Refusal::Format(message)) => {
                return Err(WorldError::new("java.util.zip.ZipException", message));
            }
        }
        bytes = contents.bytes;
    }
    xml::parse(&bytes).map_err(|_| unreadable())
}

pub fn children(e: &Element) -> Vec<&Element> {
    e.children().collect()
}

/// A record read from an element, a field an element.
pub trait XmlObject: Default {
    /// The Java record's `getSimpleName`.
    const SIMPLE_NAME: &'static str;

    /// Sets the field `tag_name` names from `e`; false when no field has that name.
    fn set(&mut self, tag_name: &str, e: &Element) -> Result<bool, WorldError>;
}

/// A field's value from its element.
pub trait XmlValue: Sized {
    fn value(e: &Element) -> Result<Self, WorldError>;
}

/// An `<X-array>` of `T`.
pub fn array<T: XmlObject>(root: &Element) -> Result<Vec<T>, WorldError> {
    let mut out = Vec::new();
    for c in children(root) {
        out.push(object(c)?);
    }
    Ok(out)
}

/// A `<map>` of `<entry>` pairs: a key and a value element. Returned in the iteration order of the `HashMap` XStream
/// fills, so any walk over it is upstream's.
pub fn map<K: JavaHash + Ord + Clone, V: Clone>(
    root: &Element,
    key: impl Fn(&Element) -> Result<K, WorldError>,
    value: impl Fn(&Element) -> Result<V, WorldError>,
) -> Result<OrderedMap<K, V>, WorldError> {
    let mut hashed = fastrsc_java::HashMap::new();
    for entry in children(root) {
        let kv = children(entry);
        let element = |i: usize| {
            kv.get(i).copied().ok_or_else(|| {
                WorldError::index_out_of_bounds(format!("Index {i} out of bounds for length {}", kv.len()))
            })
        };
        let k = key(element(0)?)?;
        let v = value(element(1)?)?;
        hashed.put(k, v);
    }
    Ok(OrderedMap::from_hash_map(hashed))
}

pub fn int_value(e: &Element) -> Result<i32, WorldError> {
    parse_int(&e.text_content())
}

pub fn int_array(e: &Element) -> Result<Vec<i32>, WorldError> {
    let mut out = Vec::new();
    for c in children(e) {
        out.push(int_value(c)?);
    }
    Ok(out)
}

fn for_input_string(s: &str) -> WorldError {
    WorldError::number_format(format!("For input string: \"{s}\""))
}

/// XStream's `IntConverter`.
pub fn parse_int(s: &str) -> Result<i32, WorldError> {
    let value = number::decode_long(s).map_err(|_| WorldError::number_format(number::decode_message(s)))?;
    if value < i32::MIN as i64 || value > 0xFFFF_FFFF {
        return Err(for_input_string(s));
    }
    Ok(value as i32)
}

/// XStream's `ShortConverter`: decoded as an int, accepted up to `0xFFFF` and wrapped.
pub fn parse_short(s: &str) -> Result<i16, WorldError> {
    let value = number::decode_int(s).map_err(|_| WorldError::number_format(number::decode_message(s)))?;
    if value < i16::MIN as i32 || value > 0xFFFF {
        return Err(for_input_string(s));
    }
    Ok(value as i16)
}

/// A record read field by field, with every component the XML leaves out at its zero value.
pub fn object<T: XmlObject>(e: &Element) -> Result<T, WorldError> {
    let mut values = T::default();
    for field in children(e) {
        if !values.set(&field.tag_name, field)? {
            return Err(WorldError::illegal_argument(format!("No such field {}.{}", T::SIMPLE_NAME, field.tag_name)));
        }
    }
    Ok(values)
}

impl XmlValue for i32 {
    fn value(e: &Element) -> Result<i32, WorldError> {
        int_value(e)
    }
}

impl XmlValue for i16 {
    fn value(e: &Element) -> Result<i16, WorldError> {
        parse_short(&e.text_content())
    }
}

impl XmlValue for i64 {
    fn value(e: &Element) -> Result<i64, WorldError> {
        let s = e.text_content();
        number::decode_long(&s).map_err(|_| WorldError::number_format(number::decode_message(&s)))
    }
}

impl XmlValue for bool {
    fn value(e: &Element) -> Result<bool, WorldError> {
        Ok(string::equals_ignore_case("true", &e.text_content()))
    }
}

impl XmlValue for f64 {
    fn value(e: &Element) -> Result<f64, WorldError> {
        let s = e.text_content();
        decimal::parse_double(&s).map_err(|_| WorldError::number_format(decimal::parse_message(&s)))
    }
}

impl XmlValue for Option<String> {
    fn value(e: &Element) -> Result<Option<String>, WorldError> {
        Ok(Some(e.text_content()))
    }
}

impl<T: XmlObject> XmlValue for Option<Vec<T>> {
    fn value(e: &Element) -> Result<Option<Vec<T>>, WorldError> {
        let mut out = Vec::new();
        for item in children(e) {
            out.push(object(item)?);
        }
        Ok(Some(out))
    }
}

/// The components computed after the read, which no XML sets.
impl XmlValue for RateTable {
    fn value(_: &Element) -> Result<RateTable, WorldError> {
        Err(WorldError::illegal_argument("no XML conversion to class fastrsc.world.defs.RateTable"))
    }
}

impl XmlValue for SuccessRate {
    fn value(_: &Element) -> Result<SuccessRate, WorldError> {
        Err(WorldError::illegal_argument("no XML conversion to class fastrsc.world.defs.SuccessRate"))
    }
}
