//! `::world`, typed in any client on a realm's port (docs/launcher-tunnel.md §4.1, the launcher's `WorldCommand`).

use super::directory::Directory;
use crate::characters::{self, Characters, WriteError};

/// Whether `line`, a command as the client sent it without its `::`, is `::world`: its first word, any case.
pub fn is(line: &str) -> bool {
    let name = match line.find(' ') {
        None => line,
        Some(i) => crate::jstr::trim(&line[..i]),
    };
    crate::jstr::lower_root(name) == "world"
}

/// What answers a `::world`: its game messages, and the world written.
pub struct Answer {
    pub messages: Vec<String>,
    pub written: Option<String>,
}

/// The answer to `line`, a `::world` of `character`'s on world `on` of `realm`, its file written first.
pub fn answer(
    line: &str,
    character: &str,
    realm: &str,
    on: i32,
    next: &str,
    d: &Directory,
    files: &Characters,
) -> Result<Answer, WriteError> {
    let rest = match line.find(' ') {
        None => "",
        Some(i) => crate::jstr::trim(&line[i + 1..]),
    };
    if rest.is_empty() {
        return Ok(Answer { messages: status(realm, on, next, d), written: None });
    }
    let arg = crate::jstr::lower_root(rest);
    if arg == characters::DEFAULT {
        files.write(character, realm, characters::DEFAULT)?;
        return Ok(Answer {
            messages: vec!["Log out and back in to switch to the default world".into()],
            written: Some(characters::DEFAULT.into()),
        });
    }
    if !characters::number(&arg) {
        return Ok(Answer { messages: vec!["::world takes a world's number or default".into()], written: None });
    }
    let n: i32 = arg.parse().expect("a number");
    if d.world(realm, n).is_none() {
        return Ok(Answer { messages: vec![format!("There is no world {}", n)], written: None });
    }
    files.write(character, realm, &n.to_string())?;
    Ok(Answer { messages: vec![format!("Log out and back in to switch to world {}", n)], written: Some(n.to_string()) })
}

fn status(realm: &str, on: i32, next: &str, d: &Directory) -> Vec<String> {
    let where_ = if characters::number(next) {
        format!("world {}", next.parse::<i32>().expect("a number"))
    } else {
        match d.default_world(realm) {
            Some(w) => format!("the default world ({})", w.world),
            None => "the default world".into(),
        }
    };
    let mut worlds = d.worlds(realm);
    worlds.sort_by_key(|w| w.world);
    let each: Vec<String> = worlds
        .iter()
        .map(|w| {
            format!(
                "{}{}",
                w.world,
                if !w.live {
                    " (down)"
                } else if w.full {
                    " (full)"
                } else {
                    ""
                }
            )
        })
        .collect();
    vec![format!("You are on world {}; your next login goes to {}", on, where_), format!("Worlds: {}", each.join(", "))]
}
