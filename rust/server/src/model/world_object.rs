//! A registered scenery or boundary.

use fastrsc_world::spawn::SceneryLoc;

/// A registered scenery or boundary, upstream's `GameObject`. Identity matters: a player's view holds the objects it
/// has been sent, and an object registered again at the same place is another one, with another
/// [`super::ObjectId`].
#[derive(Clone, Debug)]
pub struct WorldObject {
    pub loc: SceneryLoc,
    /// Upstream's `GameObjectLoc.perm_id`: the id of the object this one replaced in content's `changeloc`
    /// (Functions.java:591-596), else its own; what a client before 157 is shown of a depleted rock
    /// (GameStateUpdater.java:1110-1122).
    pub perm_id: i32,
    /// Upstream's `GameObjectLoc.owner` (GameObjectLoc.java:14): the name of the player content made it for, none
    /// for any other; content's view of it answers `getOwner` with it (GameObject.java:185-187).
    pub owner: Option<String>,
    /// Whether it has been unregistered ([`super::SceneryChanges::unregister`]): out of its region, gone from the
    /// world. Only [`super::SceneryChanges`] sets it.
    pub(super) removed: bool,
    /// Content's attributes of it (Entity.java:24).
    pub attributes: super::mob::Attributes,
    /// Registered after the world's boot on a tile where it booted no object of its kind (a boundary: and side), as
    /// a fire is: a view past its client's list is shown these last, a deliberate deviation (design §2, U257). Only
    /// [`super::SceneryChanges`] sets it.
    pub(super) temporary: bool,
}

impl WorldObject {
    pub fn new(loc: SceneryLoc) -> WorldObject {
        WorldObject {
            loc,
            perm_id: loc.id,
            owner: None,
            removed: false,
            attributes: Default::default(),
            temporary: false,
        }
    }

    pub fn removed(&self) -> bool {
        self.removed
    }

    pub fn temporary(&self) -> bool {
        self.temporary
    }

    pub fn x(&self) -> i32 {
        self.loc.x
    }

    pub fn y(&self) -> i32 {
        self.loc.y
    }

    pub fn id(&self) -> i32 {
        self.loc.id
    }

    pub fn direction(&self) -> i32 {
        self.loc.direction
    }

    /// 0 scenery, 1 boundary.
    pub fn r#type(&self) -> i32 {
        self.loc.r#type
    }
}
