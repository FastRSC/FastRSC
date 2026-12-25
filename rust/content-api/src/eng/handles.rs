//! What a handle names. An object of the engine's is named by its own key under a tag for its class, so two handles
//! are equal exactly when Java's two references are the same object; what a player has one of (its inventory, its
//! cache) is named by the player's key under the part's tag; an object content made is named by its place in the
//! world's heap ([`Heap`]).

// What the facade's bodies not yet written name is kept with what those written do.
#![allow(dead_code)]

use crate::api::model::entity::entity::Entity;
use crate::api::model::entity::game_object::GameObject;
use crate::api::model::entity::ground_item::GroundItem;
use crate::api::model::entity::mob::Mob;
use crate::api::model::entity::npc::npc::Npc;
use crate::api::model::entity::player::player::Player;
use crate::fault::{Fault, Result, Throwable};
use crate::handle::{Handle, HandleType, Obj};
use fastrsc_server::model::{ItemId, MobRef, NpcId, ObjectId, PlayerId};
use std::any::{Any, TypeId};
use std::cell::RefCell;
use std::rc::Rc;

const TAG_SHIFT: u32 = 56;
const PAYLOAD: u64 = (1 << TAG_SHIFT) - 1;

/// A handle's class, in its top byte.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u8)]
pub(crate) enum Tag {
    Player = 1,
    Npc = 2,
    /// A registered scenery or boundary.
    Object = 3,
    GroundItem = 4,
    /// The world, the server and its parts: one of each, the payload 0.
    World = 5,
    Server = 6,
    Config = 7,
    /// An object content made: its place in the heap.
    Heap = 8,
    /// A spell's definition, the payload its place in the image's spells.
    SpellDef = 9,
    /// An item's definition, the payload its id; an NPC's and an object's likewise.
    ItemDef = 10,
    NpcDef = 11,
    /// A point: x in the high half of the payload's low 32 bits, y in the low.
    Point = 12,
    /// A player's parts, the payload the player's.
    CarriedItems = 16,
    Inventory = 17,
    Equipment = 18,
    Bank = 19,
    Cache = 20,
    Skills = 21,
    UpdateFlags = 22,
    ClientLimitations = 23,
    ViewArea = 24,
    PlayerSettings = 25,
    Social = 26,
    WalkingQueue = 27,
    /// An NPC's parts, the payload the NPC's.
    NpcSkills = 32,
    NpcUpdateFlags = 33,
    NpcViewArea = 34,
    /// An NPC's spawn, the payload the NPC's.
    NpcLoc = 35,
    NpcWalkingQueue = 36,
    /// An NPC's behaviour (`Npc.getBehavior`), one per NPC.
    NpcBehavior = 37,
    /// A skill constant, the payload its place among `Skill`'s names.
    Skill = 64,
    /// A scenery's definition and a boundary's, the payload its id.
    SceneryDef = 65,
    BoundaryDef = 66,
    /// The server's parts: one of each, the payload 0.
    EntityHandler = 67,
    Constants = 68,
    GameEventHandler = 69,
    /// A `java.util.Random` over a stream, the payload the stream's key.
    Random = 70,
    /// A skilling definition, the payload its key in the image's table of its kind.
    FishingDef = 71,
    WoodcuttingDef = 72,
    MiningDef = 73,
    RunecraftDef = 74,
    HarvestingDef = 75,
    CerterDef = 76,
    CraftingDef = 77,
    FiremakingDef = 78,
    ArrowHeadDef = 79,
    BowStringDef = 80,
    DartTipDef = 81,
    GemDef = 82,
    HerbDef = 83,
    HerbSecondDef = 84,
    LogCutDef = 85,
    SmithingDef = 86,
    /// A stream's purpose, the payload its place among `Streams`' constants.
    Purpose = 87,
    /// An open `Rng.scope`, the payload the stream open before it.
    Scope = 88,
    /// A fish of a fishing spot's way, the payload the spot's key and the fish's place.
    FishDef = 89,
    UnIdentHerbDef = 90,
    CookingDef = 91,
    /// The world's skill table and its PID order: one of each, the payload 0.
    SkillTable = 92,
    PidShuffler = 93,
    /// The world's and the server's parts content reaches by a getter: one of each, the payload 0.
    RegionManager = 95,
    ClanManager = 96,
    Market = 97,
    GameLogger = 98,
    Database = 99,
    GameUpdater = 100,
    PacketFilter = 101,
    PlayerService = 102,
    AchievementSystem = 103,
    /// A log4j logger, the payload 0: what it is given goes to no player and to no log of the world's.
    Logger = 104,
    /// The world's combat odyssey tiers: one, the payload 0.
    CombatOdyssey = 105,
    /// The engine's world (`World.engine`): one, the payload 0.
    GameWorld = 106,
    /// `System.out` (payload 1) and `System.err` (payload 2).
    PrintStream = 107,
    /// The server's Discord service, where the conf wants one: one, the payload 0.
    DiscordService = 108,
}

