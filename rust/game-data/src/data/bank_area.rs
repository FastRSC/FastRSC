//! `BankArea`: the rectangles the server counts as inside a bank, copied from `Point.isInBank`, with the lowest
//! `based_map_data` each bank exists at (Point.java:498 at df86308af). The server asks it of a banker's tile before the
//! banker opens the bank, of the player's tile for the `::b` command, and of the victim's tile before a PK-mode attack
//! (Bankers.java:74, RegularPlayer.java:108 and AttackPlayer.java:14 at df86308af).

use std::fmt;

use crate::geometry::{Area, Dest, Rect};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum BankArea {
    AlKharid,
    Catherby,
    Draynor,
    EastArdougneNorth,
    EastArdougneSouth,
    Edgeville,
    FaladorEast,
    FaladorWest,
    GrandTreeSecondFloor,
    LegendsGuild,
    MageArena,
    SeersVillage,
    ShantayPass,
    ShiloVillage,
    TutorialIsland,
    TreeGnomeStronghold,
    VarrockEast,
    VarrockWest,
    Yanille,
    Zanaris,
}

const fn rect(min_x: i32, min_y: i32, max_x: i32, max_y: i32) -> Rect {
    Rect { min_x, min_y, max_x, max_y }
}

struct Spec {
    name: &'static str,
    min_map_data: i32,
    boxes: &'static [Rect],
}

const SPECS: [Spec; 20] = [
    Spec { name: "AL_KHARID", min_map_data: 29, boxes: &[rect(87, 689, 93, 700)] },
    Spec { name: "CATHERBY", min_map_data: 0, boxes: &[rect(437, 491, 443, 496)] },
    Spec { name: "DRAYNOR", min_map_data: 24, boxes: &[rect(216, 634, 223, 638)] },
    Spec { name: "EAST_ARDOUGNE_NORTH", min_map_data: 0, boxes: &[rect(577, 572, 585, 576)] },
    Spec { name: "EAST_ARDOUGNE_SOUTH", min_map_data: 0, boxes: &[rect(551, 609, 554, 616)] },
    Spec { name: "EDGEVILLE", min_map_data: 23, boxes: &[rect(212, 448, 220, 453)] },
    Spec { name: "FALADOR_EAST", min_map_data: 27, boxes: &[rect(280, 564, 286, 573)] },
    Spec { name: "FALADOR_WEST", min_map_data: 0, boxes: &[rect(328, 549, 334, 557)] },
    Spec { name: "GRAND_TREE_SECOND_FLOOR", min_map_data: 0, boxes: &[rect(714, 1399, 718, 1403)] },
    Spec { name: "LEGENDS_GUILD", min_map_data: 0, boxes: &[rect(508, 2421, 517, 2423)] },
    Spec { name: "MAGE_ARENA", min_map_data: 0, boxes: &[rect(451, 3376, 457, 3380)] },
    Spec { name: "SEERS_VILLAGE", min_map_data: 0, boxes: &[rect(498, 447, 504, 453)] },
    Spec { name: "SHANTAY_PASS", min_map_data: 0, boxes: &[rect(59, 731, 59, 731)] },
    Spec { name: "SHILO_VILLAGE", min_map_data: 0, boxes: &[rect(399, 848, 404, 854)] },
    Spec { name: "TUTORIAL_ISLAND", min_map_data: 0, boxes: &[rect(196, 746, 203, 754)] },
    Spec { name: "TREE_GNOME_STRONGHOLD", min_map_data: 0, boxes: &[rect(712, 1440, 716, 1464)] },
    Spec { name: "VARROCK_EAST", min_map_data: 24, boxes: &[rect(98, 510, 106, 515)] },
    Spec { name: "VARROCK_WEST", min_map_data: 0, boxes: &[rect(147, 498, 153, 506)] },
    Spec { name: "YANILLE", min_map_data: 0, boxes: &[rect(585, 750, 590, 758)] },
    Spec {
        name: "ZANARIS",
        min_map_data: 0,
        boxes: &[rect(172, 3521, 176, 3528), rect(172, 3529, 174, 3529), rect(170, 3521, 171, 3525)],
    },
];

impl BankArea {
    /// `values()`, in declaration order.
    pub const ALL: [BankArea; 20] = [
        BankArea::AlKharid,
        BankArea::Catherby,
        BankArea::Draynor,
        BankArea::EastArdougneNorth,
        BankArea::EastArdougneSouth,
        BankArea::Edgeville,
        BankArea::FaladorEast,
        BankArea::FaladorWest,
        BankArea::GrandTreeSecondFloor,
        BankArea::LegendsGuild,
        BankArea::MageArena,
        BankArea::SeersVillage,
        BankArea::ShantayPass,
        BankArea::ShiloVillage,
        BankArea::TutorialIsland,
        BankArea::TreeGnomeStronghold,
        BankArea::VarrockEast,
        BankArea::VarrockWest,
        BankArea::Yanille,
        BankArea::Zanaris,
    ];

    fn spec(self) -> &'static Spec {
        &SPECS[self as usize]
    }

    /// The constant's Java name, `name()`.
    pub fn name(self) -> &'static str {
        self.spec().name
    }

    /// The rectangles of this bank, inclusive: one, except for [`Zanaris`](BankArea::Zanaris).
    pub fn boxes(self) -> &'static [Rect] {
        self.spec().boxes
    }

    /// The lowest `based_map_data` this bank exists at; 0 when every world has it.
    pub fn min_map_data(self) -> i32 {
        self.spec().min_map_data
    }

    pub fn exists_at(self, map_data: i32) -> bool {
        map_data >= self.min_map_data()
    }

    /// Whether the tile is inside this bank on a world running `based_map_data = map_data`.
    pub fn contains(self, x: i32, z: i32, map_data: i32) -> bool {
        if !self.exists_at(map_data) {
            return false;
        }
        self.boxes().iter().any(|r| r.contains(x, z))
    }

    /// Any tile inside this bank.
    pub fn dest(self) -> Dest {
        let boxes = self.boxes();
        if boxes.len() == 1 {
            Dest::from(boxes[0])
        } else {
            Dest::any_of(&boxes.iter().map(|&r| Area::Rect(r)).collect::<Vec<_>>())
        }
    }

    /// The bank the tile is inside on a world running `based_map_data = map_data`, or none.
    pub fn at(x: i32, z: i32, map_data: i32) -> Option<BankArea> {
        BankArea::ALL.into_iter().find(|b| b.contains(x, z, map_data))
    }

    pub fn is_in_bank(x: i32, z: i32, map_data: i32) -> bool {
        BankArea::at(x, z, map_data).is_some()
    }
}

impl fmt::Display for BankArea {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name())
    }
}

const _: () = {
    let mut i = 0;
    while i < BankArea::ALL.len() {
        assert!(BankArea::ALL[i] as usize == i);
        i += 1;
    }
};
