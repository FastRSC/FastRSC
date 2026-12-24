use super::SceneryIds;
use crate::shape::record;

record! {
    /// A ground item spawn, `external/ItemLoc.java`.
    #[derive(Copy, Eq)]
    pub struct ItemLoc {
        pub id: i32,
        pub x: i32,
        pub y: i32,
        pub amount: i32,
        pub respawn_time: i32,
    }
}

record! {
    /// An NPC spawn and the box it roams, `external/NPCLoc.java`.
    #[derive(Copy, Eq)]
    pub struct NpcLoc {
        pub id: i32,
        pub start_x: i32,
        pub start_y: i32,
        pub min_x: i32,
        pub max_x: i32,
        pub min_y: i32,
        pub max_y: i32,
    }
}

record! {
    /// A scenery or boundary location, `external/GameObjectLoc.java` as the loc files give it.
    ///
    /// `type`: 0 for scenery, 1 for a boundary
    #[derive(Copy, Eq)]
    pub struct SceneryLoc {
        pub id: i32,
        pub x: i32,
        pub y: i32,
        pub direction: i32,
        pub r#type: i32,
    }
}

record! {
    /// What `WorldPopulator.populateWorld` puts in a world (`database/WorldPopulator.java:45-186`), in upstream's
    /// order, which players see: NPC indexes follow it, and so does the order of entities in each region, which
    /// decides what a view shows first.
    ///
    /// `scenery_locs`: every scenery and boundary location read, in load order: boundaries, then scenery, then the
    /// custom files (`WorldPopulator.java:69-72`)
    ///
    /// `scenery`: the objects standing once all are registered, in registration order. A location registered where
    /// scenery already stands, or a boundary already stands facing the same way, replaces it (`World.java:489-498`);
    /// the replaced one is gone, its collision cleared.
    ///
    /// `scenery_ids`: `World.sceneryLocs`: the id of the last scenery registered on each tile, replaced ones included
    /// (`WorldPopulator.java:88-90`)
    ///
    /// `npc_locs`: every NPC location read, after the custom files' edits (`WorldPopulator.java:269-303`)
    ///
    /// `npcs`: the NPCs registered, by index
    ///
    /// `item_locs`: every ground item location read; a later one on a tile replaces every earlier one there and goes
    /// to the end (`WorldPopulator.java:379-384`)
    ///
    /// `ground_items`: the ground items placed in the world. An item over `restrict_item_id` is made but never placed
    /// (`GroundItem.java:96-101`), so it is not here.
    pub struct Spawns {
        pub scenery_locs: Vec<SceneryLoc>,
        pub scenery: Vec<SceneryLoc>,
        pub scenery_ids: SceneryIds,
        pub npc_locs: Vec<NpcLoc>,
        pub npcs: Vec<NpcLoc>,
        pub item_locs: Vec<ItemLoc>,
        pub ground_items: Vec<ItemLoc>,
    }
}
