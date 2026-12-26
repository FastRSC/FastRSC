//! A client is sent no id its family lacks, a deliberate deviation (design §2, U260): of a world's custom content, an
//! NPC, scenery, a boundary, an action bubble's item, a ground item (its owner's too), a worn sprite and a skill past
//! the eighteen, none reaches an authentic client, and every one reaches a custom client whose login's limits hold it,
//! or one that sent none. An authentic client is sent what it would be sent of the world without them, the worn sprite
//! as none and a colour past its palette as one in it.

#![forbid(unsafe_code)]

mod support;

use fastrsc_prelogin::isaac::Isaac;
use fastrsc_server::model::player::npc_appearance::nearest_skin;
use fastrsc_server::model::{GameWorld, Player, PlayerId};
use fastrsc_server::net::engine_frames::Out;
use fastrsc_server::protocol::client_profile::{ClientProfile, Family, LoginLimits};
use fastrsc_server::protocol::codecs::{self, Framing};
use fastrsc_server::protocol::outbound::{Experience, ExperienceChange, Outbound, Stat};
use fastrsc_server::view::ViewUpdater;
use fastrsc_world::spawn::{NpcLoc, SceneryLoc};
use std::rc::Rc;

/// Custom ids: an NPC past 793, a runecraft altar past 1188, an item past 1289, a worn sprite past 228.
const CUSTOM_NPC: i32 = 794;
const ALTAR: i32 = 1190;
const CUSTOM_ITEM: i32 = 1300;
const CUSTOM_SPRITE: i32 = 230;
/// The Scythe's worn sprite, the last the 177 to 235 clients hold.
const SCYTHE: i32 = 229;
/// A boundary past 140's 112 and within 177's 213.
const BOUNDARY: i32 = 150;
/// Skill 18, runecraft on a world of twenty skills.
const RUNECRAFT: i32 = 18;
const X: i32 = 220;
const Y: i32 = 440;
const AUTHENTIC: [i32; 12] = [38, 69, 115, 140, 177, 196, 198, 199, 201, 202, 203, 235];

/// The custom clients: one whose login's limits hold every id, and one that sent none.
fn custom() -> [ClientProfile; 2] {
    let all = LoginLimits {
        max_item_id: 5000,
        max_npc_id: 5000,
        max_scenery_id: 5000,
        max_boundary_id: 5000,
        max_animation_id: 5000,
        max_skin_color: 42,
        android_client: false,
    };
    [
        ClientProfile::of(10010, all, false).expect("custom"),
        ClientProfile::of(10010, LoginLimits::NONE, false).expect("custom"),
    ]
}

fn profiles() -> Vec<ClientProfile> {
    let mut out: Vec<ClientProfile> =
        AUTHENTIC.iter().map(|&v| ClientProfile::of(v, LoginLimits::NONE, false).expect("a family")).collect();
    out.extend(custom());
    out
}

fn authentic(p: &ClientProfile) -> bool {
    p.family != Family::Custom
}

/// A player of `profile` at (`x`, `y`), its slot `k`.
fn player(world: &mut GameWorld, k: i32, x: i32, y: i32, profile: ClientProfile) -> PlayerId {
    let mut q = Player::new(format!("p{k}"), 700 + i64::from(k), world.skills.count(), 14);
    q.index = k;
    q.mob.x = x;
    q.mob.y = y;
    q.logged_in = true;
    let family = profile.family;
    q.profile = Rc::new(profile);
    let framing = codecs::framing(family);
    if framing == Framing::Isaac {
        q.out.authentic(Isaac::new(&[0, 0, 0, 0]), family);
    } else if framing != Framing::Custom {
        q.out.plain(framing, codecs::generator(family, Some(world.image.clone())));
    }
    let p = world.make_player(q);
    world.hold_player(p);
    world.regions.moved_player(&mut world.players, p);
    p
}

/// A world of twenty skills, one viewer of each profile at the same tile.
struct Scene {
    world: GameWorld,
    updater: ViewUpdater,
    viewers: Vec<PlayerId>,
}

impl Scene {
    fn of() -> Option<Scene> {
        let out = support::Out::default();
        let mut world = support::world("rsccabbage.conf", &out)?;
        let mut updater = ViewUpdater::new(&world);
        updater.check_packed(true);
        let viewers = profiles().into_iter().enumerate().map(|(i, p)| player(&mut world, i as i32, X, Y, p)).collect();
        Some(Scene { world, updater, viewers })
    }

