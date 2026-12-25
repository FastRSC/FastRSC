//! `openrsc.nav.transports.ItemUses`.

use fastrsc_account_data::quest::QuestId;
use fastrsc_game_data::data::item_id;
use fastrsc_game_data::geometry::{Point, Rect};
use fastrsc_game_data::server_data::ServerData;

use crate::eligibility::eligibility_inputs::Fact;
use crate::eligibility::prereq::Prereq;
use crate::registry_enum;
use crate::transport::Transport;
use crate::transports::spec::item_use::{consume_from_landings, use_};
use crate::transports::spec::transport_def::{Registry, TransportDef};

registry_enum! {
    /// Items whose inventory command moves the player when used in the right place, one constant per landing.
    pub enum ItemUses: Registry::ItemUses {
        /// Works anywhere on the black hole, and spends the disk.
        ///
        /// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/misc/DiskOfReturning.java#L17>.
        DISK_OF_RETURNING => consume_from_landings(
            item_id::DISK_OF_RETURNING,
            vec![Rect::of(303, 3298, 307, 3302)],
            Point::of(311, 3348),
            Prereq::always(),
        ),

        /// The whistle on the square plot sends a player below stage 5 to the grey realm, and one at stage 5 or done
        /// to the restored realm.
        ///
        /// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/quests/members/TheHolyGrail.java#L308>.
        HOLY_GRAIL_WHISTLE_TO_REALM => use_(
            item_id::MAGIC_WHISTLE,
            vec![Rect::of(490, 652, 491, 653)],
            Point::of(396, 18),
            Prereq::not_fact(Fact::quest_at_least(QuestId::THE_HOLY_GRAIL.id(), 5)),
        ),
        HOLY_GRAIL_WHISTLE_TO_RESTORED_REALM => use_(
            item_id::MAGIC_WHISTLE,
            vec![Rect::of(490, 652, 491, 653)],
            Point::of(492, 18),
            Prereq::fact(Fact::quest_at_least(QuestId::THE_HOLY_GRAIL.id(), 5)),
        ),
        /// The server takes the whistle anywhere in either realm and the restored castle's upper rooms; the entries
        /// are one tile at each place a player stands there, not the whole area.
        ///
        /// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/quests/members/TheHolyGrail.java#L314>.
        HOLY_GRAIL_WHISTLE_HOME => use_(
            item_id::MAGIC_WHISTLE,
            vec![
                Rect::of(396, 18, 396, 18),
                Rect::of(410, 11, 410, 11),
                Rect::of(408, 11, 408, 11),
                Rect::of(414, 11, 414, 11),
                Rect::of(392, 29, 392, 29),
                Rect::of(421, 29, 421, 29),
                Rect::of(420, 35, 420, 35),
                Rect::of(492, 18, 492, 18),
                Rect::of(514, 977, 514, 977),
                Rect::of(514, 1923, 514, 1923),
            ],
            Point::of(490, 651),
            Prereq::always(),
        ),
        /// The server takes the bell anywhere in the yard and hall; the entry is the yard tile beside where the
        /// fisherman drops the bell.
        ///
        /// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/quests/members/TheHolyGrail.java#L338>.
        /// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/quests/members/TheHolyGrail.java#L149>.
        HOLY_GRAIL_BELL_INTO_CASTLE => use_(
            item_id::BELL,
            vec![Rect::of(421, 29, 421, 29)],
            Point::of(420, 35),
            Prereq::always(),
        ),
    }
}

pub fn all(env: &ServerData) -> Vec<Box<dyn Transport>> {
    let mut out = Vec::new();
    for t in ItemUses::VALUES {
        out.extend(t.expand(env));
    }
    out
}
