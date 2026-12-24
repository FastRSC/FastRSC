//! A world's view generators, one per family, each made as the first client of its family needs it. Game thread.

use super::client_profile::{ClientProfile, Family};
use super::codecs;
use super::view_generator::ViewGenerator;

pub struct ViewGenerators {
    /// The world's `want_bank_notes`.
    notes: bool,
    by_family: Vec<Option<Box<dyn ViewGenerator>>>,
}

impl ViewGenerators {
    pub fn new(notes: bool) -> ViewGenerators {
        ViewGenerators { notes, by_family: Family::VALUES.iter().map(|_| None).collect() }
    }

    pub fn of(&mut self, profile: &ClientProfile) -> &mut dyn ViewGenerator {
        let notes = self.notes;
        self.by_family[profile.family.ordinal()]
            .get_or_insert_with(|| codecs::view_generator(profile.family, notes))
            .as_mut()
    }
}
