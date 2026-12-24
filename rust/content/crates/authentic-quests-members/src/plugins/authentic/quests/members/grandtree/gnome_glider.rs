// Translated from fastrsc/content/plugins/authentic/quests/members/grandtree/GnomeGlider.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::npc_id::NpcId;
use fastrsc_content_api::api::content::resumable_crossings;
use fastrsc_content_api::api::content::resumable_crossings::Crossing;
use fastrsc_content_api::api::content::resumable_crossings::Resumer;
use fastrsc_content_api::api::model::entity::game_object::GameObject;
use fastrsc_content_api::api::model::entity::npc::npc::Npc;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::model::point::Point;
use fastrsc_content_api::api::plugins::functions::delay;
use fastrsc_content_api::api::plugins::functions::ifnearvisnpc;
use fastrsc_content_api::api::plugins::functions::mes;
use fastrsc_content_api::api::plugins::functions::multi;
use fastrsc_content_api::api::plugins::functions::multi_player_npc_bool_strs;
use fastrsc_content_api::api::plugins::functions::npcsay;
use fastrsc_content_api::api::plugins::functions::say;
use fastrsc_content_api::api::plugins::triggers::op_loc_trigger::OpLocTrigger;
use fastrsc_content_api::api::plugins::triggers::talk_npc_trigger::TalkNpcTrigger;
use fastrsc_content_api::api::util::rsc::data_conversions;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct GnomeGlider {
    me: Weak<GnomeGlider>,
}
impl GnomeGlider {
    pub fn new(cx: &Cx) -> Result<Rc<GnomeGlider>> {
        Ok(Rc::new_cyclic(|me| GnomeGlider { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<GnomeGlider> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
    /// A flight from its take-off from {@code from}, to where {@code crossing} lands, then "ouch" but back at the Stronghold
    /// (GnomeGlider.java:57-59, :88-91): before the take-off's wait the record names the landing, and it is cleared as the
    /// player lands.
    pub async fn flight(cx: &Cx, player: Option<Player>, n: Option<Npc>, crossing: Crossing, from: i32) -> Result<()> {
        match from {
            0 => {
                nn(&player)?.teleport(cx, 221, 3567)?;
                resumable_crossings::reached(cx, player, crossing, 1)?;
                say(cx, player, n, &["whhaaaaaaaaaagghhh"]).await?;
                match crossing {
                    Crossing::GLIDER_TO_KARAMJA => {
                        nn(&player)?.teleport(cx, 389, 753)?;
                    }
                    Crossing::GLIDER_TO_VARROCK => {
                        nn(&player)?.teleport(cx, 58, 504)?;
                    }
                    Crossing::GLIDER_TO_AL_KHARID => {
                        nn(&player)?.teleport(cx, 88, 664)?;
                    }
                    Crossing::GLIDER_TO_WHITE_WOLF_MOUNTAIN => {
                        nn(&player)?.teleport(cx, 400, 461)?;
                    }
                    Crossing::GLIDER_TO_STRONGHOLD => {
                        nn(&player)?.teleport(cx, 414, 2995)?;
                    }
                    _ => {
                        return Err(Fault::with(Throwable::IllegalArgumentException, crossing.name().to_string()));
                    }
                }
                resumable_crossings::crossed(cx, player)?;
                if crossing != Crossing::GLIDER_TO_STRONGHOLD {
                    say(cx, player, n, &["ouch"]).await?;
                }
            }
            1 => {
                match crossing {
                    Crossing::GLIDER_TO_KARAMJA => {
                        nn(&player)?.teleport(cx, 389, 753)?;
                    }
                    Crossing::GLIDER_TO_VARROCK => {
                        nn(&player)?.teleport(cx, 58, 504)?;
                    }
                    Crossing::GLIDER_TO_AL_KHARID => {
                        nn(&player)?.teleport(cx, 88, 664)?;
                    }
                    Crossing::GLIDER_TO_WHITE_WOLF_MOUNTAIN => {
                        nn(&player)?.teleport(cx, 400, 461)?;
                    }
                    Crossing::GLIDER_TO_STRONGHOLD => {
                        nn(&player)?.teleport(cx, 414, 2995)?;
                    }
                    _ => {
                        return Err(Fault::with(Throwable::IllegalArgumentException, crossing.name().to_string()));
                    }
                }
                resumable_crossings::crossed(cx, player)?;
                if crossing != Crossing::GLIDER_TO_STRONGHOLD {
                    say(cx, player, n, &["ouch"]).await?;
                }
            }
            _ => {
                return Err(Fault::with(Throwable::IllegalArgumentException, format!("step {}", from)));
            }
        }
        Ok(())
    }
    /// The Grand Tree quest's flight that crashes in south Karamja from {@code from} (GnomeGlider.java:158-178), each call
    /// that says lines a step: before its waits the record names the next step, and it is cleared as the jogre gives chase.
    /// The pilot and the jogre, found within 5 and 15 tiles, are found again the same way for a step after the one that
    /// found them; one not found skips its lines, as there.
    pub async fn crash(cx: &Cx, player: Option<Player>, n: Option<Npc>, from: i32) -> Result<()> {
        let mut pilot: Option<Npc> = if (from >= 3) && (from <= 7) {
            ifnearvisnpc(cx, player, NpcId::GNOME_PILOT_KARAMJA_BROKEN.id(), 5)?
        } else {
            None
        };
        let mut jogre: Option<Npc> = if from == 9 { ifnearvisnpc(cx, player, NpcId::JOGRE.id(), 15)? } else { None };
        match from {
            0 => {
                nn(&player)?.teleport(cx, 221, 3567)?;
                resumable_crossings::reached(cx, player, Crossing::GLIDER_CRASH_IN_KARAMJA, 1)?;
                say(cx, player, n, &["whhaaaaaaaaaagghhh"]).await?;
                nn(&player)?.teleport(cx, 425, 764)?;
                resumable_crossings::reached(cx, player, Crossing::GLIDER_CRASH_IN_KARAMJA, 2)?;
                say(cx, player, n, &["ouch"]).await?;
                pilot = ifnearvisnpc(cx, player, NpcId::GNOME_PILOT_KARAMJA_BROKEN.id(), 5)?;
                if pilot.is_some() {
                    resumable_crossings::reached(cx, player, Crossing::GLIDER_CRASH_IN_KARAMJA, 3)?;
                    npcsay(cx, player, pilot, &["ouch"]).await?;
                }
                if pilot.is_some() {
                    nn(&player)?.message(cx, Some("you crash in south karamja"))?;
                    resumable_crossings::reached(cx, player, Crossing::GLIDER_CRASH_IN_KARAMJA, 4)?;
                    npcsay(cx, player, pilot, &["sorry about that, are you ok"]).await?;
                }
                if pilot.is_some() {
                    resumable_crossings::reached(cx, player, Crossing::GLIDER_CRASH_IN_KARAMJA, 5)?;
                    say(cx, player, pilot, &["i seem to be fine, can't say the same for your glider"]).await?;
                }
                if pilot.is_some() {
                    resumable_crossings::reached(cx, player, Crossing::GLIDER_CRASH_IN_KARAMJA, 6)?;
                    npcsay(
                        cx,
                        player,
                        pilot,
                        &[
                            "i don't think i can fix this",
                            "looks like we'll be heading back by foot",
                            "i hope you find what you came for adventurer",
                        ],
                    )
                    .await?;
                }
                if pilot.is_some() {
                    resumable_crossings::reached(cx, player, Crossing::GLIDER_CRASH_IN_KARAMJA, 7)?;
                    say(cx, player, pilot, &["me too, take care little man"]).await?;
                }
                if pilot.is_some() {
                    resumable_crossings::reached(cx, player, Crossing::GLIDER_CRASH_IN_KARAMJA, 8)?;
                    npcsay(cx, player, pilot, &["traveller watch out"]).await?;
                }
                jogre = ifnearvisnpc(cx, player, NpcId::JOGRE.id(), 15)?;
                if jogre.is_some() {
                    resumable_crossings::reached(cx, player, Crossing::GLIDER_CRASH_IN_KARAMJA, 9)?;
                    npcsay(cx, player, jogre, &["grrrrr"]).await?;
                }
                if jogre.is_some() {
                    nn(&jogre)?.set_chasing(cx, player)?;
                }
                resumable_crossings::crossed(cx, player)?;
            }
            1 => {
                nn(&player)?.teleport(cx, 425, 764)?;
                resumable_crossings::reached(cx, player, Crossing::GLIDER_CRASH_IN_KARAMJA, 2)?;
                say(cx, player, n, &["ouch"]).await?;
                pilot = ifnearvisnpc(cx, player, NpcId::GNOME_PILOT_KARAMJA_BROKEN.id(), 5)?;
                if pilot.is_some() {
                    resumable_crossings::reached(cx, player, Crossing::GLIDER_CRASH_IN_KARAMJA, 3)?;
                    npcsay(cx, player, pilot, &["ouch"]).await?;
                }
                if pilot.is_some() {
                    nn(&player)?.message(cx, Some("you crash in south karamja"))?;
                    resumable_crossings::reached(cx, player, Crossing::GLIDER_CRASH_IN_KARAMJA, 4)?;
                    npcsay(cx, player, pilot, &["sorry about that, are you ok"]).await?;
                }
                if pilot.is_some() {
                    resumable_crossings::reached(cx, player, Crossing::GLIDER_CRASH_IN_KARAMJA, 5)?;
                    say(cx, player, pilot, &["i seem to be fine, can't say the same for your glider"]).await?;
                }
                if pilot.is_some() {
                    resumable_crossings::reached(cx, player, Crossing::GLIDER_CRASH_IN_KARAMJA, 6)?;
                    npcsay(
                        cx,
                        player,
                        pilot,
                        &[
                            "i don't think i can fix this",
                            "looks like we'll be heading back by foot",
                            "i hope you find what you came for adventurer",
                        ],
                    )
                    .await?;
                }
                if pilot.is_some() {
                    resumable_crossings::reached(cx, player, Crossing::GLIDER_CRASH_IN_KARAMJA, 7)?;
                    say(cx, player, pilot, &["me too, take care little man"]).await?;
                }
                if pilot.is_some() {
                    resumable_crossings::reached(cx, player, Crossing::GLIDER_CRASH_IN_KARAMJA, 8)?;
                    npcsay(cx, player, pilot, &["traveller watch out"]).await?;
                }
                jogre = ifnearvisnpc(cx, player, NpcId::JOGRE.id(), 15)?;
                if jogre.is_some() {
                    resumable_crossings::reached(cx, player, Crossing::GLIDER_CRASH_IN_KARAMJA, 9)?;
                    npcsay(cx, player, jogre, &["grrrrr"]).await?;
                }
                if jogre.is_some() {
                    nn(&jogre)?.set_chasing(cx, player)?;
                }
                resumable_crossings::crossed(cx, player)?;
            }
            2 => {
                pilot = ifnearvisnpc(cx, player, NpcId::GNOME_PILOT_KARAMJA_BROKEN.id(), 5)?;
                if pilot.is_some() {
                    resumable_crossings::reached(cx, player, Crossing::GLIDER_CRASH_IN_KARAMJA, 3)?;
                    npcsay(cx, player, pilot, &["ouch"]).await?;
                }
                if pilot.is_some() {
                    nn(&player)?.message(cx, Some("you crash in south karamja"))?;
                    resumable_crossings::reached(cx, player, Crossing::GLIDER_CRASH_IN_KARAMJA, 4)?;
                    npcsay(cx, player, pilot, &["sorry about that, are you ok"]).await?;
                }
                if pilot.is_some() {
                    resumable_crossings::reached(cx, player, Crossing::GLIDER_CRASH_IN_KARAMJA, 5)?;
                    say(cx, player, pilot, &["i seem to be fine, can't say the same for your glider"]).await?;
                }
                if pilot.is_some() {
                    resumable_crossings::reached(cx, player, Crossing::GLIDER_CRASH_IN_KARAMJA, 6)?;
                    npcsay(
                        cx,
                        player,
                        pilot,
                        &[
                            "i don't think i can fix this",
                            "looks like we'll be heading back by foot",
                            "i hope you find what you came for adventurer",
                        ],
                    )
                    .await?;
                }
                if pilot.is_some() {
                    resumable_crossings::reached(cx, player, Crossing::GLIDER_CRASH_IN_KARAMJA, 7)?;
                    say(cx, player, pilot, &["me too, take care little man"]).await?;
                }
                if pilot.is_some() {
                    resumable_crossings::reached(cx, player, Crossing::GLIDER_CRASH_IN_KARAMJA, 8)?;
                    npcsay(cx, player, pilot, &["traveller watch out"]).await?;
                }
                jogre = ifnearvisnpc(cx, player, NpcId::JOGRE.id(), 15)?;
                if jogre.is_some() {
                    resumable_crossings::reached(cx, player, Crossing::GLIDER_CRASH_IN_KARAMJA, 9)?;
                    npcsay(cx, player, jogre, &["grrrrr"]).await?;
                }
                if jogre.is_some() {
                    nn(&jogre)?.set_chasing(cx, player)?;
                }
                resumable_crossings::crossed(cx, player)?;
            }
            3 => {
                if pilot.is_some() {
                    nn(&player)?.message(cx, Some("you crash in south karamja"))?;
                    resumable_crossings::reached(cx, player, Crossing::GLIDER_CRASH_IN_KARAMJA, 4)?;
                    npcsay(cx, player, pilot, &["sorry about that, are you ok"]).await?;
                }
                if pilot.is_some() {
                    resumable_crossings::reached(cx, player, Crossing::GLIDER_CRASH_IN_KARAMJA, 5)?;
                    say(cx, player, pilot, &["i seem to be fine, can't say the same for your glider"]).await?;
                }
                if pilot.is_some() {
                    resumable_crossings::reached(cx, player, Crossing::GLIDER_CRASH_IN_KARAMJA, 6)?;
                    npcsay(
                        cx,
                        player,
                        pilot,
                        &[
                            "i don't think i can fix this",
                            "looks like we'll be heading back by foot",
                            "i hope you find what you came for adventurer",
                        ],
                    )
                    .await?;
                }
                if pilot.is_some() {
                    resumable_crossings::reached(cx, player, Crossing::GLIDER_CRASH_IN_KARAMJA, 7)?;
                    say(cx, player, pilot, &["me too, take care little man"]).await?;
                }
                if pilot.is_some() {
                    resumable_crossings::reached(cx, player, Crossing::GLIDER_CRASH_IN_KARAMJA, 8)?;
                    npcsay(cx, player, pilot, &["traveller watch out"]).await?;
                }
                jogre = ifnearvisnpc(cx, player, NpcId::JOGRE.id(), 15)?;
                if jogre.is_some() {
                    resumable_crossings::reached(cx, player, Crossing::GLIDER_CRASH_IN_KARAMJA, 9)?;
                    npcsay(cx, player, jogre, &["grrrrr"]).await?;
                }
                if jogre.is_some() {
                    nn(&jogre)?.set_chasing(cx, player)?;
                }
                resumable_crossings::crossed(cx, player)?;
            }
            4 => {
                if pilot.is_some() {
                    resumable_crossings::reached(cx, player, Crossing::GLIDER_CRASH_IN_KARAMJA, 5)?;
                    say(cx, player, pilot, &["i seem to be fine, can't say the same for your glider"]).await?;
                }
                if pilot.is_some() {
                    resumable_crossings::reached(cx, player, Crossing::GLIDER_CRASH_IN_KARAMJA, 6)?;
                    npcsay(
                        cx,
                        player,
                        pilot,
                        &[
                            "i don't think i can fix this",
                            "looks like we'll be heading back by foot",
                            "i hope you find what you came for adventurer",
                        ],
                    )
                    .await?;
                }
                if pilot.is_some() {
                    resumable_crossings::reached(cx, player, Crossing::GLIDER_CRASH_IN_KARAMJA, 7)?;
                    say(cx, player, pilot, &["me too, take care little man"]).await?;
                }
                if pilot.is_some() {
                    resumable_crossings::reached(cx, player, Crossing::GLIDER_CRASH_IN_KARAMJA, 8)?;
                    npcsay(cx, player, pilot, &["traveller watch out"]).await?;
                }
                jogre = ifnearvisnpc(cx, player, NpcId::JOGRE.id(), 15)?;
                if jogre.is_some() {
                    resumable_crossings::reached(cx, player, Crossing::GLIDER_CRASH_IN_KARAMJA, 9)?;
                    npcsay(cx, player, jogre, &["grrrrr"]).await?;
                }
                if jogre.is_some() {
                    nn(&jogre)?.set_chasing(cx, player)?;
                }
                resumable_crossings::crossed(cx, player)?;
            }
            5 => {
                if pilot.is_some() {
                    resumable_crossings::reached(cx, player, Crossing::GLIDER_CRASH_IN_KARAMJA, 6)?;
                    npcsay(
                        cx,
                        player,
                        pilot,
                        &[
                            "i don't think i can fix this",
                            "looks like we'll be heading back by foot",
                            "i hope you find what you came for adventurer",
                        ],
                    )
                    .await?;
                }
                if pilot.is_some() {
                    resumable_crossings::reached(cx, player, Crossing::GLIDER_CRASH_IN_KARAMJA, 7)?;
                    say(cx, player, pilot, &["me too, take care little man"]).await?;
                }
                if pilot.is_some() {
                    resumable_crossings::reached(cx, player, Crossing::GLIDER_CRASH_IN_KARAMJA, 8)?;
                    npcsay(cx, player, pilot, &["traveller watch out"]).await?;
                }
                jogre = ifnearvisnpc(cx, player, NpcId::JOGRE.id(), 15)?;
                if jogre.is_some() {
                    resumable_crossings::reached(cx, player, Crossing::GLIDER_CRASH_IN_KARAMJA, 9)?;
                    npcsay(cx, player, jogre, &["grrrrr"]).await?;
                }
                if jogre.is_some() {
                    nn(&jogre)?.set_chasing(cx, player)?;
                }
                resumable_crossings::crossed(cx, player)?;
            }
            6 => {
                if pilot.is_some() {
                    resumable_crossings::reached(cx, player, Crossing::GLIDER_CRASH_IN_KARAMJA, 7)?;
                    say(cx, player, pilot, &["me too, take care little man"]).await?;
                }
                if pilot.is_some() {
                    resumable_crossings::reached(cx, player, Crossing::GLIDER_CRASH_IN_KARAMJA, 8)?;
                    npcsay(cx, player, pilot, &["traveller watch out"]).await?;
                }
                jogre = ifnearvisnpc(cx, player, NpcId::JOGRE.id(), 15)?;
                if jogre.is_some() {
                    resumable_crossings::reached(cx, player, Crossing::GLIDER_CRASH_IN_KARAMJA, 9)?;
                    npcsay(cx, player, jogre, &["grrrrr"]).await?;
                }
                if jogre.is_some() {
                    nn(&jogre)?.set_chasing(cx, player)?;
                }
                resumable_crossings::crossed(cx, player)?;
            }
            7 => {
                if pilot.is_some() {
                    resumable_crossings::reached(cx, player, Crossing::GLIDER_CRASH_IN_KARAMJA, 8)?;
                    npcsay(cx, player, pilot, &["traveller watch out"]).await?;
                }
                jogre = ifnearvisnpc(cx, player, NpcId::JOGRE.id(), 15)?;
                if jogre.is_some() {
                    resumable_crossings::reached(cx, player, Crossing::GLIDER_CRASH_IN_KARAMJA, 9)?;
                    npcsay(cx, player, jogre, &["grrrrr"]).await?;
                }
                if jogre.is_some() {
                    nn(&jogre)?.set_chasing(cx, player)?;
                }
                resumable_crossings::crossed(cx, player)?;
            }
            8 => {
                jogre = ifnearvisnpc(cx, player, NpcId::JOGRE.id(), 15)?;
                if jogre.is_some() {
                    resumable_crossings::reached(cx, player, Crossing::GLIDER_CRASH_IN_KARAMJA, 9)?;
                    npcsay(cx, player, jogre, &["grrrrr"]).await?;
                }
                if jogre.is_some() {
                    nn(&jogre)?.set_chasing(cx, player)?;
                }
                resumable_crossings::crossed(cx, player)?;
            }
            9 => {
                if jogre.is_some() {
                    nn(&jogre)?.set_chasing(cx, player)?;
                }
                resumable_crossings::crossed(cx, player)?;
            }
            _ => {
                return Err(Fault::with(Throwable::IllegalArgumentException, format!("step {}", from)));
            }
        }
        Ok(())
    }
}
impl Resumer for GnomeGlider {
    fn crossings(&self, cx: &Cx) -> Result<Arr<Crossing>> {
        return Ok(arr![
            Crossing::GLIDER_TO_KARAMJA,
            Crossing::GLIDER_TO_VARROCK,
            Crossing::GLIDER_TO_AL_KHARID,
            Crossing::GLIDER_TO_WHITE_WOLF_MOUNTAIN,
            Crossing::GLIDER_CRASH_IN_KARAMJA,
            Crossing::GLIDER_TO_STRONGHOLD,
        ]);
    }
    /// A flight run on from a step a save caught it at, a deliberate deviation (design §2, D-resumable-crossings). The Grand
    /// Tree's pilot the player's lines after the take-off are said to is the world's one (GnomeGlider.java:91), found again,
    /// and said to no one should it be gone; the crash's pilot and jogre are found again as the flight finds them.
    fn resume<'a>(
        &'a self,
        cx: &'a Cx,
        player: Option<Player>,
        crossing: Crossing,
        step: i32,
        place: Point,
    ) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            let pilot: Option<Npc> = if crossing == Crossing::GLIDER_TO_STRONGHOLD {
                None
            } else {
                nn(&player)?.get_world(cx)?.get_npc_by_id(cx, NpcId::GNOME_PILOT_GRANDTREE.id())?
            };
            if crossing == Crossing::GLIDER_CRASH_IN_KARAMJA {
                GnomeGlider::crash(cx, player, pilot, step).await?;
            } else {
                GnomeGlider::flight(cx, player, pilot, crossing, step).await?;
            }
            Ok(())
        })
    }
}
impl OpLocTrigger for GnomeGlider {
    fn block_op_loc(&self, cx: &Cx, n: Player, obj: GameObject, command: String) -> Result<bool> {
        return Ok(obj.get_id(cx)? == 618);
    }
    fn on_op_loc<'a>(&'a self, cx: &'a Cx, player: Player, obj: GameObject, command: String) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            mes(cx, &["only the gnomes can fly these"])?;
            Ok(())
        })
    }
}
impl TalkNpcTrigger for GnomeGlider {
    fn block_talk_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        return Ok(data_conversions::in_array(
            cx,
            Some(arr![
                NpcId::GNOME_PILOT_GRANDTREE.id(),
                NpcId::GNOME_PILOT_KARAMJA_BROKEN.id(),
                NpcId::GNOME_PILOT_KARAMJA.id(),
                NpcId::GNOME_PILOT_VARROCK.id(),
                NpcId::GNOME_PILOT_ALKHARID.id(),
                NpcId::GNOME_PILOT_WHITEMOUNTAIN.id(),
            ]),
            n.get_id(cx)?,
        )?);
    }
    fn on_talk_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if n.get_id(cx)? == NpcId::GNOME_PILOT_VARROCK.id() {
                say(cx, Some(player), Some(n), &["hello again"]).await?;
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "well hello adventurer",
                        "as you can see we crashed on impact",
                        "i don't think it'll fly again",
                        "sorry but you'll have to walk",
                    ],
                )
                .await?;
            } else if ((n.get_id(cx)? == NpcId::GNOME_PILOT_KARAMJA.id())
                || (n.get_id(cx)? == NpcId::GNOME_PILOT_ALKHARID.id()))
                || (n.get_id(cx)? == NpcId::GNOME_PILOT_WHITEMOUNTAIN.id())
            {
                if player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::GRAND_TREE)? == (-1) {
                    say(cx, Some(player), Some(n), &["hello again"]).await?;
                    npcsay(cx, Some(player), Some(n), &["well hello adventurer"]).await?;
                    npcsay(cx, Some(player), Some(n), &["would you like to go to the tree gnome stronghold?"]).await?;
                    let travel_back_menu: i32 = multi(cx, player, Some(n), &["ok then", "no thanks"]).await?;
                    if travel_back_menu == 0 {
                        npcsay(cx, Some(player), Some(n), &["ok, hold on tight"]).await?;
                        mes(cx, &["you both hold onto the wooden beam"])?;
                        delay(cx, 3).await?;
                        mes(cx, &["you take a few steps backand rush forwards"])?;
                        delay(cx, 3).await?;
                        mes(cx, &["the glider just lifts of the ground"])?;
                        delay(cx, 3).await?;
                        GnomeGlider::flight(cx, Some(player), Some(n), Crossing::GLIDER_TO_STRONGHOLD, 0).await?;
                    }
                    return Ok(());
                }
                say(cx, Some(player), Some(n), &["hello"]).await?;
                npcsay(cx, Some(player), Some(n), &["hello traveller"]).await?;
            } else if n.get_id(cx)? == NpcId::GNOME_PILOT_GRANDTREE.id() {
                say(cx, Some(player), Some(n), &["hello"]).await?;
                if player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::GRAND_TREE)? == (-1) {
                    npcsay(cx, Some(player), Some(n), &["well hello again traveller"]).await?;
                    npcsay(cx, Some(player), Some(n), &["can i take you somewhere?"]).await?;
                    npcsay(cx, Some(player), Some(n), &["i can fly like the birds"]).await?;
                    let menu: i32 = multi_player_npc_bool_strs(
                        cx,
                        player,
                        Some(n),
                        false,
                        &["karamja", "varrock", "Al kharid", "white wolf mountain", "I'll stay here thanks"],
                    )
                    .await?;
                    //do not send over
                    if menu == 0 {
                        say(cx, Some(player), Some(n), &["take me to karamja"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &["ok, your the boss, jump on", "hold on tight, it'll be a rough ride"],
                        )
                        .await?;
                        mes(cx, &["you hold on tight to the glider's wooden beam"])?;
                        delay(cx, 3).await?;
                        mes(cx, &["the pilot leans back and then pushes the glider forward"])?;
                        delay(cx, 3).await?;
                        mes(cx, &["you float softly off the grand tree"])?;
                        delay(cx, 3).await?;
                        GnomeGlider::flight(cx, Some(player), Some(n), Crossing::GLIDER_TO_KARAMJA, 0).await?;
                    } else if menu == 1 {
                        say(cx, Some(player), Some(n), &["take me to Varrock"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &["ok, your the boss, jump on", "hold on tight, it'll be a rough ride"],
                        )
                        .await?;
                        mes(cx, &["you hold on tight to the glider's wooden beam"])?;
                        delay(cx, 3).await?;
                        mes(cx, &["the pilot leans back and then pushes the glider forward"])?;
                        delay(cx, 3).await?;
                        mes(cx, &["you float softly off the grand tree"])?;
                        delay(cx, 3).await?;
                        GnomeGlider::flight(cx, Some(player), Some(n), Crossing::GLIDER_TO_VARROCK, 0).await?;
                    } else if menu == 2 {
                        say(cx, Some(player), Some(n), &["take me to Al kharid"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &["ok, your the boss, jump on", "hold on tight, it'll be a rough ride"],
                        )
                        .await?;
                        mes(cx, &["you hold on tight to the glider's wooden beam"])?;
                        delay(cx, 3).await?;
                        mes(cx, &["the pilot leans back and then pushes the glider forward"])?;
                        delay(cx, 3).await?;
                        mes(cx, &["you float softly off the grand tree"])?;
                        delay(cx, 3).await?;
                        GnomeGlider::flight(cx, Some(player), Some(n), Crossing::GLIDER_TO_AL_KHARID, 0).await?;
                    } else if menu == 3 {
                        say(cx, Some(player), Some(n), &["take me to White wolf mountain"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &["ok, your the boss, jump on", "hold on tight, it'll be a rough ride"],
                        )
                        .await?;
                        mes(cx, &["you hold on tight to the glider's wooden beam"])?;
                        delay(cx, 3).await?;
                        mes(cx, &["the pilot leans back and then pushes the glider forward"])?;
                        delay(cx, 3).await?;
                        mes(cx, &["you float softly off the grand tree"])?;
                        delay(cx, 3).await?;
                        GnomeGlider::flight(cx, Some(player), Some(n), Crossing::GLIDER_TO_WHITE_WOLF_MOUNTAIN, 0)
                            .await?;
                    } else if menu == 4 {
                        say(cx, Some(player), Some(n), &["i'll stay here thanks"]).await?;
                        npcsay(cx, Some(player), Some(n), &["no worries, let me know if you change your mind"]).await?;
                    }
                    return Ok(());
                } else if (player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::GRAND_TREE)? >= 8)
                    && (player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::GRAND_TREE)? <= 9)
                {
                    npcsay(cx, Some(player), Some(n), &["hi, the king said that you need to leave"]).await?;
                    say(cx, Some(player), Some(n), &["yes, apparently humans are invading"]).await?;
                    npcsay(cx, Some(player), Some(n), &["i find that hard to believe", "i have lots of human friends"])
                        .await?;
                    say(cx, Some(player), Some(n), &["it seems a bit strange to me"]).await?;
                    npcsay(cx, Some(player), Some(n), &["well, would you like me to take you somewhere?"]).await?;
                    let menu: i32 = multi(
                        cx,
                        player,
                        Some(n),
                        &["actually yes, take me to karamja", "no thanks i'm going to hang around"],
                    )
                    .await?;
                    if menu == 0 {
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &["ok, your the boss, jump on", "hold on tight, it'll be a rough ride"],
                        )
                        .await?;
                        mes(cx, &["you hold on tight to the glider's wooden beam"])?;
                        delay(cx, 3).await?;
                        mes(cx, &["the pilot leans back and then pushes the glider forward"])?;
                        delay(cx, 3).await?;
                        mes(cx, &["you float softly off the grand tree"])?;
                        delay(cx, 3).await?;
                        GnomeGlider::crash(cx, Some(player), Some(n), 0).await?;
                    } else if menu == 1 {
                        npcsay(cx, Some(player), Some(n), &["ok, i'll be here if you need me"]).await?;
                    }
                    return Ok(());
                }
                npcsay(cx, Some(player), Some(n), &["hello traveller"]).await?;
            } else if n.get_id(cx)? == NpcId::GNOME_PILOT_KARAMJA_BROKEN.id() {
                player.message(cx, Some("The Gnome pilot does not appear interested in talking"))?;
            }
            Ok(())
        })
    }
}