    /// One tick's bytes for each viewer.
    fn tick(&mut self) -> Vec<Vec<u8>> {
        self.updater.start_updates(&mut self.world);
        let mut out = Vec::new();
        for &p in &self.viewers {
            self.updater.send_update_packets(&mut self.world, p).expect("the view updates");
            out.push(self.world.player_mut(p).out.take());
        }
        self.world.advance_tick();
        self.world.sweep();
        out
    }

    /// The player in view of every viewer whose look and bubble the tests set.
    fn shown(&mut self) -> PlayerId {
        let [all, _] = custom();
        player(&mut self.world, 40, X + 1, Y, all)
    }

    /// How many ground items, scenery and boundaries `p`'s view holds.
    fn held(&mut self, p: PlayerId) -> [usize; 3] {
        let mut o = Out::new();
        self.world.view_seen(p, &mut o).expect("the view's lists");
        let b = o.as_slice();
        let mut at = 0;
        let mut counts = [0; 7];
        for (k, count) in counts.iter_mut().enumerate() {
            let n = usize::from(b[at]) << 8 | usize::from(b[at + 1]);
            *count = n;
            at += 2 + n * [2, 2, 6, 7, 7, 2, 2][k];
        }
        [counts[2], counts[3], counts[4]]
    }
}

/// The scene with `with` against the scene with `without`, over three ticks, for the viewers `of` takes: each
/// viewer that `lacks` is sent the same bytes, each other one other bytes.
fn compare(
    with: impl Fn(&mut Scene),
    without: impl Fn(&mut Scene),
    lacks: impl Fn(&ClientProfile) -> bool,
    of: impl Fn(&ClientProfile) -> bool,
) {
    let (Some(mut a), Some(mut b)) = (Scene::of(), Scene::of()) else { return };
    with(&mut a);
    without(&mut b);
    let got: Vec<Vec<Vec<u8>>> = (0..3).map(|_| a.tick()).collect();
    let plain: Vec<Vec<Vec<u8>>> = (0..3).map(|_| b.tick()).collect();
    for (i, &p) in a.viewers.iter().enumerate() {
        let profile = a.world.player(p).profile.clone();
        if !of(&profile) {
            continue;
        }
        let same = (0..3).all(|t| got[t][i] == plain[t][i]);
        if lacks(&profile) {
            for t in 0..3 {
                assert_eq!(got[t][i], plain[t][i], "{} is sent nothing of it, tick {t}", profile.family.name());
            }
        } else {
            assert!(!same, "{} ({}) is sent it", profile.family.name(), profile.known_limits);
        }
    }
}

fn npc(s: &mut Scene) -> fastrsc_server::model::NpcId {
    let loc = NpcLoc { id: CUSTOM_NPC, start_x: X + 2, start_y: Y, min_x: X + 2, max_x: X + 2, min_y: Y, max_y: Y };
    s.world.register_npc(loc).expect("an NPC registers")
}

#[test]
fn a_custom_npc_is_in_no_authentic_view() {
    let Some(mut s) = Scene::of() else { return };
    let n = npc(&mut s);
    s.tick();
    for &p in &s.viewers {
        let q = s.world.player(p);
        assert_eq!(q.view.sees_npc(n), !authentic(&q.profile), "{} holds the NPC", q.profile.family.name());
    }
    compare(
        |c| {
            npc(c);
        },
        |_| {},
        authentic,
        |_| true,
    );
}