pub(crate) fn make(tag: Tag, payload: u64) -> Handle {
    assert!(payload <= PAYLOAD, "a handle's payload fits 56 bits");
    Handle(((tag as u64) << TAG_SHIFT) | payload)
}

pub(crate) fn tag(h: Handle) -> u8 {
    (h.0 >> TAG_SHIFT) as u8
}

pub(crate) fn payload(h: Handle) -> u64 {
    h.0 & PAYLOAD
}

pub(crate) fn is(h: Handle, t: Tag) -> bool {
    h != Handle::UNSET && tag(h) == t as u8
}

/// A slot's index and generation in 56 bits: the index in the low 24.
fn pack(bits: u64) -> u64 {
    let (index, generation) = (bits & 0xffff_ffff, bits >> 32);
    assert!(index < (1 << 24), "an arena slot's index fits 24 bits");
    (generation << 24) | index
}

fn unpack(payload: u64) -> u64 {
    ((payload >> 24) << 32) | (payload & 0xff_ffff)
}

pub fn player(p: PlayerId) -> Player {
    Player(make(Tag::Player, pack(p.bits())))
}

pub fn npc(n: NpcId) -> Npc {
    Npc(make(Tag::Npc, u64::from(n.0)))
}

pub fn object(o: ObjectId) -> GameObject {
    GameObject(make(Tag::Object, u64::from(o.0)))
}

pub fn ground_item(g: ItemId) -> GroundItem {
    GroundItem(make(Tag::GroundItem, pack(g.bits())))
}

pub(crate) fn mob(m: MobRef) -> Mob {
    match m {
        MobRef::Player(p) => Mob(player(p).0),
        MobRef::Npc(n) => Mob(npc(n).0),
    }
}

/// The handles of the engine's own entities and of the world, for a host or a test that holds their keys.
pub mod of {
    use super::*;

    pub fn world() -> crate::api::model::world::world::World {
        crate::eng::api::model::world::world::handle()
    }

    pub fn player(p: PlayerId) -> Player {
        super::player(p)
    }

    pub fn npc(n: NpcId) -> Npc {
        super::npc(n)
    }

    pub fn object(o: ObjectId) -> GameObject {
        super::object(o)
    }
}

/// A stream's key in a payload, over a flag bit: the key's generation in 23 bits.
pub(crate) fn stream(tag: Tag, s: fastrsc_server::rng::StreamId) -> Handle {
    let bits = s.bits();
    assert!(bits >> 55 == 0, "a stream key's generation fits 23 bits");
    make(tag, (1 << 55) | bits)
}

/// The stream a handle of [`stream`] names; none for a payload of 0.
pub(crate) fn stream_of(h: Handle) -> Option<fastrsc_server::rng::StreamId> {
    let bits = payload(h);
    (bits != 0).then(|| fastrsc_server::rng::StreamId::from_bits(bits & !(1 << 55)))
}

/// A part of a player's, by its tag.
pub(crate) fn part<T: HandleType>(of: Player, t: Tag) -> T {
    T::of(make(t, payload(of.0)))
}

/// The player a part's handle names.
pub(crate) fn part_owner(h: Handle) -> PlayerId {
    PlayerId::from_bits(unpack(payload(h)))
}

fn wrong(h: Handle, wanted: &str) -> Fault {
    if h == Handle::UNSET {
        return Fault::null();
    }
    Fault::with(Throwable::ClassCastException, format!("a handle of class {} is no {wanted}", tag(h)))
}

pub(crate) fn player_id(h: impl Into<Handle>) -> Result<PlayerId> {
    let h = h.into();
    if is(h, Tag::Player) { Ok(PlayerId::from_bits(unpack(payload(h)))) } else { Err(wrong(h, "player")) }
}

