//! `openrsc.nav.Charge`.

use fastrsc_account_data::cache::CacheValues;
use fastrsc_account_data::container::Inventory;
use fastrsc_game_data::data::item_id;

/// A kind of charge an item holds, which a transport can spend like an item ([`crate::transport::Consumed`]). A fare
/// names it by [`Charge::id`], a negative number, so it never meets an item id. What an account holds of it is worked
/// out from the items it carries and the player-cache int the server counts the uses in.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Charge {
    /// The charged dragonstone amulet's rubs: 4 an amulet. The server counts the rubs since an amulet last reverted
    /// in `charged_ds_amulet`, shared by every amulet carried, and reverts the rubbed one on the 4th; an untracked key
    /// counts as 0 rubs.
    ///
    /// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/misc/DragonstoneAmulet.java#L121>
    /// and <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/misc/DragonstoneAmulet.java#L128>.
    DRAGONSTONE_AMULET,
}

impl Charge {
    pub const VALUES: [Charge; 1] = [Charge::DRAGONSTONE_AMULET];

    fn ordinal(self) -> i32 {
        Charge::VALUES.iter().position(|&c| c == self).expect("a charge") as i32
    }

    /// The id a fare names it by: -1 for the first constant, -2 for the next, and so on.
    pub fn id(self) -> i32 {
        -1 - self.ordinal()
    }

    /// The item that holds the charges.
    pub fn item(self) -> i32 {
        match self {
            Charge::DRAGONSTONE_AMULET => item_id::CHARGED_DRAGONSTONE_AMULET,
        }
    }

    /// The player-cache int that counts the uses made of the item in use, 0 when untracked.
    pub fn uses_key(self) -> &'static str {
        match self {
            Charge::DRAGONSTONE_AMULET => "charged_ds_amulet",
        }
    }

    /// The charges a fresh item holds.
    pub fn per_item(self) -> i32 {
        match self {
            Charge::DRAGONSTONE_AMULET => 4,
        }
    }

    /// The charges `pack` holds: [`Charge::per_item`] for each [`Charge::item`] carried, worn or not, less the uses
    /// `cache` counts on the one in use; 0 without the item.
    pub fn held(self, pack: &dyn Inventory, cache: &CacheValues) -> i64 {
        let items = pack.count(self.item());
        if items <= 0 {
            return 0;
        }
        let used = cache.int_value(self.uses_key(), 0).clamp(0, self.per_item());
        i64::from(self.per_item()) * items - i64::from(used)
    }

    /// The charge `id` names, or none for an item id.
    pub fn of(id: i32) -> Option<Charge> {
        let ordinal = (-1i32).wrapping_sub(id);
        if id < 0 && (ordinal as usize) < Charge::VALUES.len() { Some(Charge::VALUES[ordinal as usize]) } else { None }
    }

    /// What a pack can spend of `id`: an item's count in `pack`, or the charges its items hold. A banked item's
    /// charges count only once a stop has drawn it into the pack.
    pub fn held_of(id: i32, pack: &dyn Inventory, cache: &CacheValues) -> i64 {
        if id >= 0 {
            return pack.count(id);
        }
        match Charge::of(id) {
            Some(c) => c.held(pack, cache),
            None => panic!("no charge has id {id}"),
        }
    }

    /// A name for what `id` names, an item or a charge, for messages.
    pub fn name_of(id: i32) -> String {
        match Charge::of(id) {
            Some(c) => format!("{} charge", item_id::display_name(item_id::name_by_id(c.item()).expect("an item"))),
            None => item_id::name_of(id),
        }
    }
}
