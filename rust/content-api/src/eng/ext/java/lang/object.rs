//! `java.lang.Object`'s `equals` and `toString` of one of the facade's objects: the class's own override where it has
//! one, identity and no string otherwise.

use crate::api::model::container::item::Item;
use crate::api::model::entity::game_object::GameObject;
use crate::api::model::entity::ground_item::GroundItem;
use crate::api::model::entity::npc::npc::Npc;
use crate::api::model::entity::player::player::Player;
use crate::api::model::point::Point;
use crate::api::model::world::region::region::Region;
use crate::cx::Cx;
use crate::eng::api::model::entity::game_object::MadeObject;
use crate::eng::handles::{self, Tag};
use crate::eng::objects::ItemObj;
use crate::ext::java::lang::object::Object;
use crate::fault::{Fault, Result};
use crate::handle::{Handle, HandleType, Obj};

/// `this.equals(o)` of an object of the facade's, by its class's `equals`: `Player`'s by username (Player.java:
/// 338-340), `Point`'s by value (Point.java:114), `GameObject`'s by location, id, direction and type
/// (GameObject.java:225-231), `Item`'s by catalog id and notedness (Item.java:206-211), identity for every other
/// class, `Npc`'s included (Npc.java:73-75).
pub(crate) fn equals(cx: &Cx, this: Handle, o: Obj) -> Result<bool> {
    if handles::is(this, Tag::Player) {
        return Player::of(this).equals(cx, o);
    }
    if handles::is(this, Tag::Point) {
        return Point::of(this).equals(cx, o);
    }
    if handles::is(this, Tag::Object) || cx.content().heap.try_get::<MadeObject>(this).is_some() {
        return game_object_equals(cx, GameObject::of(this), o);
    }
    if cx.content().heap.try_get::<ItemObj>(this).is_some() {
        return Item::of(this).equals(cx, o);
    }
    Ok(matches!(o, Obj::Handle(h) if h == this))
}

/// `GameObject.equals` (GameObject.java:225-231): the other's location first, which throws for one not yet in the
/// world.
fn game_object_equals(cx: &Cx, this: GameObject, o: Obj) -> Result<bool> {
    let Obj::Handle(other) = o else { return Ok(false) };
    if !(handles::is(other, Tag::Object) || cx.content().heap.try_get::<MadeObject>(other).is_some()) {
        return Ok(false);
    }
    let go = GameObject::of(other);
    let theirs = go.get_location(cx)?.ok_or_else(Fault::null)?;
    let mine = this.get_location(cx)?;
    Ok(theirs.equals(cx, Obj::from(mine))?
        && go.get_id(cx)? == this.get_id(cx)?
        && go.get_direction(cx)? == this.get_direction(cx)?
        && go.get_type(cx)? == this.get_type(cx)?)
}

/// `String.valueOf(this)` of an object of the facade's, by its class's `toString`; one with none (`Object`'s,
/// a class name and an identity hash) has no string here.
pub(crate) fn to_string(cx: &Cx, this: Handle) -> Result<String> {
    if handles::is(this, Tag::Player) {
        return player_to_string(cx, Player::of(this));
    }
    if handles::is(this, Tag::Npc) {
        return npc_to_string(cx, Npc::of(this));
    }
    if handles::is(this, Tag::GroundItem) {
        return ground_item_to_string(cx, GroundItem::of(this));
    }
    if handles::is(this, Tag::Point) {
        return Point::of(this).to_string(cx);
    }
    if handles::is(this, Tag::Object) || cx.content().heap.try_get::<MadeObject>(this).is_some() {
        return game_object_to_string(cx, GameObject::of(this));
    }
    if crate::eng::api::model::world::region::region::is(cx, this) {
        return Region::of(this).to_string(cx, true, true, true, true);
    }
    if let Some(millis) = crate::eng::ext::java::util::date::instant(cx, this) {
        return Ok(crate::eng::ext::java::util::date::text(cx, millis));
    }
    Err(Fault::not_built("Object.toString of an object whose class has no toString of its own"))
}

/// `Player.toString` (Player.java:88-90).
pub(crate) fn player_to_string(cx: &Cx, this: Player) -> Result<String> {
    Ok(format!(
        "[Player:{}:{} @ ({}, {})]",
        this.get_index(cx)?,
        this.get_username(cx)?,
        this.get_x(cx)?,
        this.get_y(cx)?
    ))
}

/// `Npc.toString` (Npc.java:105-107): its definition's name, which throws for an id the world does not define.
pub(crate) fn npc_to_string(cx: &Cx, this: Npc) -> Result<String> {
    let index = this.get_index(cx)?;
    let name = this.get_def(cx)?.ok_or_else(Fault::null)?.get_name(cx)?;
    Ok(format!("[NPC:{index}:{} @ ({}, {})]", name.as_deref().unwrap_or("null"), this.get_x(cx)?, this.get_y(cx)?))
}

/// `GroundItem.toString` (GroundItem.java:118-121).
pub(crate) fn ground_item_to_string(cx: &Cx, this: GroundItem) -> Result<String> {
    let at = this.get_location(cx)?.ok_or_else(Fault::null)?;
    Ok(format!("Item({}, {}) location = {}", this.get_id(cx)?, this.get_amount(cx)?, at.to_string(cx)?))
}

/// `GameObject.toString` (GameObject.java:101-104): its location, which throws for one not yet in the world.
pub(crate) fn game_object_to_string(cx: &Cx, this: GameObject) -> Result<String> {
    let kind = this.get_type(cx)?;
    let id = this.get_id(cx)?;
    let direction = this.get_direction(cx)?;
    let at = this.get_location(cx)?.ok_or_else(Fault::null)?;
    Ok(format!("{kind}:id = {id}; dir = {direction}; location = {};", at.to_string(cx)?))
}

/// `Object.equals` of an object content holds as an `Object`.
pub fn object_equals(cx: &Cx, this: Object, o: Obj) -> Result<bool> {
    equals(cx, this.0, o)
}

/// `Object.toString` of an object content holds as an `Object`.
pub fn object_to_string(cx: &Cx, this: Object) -> Result<String> {
    to_string(cx, this.0)
}
