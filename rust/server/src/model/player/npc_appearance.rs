//! An NPC's colours on a player impersonating it.

/// PlayerAppearance.java:69: the hair colours a player can have, by index.
const HAIR: [i32; 10] =
    [0xffc030, 0xffa040, 0x805030, 0x604020, 0x303030, 0xff6020, 0xff4000, 0xffffff, 0x00ff00, 0x00ffff];
/// PlayerAppearance.java:137: the top and trouser colours, by index.
const CLOTHING: [i32; 15] = [
    0xff0000, 0xff8000, 0xffe000, 0xa0e000, 0x00e000, 0x008000, 0x00a080, 0x00b0ff, 0x0080ff, 0x0030f0, 0xe000e0,
    0x303030, 0x604000, 0x805000, 0xffffff,
];
/// `playerSkinColors` (PlayerAppearance.java:25-46): the players' own five, then the unlockable ones.
const SKIN: [i32; 43] = [
    0xECDED0, 0xCCB366, 0xB38C40, 0x997326, 0x906020, 0x000000, 0x000004, 0x0066FF, 0x009000, 0x3CB371, 0x55BFEE,
    0x55CFFF, 0x604020, 0x663300, 0x6F5737, 0x705010, 0x804000, 0x996633, 0x999999, 0xAC9E90, 0xDCC399, 0xDCCEA0,
    0xDCFFD0, 0xDD3040, 0xEADED2, 0xECEED0, 0xECFED0, 0xECFFD0, 0xFCEEE0, 0xFF3333, 0xFF9F55, 0xFFDED2, 0xFFFEF0,
    0xFFFFFF, 0x00A0A0, 0xFFFF00, 0xFF69B4, 0x0180A2, 0x86668e, 0x663399, 0xB5FF1D, 0xA0C0C0, 0x608080,
];

/// An NPC's colours as a player impersonating it is shown in them (`PlayerAppearance.npcAppearance`,
/// PlayerAppearance.java:19-20, :184-187): each mapped to the nearest colour a player can wear when an appearance
/// block is written (:58-61, :77-80, :116-129). The definition's colours are read as loaded; nothing writes them
/// later.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NpcAppearance {
    pub hair_colour: i32,
    pub top_colour: i32,
    pub bottom_colour: i32,
    pub skin_colour: i32,
}

impl NpcAppearance {
    /// `getHairColour` while impersonating (PlayerAppearance.java:58-61, :68-71).
    pub fn shown_hair(&self) -> i32 {
        nearest(self.hair_colour, &HAIR, i32::MAX)
    }

    /// `getTopColour` while impersonating (PlayerAppearance.java:116-119, :136-139).
    pub fn shown_top(&self) -> i32 {
        nearest(self.top_colour, &CLOTHING, i32::MAX)
    }

    /// `getTrouserColour` while impersonating (PlayerAppearance.java:126-129).
    pub fn shown_trousers(&self) -> i32 {
        nearest(self.bottom_colour, &CLOTHING, i32::MAX)
    }

    /// `getSkinColour(limit)` while impersonating: the nearest of the first `limit` + 1 (PlayerAppearance.java:77-80,
    /// :87-89).
    pub fn shown_skin(&self, limit: i32) -> i32 {
        nearest(self.skin_colour, &SKIN, limit)
    }
}

/// Skin colour `index` of a player's own, past a viewer's `limit`, as the nearest within it, an NPC's way; the first
/// for an index past the table (design §2, U260).
pub fn nearest_skin(index: i32, limit: i32) -> i32 {
    match usize::try_from(index).ok().and_then(|i| SKIN.get(i)) {
        Some(&c) => nearest(c, &SKIN, limit),
        None => 0,
    }
}

/// `distanceBetweenColours` (PlayerAppearance.java:194-207): the channels' differences summed.
fn distance(a: i32, b: i32) -> i32 {
    (((a & 0xFF0000) >> 16) - ((b & 0xFF0000) >> 16)).abs()
        + (((a & 0xFF00) >> 8) - ((b & 0xFF00) >> 8)).abs()
        + ((a & 0xFF) - (b & 0xFF)).abs()
}

/// `getNearestColour(colour, available, limit)` (PlayerAppearance.java:213-238): a colour of 5 or under is the
/// table's 0x303030 when it has one within the limit; otherwise the first of the least distance among the first
/// `limit` + 1, as a byte.
fn nearest(colour: i32, available: &[i32], limit: i32) -> i32 {
    let within = |i: usize| i < available.len() && i as i64 <= i64::from(limit);
    if colour <= 5 {
        let mut i = 0;
        while within(i) {
            if available[i] == 0x303030 {
                return i32::from((i & 0xFF) as u8 as i8);
            }
            i += 1;
        }
    }
    let mut smallest = 0usize;
    let mut smallest_distance = distance(colour, available[0]);
    let mut i = 1;
    while within(i) {
        let d = distance(colour, available[i]);
        if d < smallest_distance {
            smallest = i;
            smallest_distance = d;
        }
        i += 1;
    }
    i32::from((smallest & 0xFF) as u8 as i8)
}
