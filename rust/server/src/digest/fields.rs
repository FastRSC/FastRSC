//! Where an entity's fields go.

/// Where an entity's fields go: [`super::Canon`] for its hash, or [`super::DumpJson`] for the dump. A
/// [`Fields::list`] is followed by exactly `count` elements, then [`Fields::close`]; an element of several fields is
/// wrapped in [`Fields::item`] and [`Fields::close`]. A list element of one field has no name. Field names only
/// label the dump.
pub trait Fields {
    fn num(&mut self, name: Option<&str>, v: i64);
    fn bool(&mut self, name: &str, v: bool);
    fn str(&mut self, name: &str, v: &str);
    fn opt_str(&mut self, name: Option<&str>, v: Option<&str>);
    fn list(&mut self, name: &str, count: i32);
    fn item(&mut self);
    fn close(&mut self);
}
