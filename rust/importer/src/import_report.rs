//! `fastrsc.backbone.importer.ImportReport`: what an import did with each account it was handed: imported, or
//! refused at which hook and why.

use crate::import_policy::Candidate;
use std::fmt;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    Imported,
    Refused,
}

/// `hook`: for a refusal, the policy hook or step that refused: realm, name, repeat, sanctions, market, group or
/// translate. `identity_id`: the account made, 0 for none. `warnings`: what was carried imperfectly or kept aside,
/// for an import that went ahead.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    pub candidate: Candidate,
    pub outcome: Outcome,
    pub hook: Option<String>,
    pub why: Option<String>,
    pub realm: Option<String>,
    pub identity_id: i64,
    pub character_id: i64,
    pub import_id: i64,
    pub warnings: Vec<String>,
}

impl Entry {
    /// The warnings as the report prints them and the `imports` row keeps them.
    pub fn text(warnings: &[String]) -> String {
        warnings.join("; ")
    }
}

/// `String.valueOf` of a nullable string.
fn shown(s: &Option<String>) -> &str {
    s.as_deref().unwrap_or("null")
}

impl fmt::Display for Entry {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let c = &self.candidate;
        let who = format!("{}#{} {}", c.source_server, c.source_account, c.username);
        if self.outcome == Outcome::Imported {
            write!(f, "{who}: imported into {} as character {}", shown(&self.realm), self.character_id)?;
            if !self.warnings.is_empty() {
                write!(f, " [{}]", Entry::text(&self.warnings))?;
            }
            Ok(())
        } else {
            write!(f, "{who}: refused at {}: {}", shown(&self.hook), shown(&self.why))
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ImportReport {
    pub entries: Vec<Entry>,
}

impl ImportReport {
    pub fn refused(&self) -> Vec<&Entry> {
        self.entries.iter().filter(|e| e.outcome == Outcome::Refused).collect()
    }

    pub fn imported(&self) -> Vec<&Entry> {
        self.entries.iter().filter(|e| e.outcome == Outcome::Imported).collect()
    }

    pub(crate) fn of(entries: Vec<Entry>) -> ImportReport {
        ImportReport { entries }
    }
}

impl fmt::Display for ImportReport {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for e in &self.entries {
            writeln!(f, "{e}")?;
        }
        Ok(())
    }
}
