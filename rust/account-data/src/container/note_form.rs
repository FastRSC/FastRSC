use super::InventorySlot;

/// Which copies of an item an [`super::Inventory`] query counts. Without bank notes all three agree.
#[allow(non_camel_case_types)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum NoteForm {
    /// The item itself, the copies that can be used; the default of every form-less query.
    UNNOTED,

    /// Its bank notes only.
    NOTED,

    /// Every copy, noted or not.
    BOTH,
}

impl NoteForm {
    pub const VALUES: [NoteForm; 3] = [NoteForm::UNNOTED, NoteForm::NOTED, NoteForm::BOTH];

    pub fn name(self) -> &'static str {
        match self {
            NoteForm::UNNOTED => "UNNOTED",
            NoteForm::NOTED => "NOTED",
            NoteForm::BOTH => "BOTH",
        }
    }

    pub fn admits(self, noted: bool) -> bool {
        match self {
            NoteForm::UNNOTED => !noted,
            NoteForm::NOTED => noted,
            NoteForm::BOTH => true,
        }
    }

    pub fn admits_slot(self, slot: &InventorySlot) -> bool {
        self.admits(slot.noted)
    }
}