pub(crate) fn npc_id(h: impl Into<Handle>) -> Result<NpcId> {
    let h = h.into();
    if is(h, Tag::Npc) { Ok(NpcId(payload(h) as u32)) } else { Err(wrong(h, "NPC")) }
}

/// A registered object's key; none for an object content made and has not registered.
pub(crate) fn object_id(h: impl Into<Handle>) -> Option<ObjectId> {
    let h = h.into();
    is(h, Tag::Object).then(|| ObjectId(payload(h) as u32))
}

pub(crate) fn ground_item_id(h: impl Into<Handle>) -> Option<ItemId> {
    let h = h.into();
    is(h, Tag::GroundItem).then(|| ItemId::from_bits(unpack(payload(h))))
}

pub(crate) fn mob_ref(h: impl Into<Handle>) -> Result<MobRef> {
    let h = h.into();
    if is(h, Tag::Player) {
        Ok(MobRef::Player(player_id(h)?))
    } else if is(h, Tag::Npc) {
        Ok(MobRef::Npc(npc_id(h)?))
    } else {
        Err(wrong(h, "mob"))
    }
}

/// The objects content made, each with the facade class it was made as, in slots a handle names by place and
/// generation. An object goes with the region it was made in ([`crate::regions`]), and its slot then names the next
/// object made under a generation of its own: a handle of the one gone never names it.
#[derive(Default)]
pub struct Heap(Rc<Slots>);

#[derive(Default)]
pub(crate) struct Slots {
    slots: RefCell<Vec<Slot>>,
    free: RefCell<Vec<u32>>,
}

struct Slot {
    generation: u32,
    object: Option<(TypeId, Rc<dyn Any>)>,
}

/// A slot's generations: one that has had them all is never used again.
const GENERATIONS: u32 = 1 << 24;

impl Slots {
    /// The regions' objects at `places` gone, their slots free for objects to come.
    pub(crate) fn free(&self, places: &[u32]) {
        let mut gone = Vec::with_capacity(places.len());
        {
            let mut slots = self.slots.borrow_mut();
            let mut free = self.free.borrow_mut();
            for &i in places {
                let slot = &mut slots[i as usize];
                gone.push(slot.object.take());
                slot.generation += 1;
                if slot.generation < GENERATIONS {
                    free.push(i);
                }
            }
        }
        // The objects' own drops may reach the heap.
        drop(gone);
    }
}

impl Heap {
    /// A new object of the facade class `F`, which goes with the innermost region.
    pub(crate) fn alloc<F: HandleType + 'static, V: Any>(&self, value: V) -> F {
        self.place(value, true)
    }

    /// A new object of the facade class `F` that the facade keeps for the world's life.
    pub(crate) fn alloc_kept<F: HandleType + 'static, V: Any>(&self, value: V) -> F {
        self.place(value, false)
    }

    fn place<F: HandleType + 'static, V: Any>(&self, value: V, in_region: bool) -> F {
        let object = Some((TypeId::of::<F>(), Rc::new(value) as Rc<dyn Any>));
        let free = self.0.free.borrow_mut().pop();
        let (index, generation) = {
            let mut slots = self.0.slots.borrow_mut();
            match free {
                Some(i) => {
                    let slot = &mut slots[i as usize];
                    slot.object = object;
                    (i, slot.generation)
                }
                None => {
                    let i = u32::try_from(slots.len()).expect("a heap's slots fit 32 bits");
                    slots.push(Slot { generation: 0, object });
                    (i, 0)
                }
            }
        };
        if let Some(region) = crate::regions::for_object().filter(|_| in_region) {
            region.made(&self.0, index);
        }
        F::of(make(Tag::Heap, (u64::from(generation) << 32) | u64::from(index)))
    }

    /// The object in `h`'s slot, the one `h` was made for. A slot whose object has gone, or holds a later one, is
    /// a use of an object after its region ended, which nothing reaches: a bug of the engine's.
    fn object(&self, h: Handle) -> Option<(TypeId, Rc<dyn Any>)> {
        let (index, generation) = ((payload(h) & 0xffff_ffff) as usize, (payload(h) >> 32) as u32);
        let slots = self.0.slots.borrow();
        let slot = slots.get(index)?;
        match &slot.object {
            Some((class, o)) if slot.generation == generation => Some((*class, o.clone())),
            _ => panic!("a handle of an object content made is used after its region ended: {h:?}"),
        }
    }

    /// The object a handle names, a `V` content made; a `ClassCastException` for any other handle.
    pub(crate) fn get<V: Any>(&self, h: Handle) -> Result<Rc<V>> {
        if !is(h, Tag::Heap) {
            return Err(wrong(h, std::any::type_name::<V>()));
        }
        let found = self.object(h).map(|(_, o)| o);
        found.and_then(|o| o.downcast::<V>().ok()).ok_or_else(|| wrong(h, std::any::type_name::<V>()))
    }

    /// The object a handle names when content made it as a `V`.
    pub(crate) fn try_get<V: Any>(&self, h: Handle) -> Option<Rc<V>> {
        if !is(h, Tag::Heap) {
            return None;
        }
        self.object(h).and_then(|(_, o)| o.downcast::<V>().ok())
    }

    fn class(&self, h: Handle) -> Option<TypeId> {
        self.object(h).map(|(c, _)| c)
    }

    /// The objects the heap holds now.
    pub fn len(&self) -> usize {
        self.0.slots.borrow().iter().filter(|s| s.object.is_some()).count()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

/// Whether a handle's object is a `T`, by the engine's class for it. An object content made is of the class it
/// was made as alone, which answers for no superclass.
fn handle_is<T: HandleType + 'static>(h: Handle, heap: Option<&Heap>) -> bool {
    let t = TypeId::of::<T>();
    if is(h, Tag::Player) {
        return t == TypeId::of::<Player>() || t == TypeId::of::<Mob>() || t == TypeId::of::<Entity>();
    }
    if is(h, Tag::Npc) {
        return t == TypeId::of::<Npc>() || t == TypeId::of::<Mob>() || t == TypeId::of::<Entity>();
    }
    if is(h, Tag::Object) {
        return t == TypeId::of::<GameObject>() || t == TypeId::of::<Entity>();
    }
    if is(h, Tag::GroundItem) {
        return t == TypeId::of::<GroundItem>() || t == TypeId::of::<Entity>();
    }
    if is(h, Tag::Heap) {
        return heap.and_then(|heap| heap.class(h)) == Some(t);
    }
    false
}

