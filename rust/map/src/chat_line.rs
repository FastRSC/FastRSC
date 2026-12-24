//! `ChatLine.java`: a line of a world's chat as its feed sent it, or as an audience is sent it ([`crate::map_hub`]).

use std::sync::Arc;

/// A line of chat. `fields` as `ChatLine.java`'s record components: `seq` counts the world's lines from 1, `at` when
/// the service read it (epoch ms), `kind` `public`, `private`, `clan` or `global`, `from_index` the sender's player key
/// (the feed's index as the feed sent it, the audience's key as an audience is sent it; -1 for none), `to` a private
/// line's recipient or a clan line's clan, `hearers` the players whose clients were sent it by [`name`]'s fold (sorted,
/// each once), `invisible_group` the sender's group when it was invisible staff, else -1.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChatLine {
    pub seq: i64,
    pub tick: i64,
    pub at: i64,
    pub kind: Arc<str>,
    pub from: Arc<str>,
    pub from_index: i64,
    pub to: Option<Arc<str>>,
    pub text: Arc<str>,
    pub hearers: Arc<[String]>,
    pub invisible_group: i64,
}

impl ChatLine {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        seq: i64,
        tick: i64,
        at: i64,
        kind: &str,
        from: &str,
        from_index: i64,
        to: Option<&str>,
        text: &str,
        hearers: impl IntoIterator<Item = String>,
        invisible_group: i64,
    ) -> ChatLine {
        let mut h: Vec<String> = hearers.into_iter().collect();
        h.sort();
        h.dedup();
        ChatLine {
            seq,
            tick,
            at,
            kind: kind.into(),
            from: from.into(),
            from_index,
            to: to.map(Into::into),
            text: text.into(),
            hearers: h.into(),
            invisible_group,
        }
    }

    /// The line with its sender keyed `from_index`, no hearers and no invisible group: `MapHub.asHeard`'s copy.
    pub fn as_heard(&self, from_index: i64) -> ChatLine {
        ChatLine { from_index, hearers: Arc::from(Vec::new()), invisible_group: -1, ..self.clone() }
    }

    /// Whether the line is in the chat of a player of `names` ([`name`]'s): one they sent, or one sent to their client.
    pub fn reaches(&self, names: &dyn Fn(&str) -> bool) -> bool {
        names(&name(&self.from)) || self.hearers.iter().any(|h| names(h))
    }

    pub fn hears(&self, name: &str) -> bool {
        self.hearers.binary_search_by(|h| h.as_str().cmp(name)).is_ok()
    }
}

/// A player's name as lines and logins are matched by, folded as the game folds a name to its hash: lower case
/// (`toLowerCase(Locale.ROOT)`), every UTF-16 unit but a letter or a digit a space, trimmed, and cut to 12.
pub fn name(name: &str) -> String {
    let mut out = String::with_capacity(name.len());
    for c in fastrsc_java::string::to_lower_case(name).chars() {
        if c.is_ascii_lowercase() || c.is_ascii_digit() {
            out.push(c);
        } else {
            for _ in 0..c.len_utf16() {
                out.push(' ');
            }
        }
    }
    let folded = out.trim_matches(' ');
    folded[..folded.len().min(12)].to_string()
}