fn altar(s: &mut Scene) {
    s.world
        .register_scenery(SceneryLoc { id: ALTAR, x: X + 3, y: Y + 3, direction: 0, r#type: 0 })
        .expect("it registers");
}

fn door(s: &mut Scene) {
    s.world
        .register_scenery(SceneryLoc { id: BOUNDARY, x: X - 3, y: Y - 3, direction: 0, r#type: 1 })
        .expect("it registers");
}

fn lacks_door(p: &ClientProfile) -> bool {
    authentic(p) && p.max_boundary_id < BOUNDARY
}

#[test]
fn custom_scenery_and_a_boundary_past_the_familys_are_not_sent() {
    let (Some(mut a), Some(mut b)) = (Scene::of(), Scene::of()) else { return };
    altar(&mut a);
    door(&mut a);
    a.tick();
    b.tick();
    for i in 0..a.viewers.len() {
        let (p, q) = (a.viewers[i], b.viewers[i]);
        let profile = a.world.player(p).profile.clone();
        let [_, scenery, walls] = a.held(p);
        let [_, plain_scenery, plain_walls] = b.held(q);
        let name = profile.family.name();
        assert_eq!(scenery - plain_scenery, usize::from(!authentic(&profile)), "{name} holds the altar");
        assert_eq!(walls - plain_walls, usize::from(!lacks_door(&profile)), "{name} holds the boundary");
    }
    compare(altar, |_| {}, authentic, |_| true);
    compare(door, |_| {}, lacks_door, |_| true);
}

#[test]
fn a_custom_items_bubble_and_ground_item_are_not_sent() {
    compare(
        |c| {
            let b = c.shown();
            c.world.player_mut(b).action_bubble = CUSTOM_ITEM;
        },
        |c| {
            let b = c.shown();
            c.world.player_mut(b).action_bubble = -1;
        },
        authentic,
        |_| true,
    );
    let Some(mut s) = Scene::of() else { return };
    let own: Vec<_> = s
        .viewers
        .clone()
        .into_iter()
        .map(|p| {
            let g = s.world.place_item(CUSTOM_ITEM, 1, false, Some(p), X + 1, Y + 1);
            s.world.ground.hold(g);
            g
        })
        .collect();
    s.tick();
    for (i, &p) in s.viewers.iter().enumerate() {
        let q = s.world.player(p);
        assert_eq!(q.view.sees_item(own[i]), !authentic(&q.profile), "{} holds its own item", q.profile.family.name());
    }
}

#[test]
fn worn_sprites_and_colours_past_the_familys_are_sent_as_its_own() {
    compare(
        |c| {
            let b = c.shown();
            let q = c.world.player_mut(b);
            q.worn_items[1] = CUSTOM_SPRITE;
            q.hair_colour = 12;
            q.top_colour = 20;
        },
        |c| {
            let b = c.shown();
            let q = c.world.player_mut(b);
            q.worn_items[1] = 0;
            q.hair_colour = 9;
            q.top_colour = 14;
        },
        authentic,
        |p| p.family != Family::R38,
    );
    // 38's sprites are its own conversion's, within its sprites already: of 38, only the colours are tested.
    compare(
        |c| {
            let b = c.shown();
            let q = c.world.player_mut(b);
            q.hair_colour = 12;
            q.skin_colour = 20;
        },
        |c| {
            let b = c.shown();
            let q = c.world.player_mut(b);
            q.hair_colour = 9;
            q.skin_colour = nearest_skin(20, 4);
        },
        authentic,
        |_| true,
    );
}

/// The Scythe's sprite, 229, its index 228 the last of the 229 sprites the 177 to 235 clients hold, is sent to them and
/// to a custom client whose login declares Client_Base's 228 (its sprites less one); 230 is sent to neither.
#[test]
fn the_last_sprite_a_family_holds_is_sent() {
    let wear = |id: i32| {
        move |c: &mut Scene| {
            let b = c.shown();
            c.world.player_mut(b).worn_items[4] = id;
        }
    };
    let fewer = [Family::R69, Family::R115, Family::R140];
    compare(wear(SCYTHE), wear(0), |p| fewer.contains(&p.family), |p| p.family != Family::R38);
    compare(wear(SCYTHE + 1), wear(0), authentic, |p| p.family != Family::R38);
    let limits = LoginLimits {
        max_item_id: 1289,
        max_npc_id: 793,
        max_scenery_id: 1188,
        max_boundary_id: 213,
        max_animation_id: 228,
        max_skin_color: 4,
        android_client: false,
    };
    let base = ClientProfile::of(10010, limits, false).expect("custom");
    assert_eq!(base.worn(SCYTHE), SCYTHE, "Client_Base's limits hold the Scythe");
    assert_eq!(base.worn(SCYTHE + 1), 0, "Client_Base's limits hold no sprite past it");
}

#[test]
fn a_stat_past_the_eighteen_reaches_only_a_custom_client() {
    let out = support::Out::default();
    let Some(mut world) = support::world("rsccabbage.conf", &out) else { return };
    assert_eq!(world.skills.count(), 20);
    for (k, profile) in profiles().into_iter().enumerate() {
        let lacks = authentic(&profile);
        assert_eq!(profile.has_skill(RUNECRAFT), !lacks);
        let name = profile.family.name();
        let p = player(&mut world, k as i32, X, Y, profile);
        let q = world.player_mut(p);
        q.out.take();
        q.send(&Outbound::Stat(Stat { skill: RUNECRAFT, current: 1, max: 1, xp: 0 })).expect("sent");
        q.send(&Outbound::ExperienceChange(ExperienceChange { skill: RUNECRAFT, current: 1, max: 1, xp: 40 }))
            .expect("sent");
        q.send(&Outbound::Experience(Experience { skill: RUNECRAFT, xp: 40 })).expect("sent");
        assert_eq!(q.out.take().is_empty(), lacks, "{name} is sent skill 18's");
    }
}