/// `x instanceof T`.
pub(crate) fn instance_of<T: HandleType + 'static>(heap: &Heap, x: Obj) -> bool {
    match x {
        Obj::Handle(h) => handle_is::<T>(h, Some(heap)),
        _ => false,
    }
}

/// `(T) x`: a `ClassCastException` when the object is no `T`; null casts to null, which no handle type holds, so
/// its use is the `NullPointerException`.
pub(crate) fn cast<T: HandleType + 'static>(heap: &Heap, x: Obj) -> Result<T> {
    match x {
        Obj::Null => Err(Fault::null()),
        Obj::Handle(h) if handle_is::<T>(h, Some(heap)) => Ok(T::of(h)),
        _ => Err(Fault::new(Throwable::ClassCastException)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_engine_object_is_named_by_its_own_key() {
        let p = PlayerId::from_bits((7 << 32) | 12);
        assert_eq!(player_id(player(p)), Ok(p));
        assert_eq!(npc_id(npc(NpcId(40))), Ok(NpcId(40)));
        assert_eq!(object_id(object(ObjectId(3))), Some(ObjectId(3)));
        assert_eq!(mob_ref(mob(MobRef::Npc(NpcId(2)))), Ok(MobRef::Npc(NpcId(2))));
        assert!(npc_id(player(p)).unwrap_err().is(Throwable::ClassCastException));
        assert!(player_id(Handle::UNSET).unwrap_err().is(Throwable::NullPointerException));
    }

    #[test]
    fn a_part_is_named_by_its_owner() {
        let p = PlayerId::from_bits((1 << 32) | 5);
        let cache: crate::api::model::cache::Cache = part(player(p), Tag::Cache);
        assert_eq!(part_owner(cache.0), p);
        assert_ne!(cache.0, player(p).0);
    }

    #[test]
    fn a_made_object_is_of_the_class_it_was_made_as() {
        let heap = Heap::default();
        let a: GroundItem = heap.alloc(5i32);
        assert_eq!(heap.get::<i32>(a.0).map(|v| *v), Ok(5));
        assert!(heap.get::<String>(a.0).is_err());
        assert!(handle_is::<GroundItem>(a.0, Some(&heap)));
        assert!(!handle_is::<Npc>(a.0, Some(&heap)));
        assert!(handle_is::<Mob>(npc(NpcId(1)).0, None));
    }
}
