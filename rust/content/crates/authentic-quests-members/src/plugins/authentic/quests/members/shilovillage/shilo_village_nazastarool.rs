// Translated from fastrsc/content/plugins/authentic/quests/members/shilovillage/ShiloVillageNazastarool.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::constants::npc_id::NpcId;
use fastrsc_content_api::api::constants::skill;
use fastrsc_content_api::api::model::entity::game_object::GameObject;
use fastrsc_content_api::api::model::entity::npc::npc::Npc;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::plugins::functions::addnpc;
use fastrsc_content_api::api::plugins::functions::delay;
use fastrsc_content_api::api::plugins::functions::get_current_level;
use fastrsc_content_api::api::plugins::functions::give;
use fastrsc_content_api::api::plugins::functions::mes;
use fastrsc_content_api::api::plugins::functions::multi_player_strs;
use fastrsc_content_api::api::plugins::functions::npcsay;
use fastrsc_content_api::api::plugins::triggers::escape_npc_trigger::EscapeNpcTrigger;
use fastrsc_content_api::api::plugins::triggers::kill_npc_trigger::KillNpcTrigger;
use fastrsc_content_api::api::plugins::triggers::op_loc_trigger::OpLocTrigger;
use fastrsc_content_api::api::plugins::triggers::spell_npc_trigger::SpellNpcTrigger;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct ShiloVillageNazastarool {
    me: Weak<ShiloVillageNazastarool>,
}
impl ShiloVillageNazastarool {
    pub const TOMB_DOLMEN_NAZASTAROOL: i32 = 724;
    pub fn new(cx: &Cx) -> Result<Rc<ShiloVillageNazastarool>> {
        Ok(Rc::new_cyclic(|me| ShiloVillageNazastarool { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<ShiloVillageNazastarool> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
    pub async fn choke(&self, cx: &Cx, player: Player) -> Result<()> {
        mes(cx, &["@red@You feel invisible hands starting to choke you..."])?;
        delay(cx, 3).await?;
        player.damage(cx, get_current_level(cx, Some(player), skill::hits(cx)?.id(cx)?)? / 2)?;
        Ok(())
    }
    pub async fn run_from_nazastarool(&self, cx: &Cx, player: Player, n: Npc) -> Result<()> {
        player.teleport(cx, 379, 3626)?;
        n.teleport(cx, 378, 3622)?;
        if n.get_id(cx)? == NpcId::NAZASTAROOL_ZOMBIE.id() {
            npcsay(
                cx,
                Some(player),
                Some(n),
                &["Leave then, and let Rashiliyia rest in peace!", "Do not return here or your life will be forfeit!"],
            )
            .await?;
        } else if n.get_id(cx)? == NpcId::NAZASTAROOL_SKELETON.id() {
            npcsay(
                cx,
                Some(player),
                Some(n),
                &["Leave now mortal, sweet Rashiliyia will rest!", "Your life will be forfeit if you return!"],
            )
            .await?;
        } else if n.get_id(cx)? == NpcId::NAZASTAROOL_GHOST.id() {
            npcsay(
                cx,
                Some(player),
                Some(n),
                &[
                    "Run infidel and never polute the tomb of Rashiliyia again!",
                    "A grisly death is what you will meet should you return.",
                ],
            )
            .await?;
        }
        n.remove(cx)?;
        Ok(())
    }
    // run away coords 379, 3626
    pub async fn spawn_and_move_away(&self, cx: &Cx, player: Player, npc_id: i32) -> Result<()> {
        let npc: Option<Npc> = addnpc(cx, player.get_world(cx)?, npc_id, 380, 3625, 60000 * 5)?;
        delay(cx, 2).await?;
        nn(&npc)?.teleport(cx, 381, 3625)?;
        if nn(&npc)?.get_id(cx)? == NpcId::NAZASTAROOL_ZOMBIE.id() {
            self.zombie_shout(cx, player, npc).await?;
        } else if nn(&npc)?.get_id(cx)? == NpcId::NAZASTAROOL_SKELETON.id() {
            self.skeleton_shout(cx, player, npc).await?;
        } else if nn(&npc)?.get_id(cx)? == NpcId::NAZASTAROOL_GHOST.id() {
            self.ghost_shout(cx, player, npc).await?;
        }
        nn(&npc)?.start_combat(cx, Some(player.into()))?;
        Ok(())
    }
    pub async fn zombie_shout(&self, cx: &Cx, player: Player, n: Option<Npc>) -> Result<()> {
        npcsay(cx, Some(player), n, &["Who dares disturb Rashiliyias' rest?", "I am Nazastarool!", "Prepare to die!"])
            .await?;
        Ok(())
    }
    pub async fn skeleton_shout(&self, cx: &Cx, player: Player, n: Option<Npc>) -> Result<()> {
        npcsay(cx, Some(player), n, &["Quake in fear, for I am reborn!", "Your death will be swift."]).await?;
        Ok(())
    }
    pub async fn ghost_shout(&self, cx: &Cx, player: Player, n: Option<Npc>) -> Result<()> {
        npcsay(cx, Some(player), n, &["Nazastarool returns with vengeance!", "Soon you will serve Rashiliyia!"])
            .await?;
        Ok(())
    }
}
impl EscapeNpcTrigger for ShiloVillageNazastarool {
    fn block_escape_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        return Ok(((n.get_id(cx)? == NpcId::NAZASTAROOL_ZOMBIE.id())
            || (n.get_id(cx)? == NpcId::NAZASTAROOL_SKELETON.id()))
            || (n.get_id(cx)? == NpcId::NAZASTAROOL_GHOST.id()));
    }
    fn on_escape_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if ((n.get_id(cx)? == NpcId::NAZASTAROOL_ZOMBIE.id())
                || (n.get_id(cx)? == NpcId::NAZASTAROOL_SKELETON.id()))
                || (n.get_id(cx)? == NpcId::NAZASTAROOL_GHOST.id())
            {
                self.run_from_nazastarool(cx, player, n).await?;
            }
            Ok(())
        })
    }
}
impl KillNpcTrigger for ShiloVillageNazastarool {
    fn block_kill_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        return Ok(((n.get_id(cx)? == NpcId::NAZASTAROOL_ZOMBIE.id())
            || (n.get_id(cx)? == NpcId::NAZASTAROOL_SKELETON.id()))
            || (n.get_id(cx)? == NpcId::NAZASTAROOL_GHOST.id()));
    }
    fn on_kill_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if n.get_id(cx)? == NpcId::NAZASTAROOL_ZOMBIE.id() {
                n.remove(cx)?;
                if !player.get_cache(cx)?.has_key(cx, Some("dolmen_zombie"))? {
                    player.get_cache(cx)?.store(cx, Some("dolmen_zombie"), true)?;
                }
                player.message(cx, Some("You defeat Nazastarool and the corpse falls to  "))?;
                delay(cx, 2).await?;
                player.message(cx, Some("the ground. The bones start to move again and   "))?;
                delay(cx, 2).await?;
                player.message(cx, Some("soon they reform into a grisly giant skeleton.  "))?;
                delay(cx, 2).await?;
                self.spawn_and_move_away(cx, player, NpcId::NAZASTAROOL_SKELETON.id()).await?;
            }
            if n.get_id(cx)? == NpcId::NAZASTAROOL_SKELETON.id() {
                n.remove(cx)?;
                if !player.get_cache(cx)?.has_key(cx, Some("dolmen_skeleton"))? {
                    player.get_cache(cx)?.store(cx, Some("dolmen_skeleton"), true)?;
                }
                player.message(cx, Some("You defeat the Nazastarool Skeleton as the corpse falls to "))?;
                delay(cx, 2).await?;
                player.message(cx, Some("the ground. An ethereal form starts taking shape above the "))?;
                delay(cx, 2).await?;
                player.message(cx, Some("bones and you soon face the vengeful ghost of Nazastarool "))?;
                delay(cx, 2).await?;
                self.spawn_and_move_away(cx, player, NpcId::NAZASTAROOL_GHOST.id()).await?;
            }
            if n.get_id(cx)? == NpcId::NAZASTAROOL_GHOST.id() {
                n.remove(cx)?;
                if !player.get_cache(cx)?.has_key(cx, Some("dolmen_ghost"))? {
                    player.get_cache(cx)?.store(cx, Some("dolmen_ghost"), true)?;
                }
                player.message(cx, Some("@yel@Nazastarool: May you perish in the fires of Zamoraks furnace!"))?;
                delay(cx, 2).await?;
                player.message(cx, Some("@yel@Nazastarool: May Rashiliyias Curse be upon you!"))?;
                delay(cx, 2).await?;
                player.message(cx, Some("You see something appear on the Dolmen"))?;
            }
            Ok(())
        })
    }
}
impl OpLocTrigger for ShiloVillageNazastarool {
    fn block_op_loc(&self, cx: &Cx, player: Player, obj: GameObject, command: String) -> Result<bool> {
        return Ok(obj.get_id(cx)? == ShiloVillageNazastarool::TOMB_DOLMEN_NAZASTAROOL);
    }
    fn on_op_loc<'a>(&'a self, cx: &'a Cx, player: Player, obj: GameObject, command: String) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if obj.get_id(cx)? == ShiloVillageNazastarool::TOMB_DOLMEN_NAZASTAROOL {
                if (player.get_cache(cx)?.has_key(cx, Some("dolmen_zombie"))?
                    && player.get_cache(cx)?.has_key(cx, Some("dolmen_skeleton"))?)
                    && player.get_cache(cx)?.has_key(cx, Some("dolmen_ghost"))?
                {
                    if !player
                        .get_carried_items(cx)?
                        .get_equipment(cx)?
                        .has_equipped(cx, ItemId::BEADS_OF_THE_DEAD.id())?
                    {
                        self.choke(cx, player).await?;
                    }
                    if player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::RASHILIYA_CORPSE.id(), Some(false))? {
                        player.message(cx, Some("You find nothing new on the Dolmen."))?;
                        return Ok(());
                    }
                    mes(cx, &["You search the Dolmen..."])?;
                    delay(cx, 3).await?;
                    mes(cx, &["and find the mumified remains of a human female corpse."])?;
                    delay(cx, 3).await?;
                    player.message(cx, Some("Do you want to take the corpse?"))?;
                    let menu: i32 = multi_player_strs(
                        cx,
                        player,
                        &["Yes, I'll take the remains.", "No, I'll leave them where they are."],
                    )
                    .await?;
                    if menu == 0 {
                        player.message(cx, Some("You carefully place the remains in your inventory."))?;
                        give(cx, Some(player), ItemId::RASHILIYA_CORPSE.id(), 1)?;
                        if !player.get_cache(cx)?.has_key(cx, Some("rashiliya_corpse"))? {
                            player.get_cache(cx)?.store(cx, Some("rashiliya_corpse"), true)?;
                        }
                    } else if menu == 1 {
                        player.message(cx, Some("You decide to leave the remains where they are."))?;
                    }
                    return Ok(());
                }
                if !player.get_carried_items(cx)?.get_equipment(cx)?.has_equipped(cx, ItemId::BEADS_OF_THE_DEAD.id())? {
                    self.choke(cx, player).await?;
                }
                player.message(cx, Some("You touch the Dolmen, and the ground starts to shake."))?;
                delay(cx, 2).await?;
                player.message(cx, Some("You hear an unearthly voice booming and "))?;
                delay(cx, 2).await?;
                player.message(cx, Some("you step away from the Dolmen in anticipation..."))?;
                delay(cx, 2).await?;
                player.teleport(cx, 380, 3625)?;
                if !player.get_carried_items(cx)?.get_equipment(cx)?.has_equipped(cx, ItemId::BEADS_OF_THE_DEAD.id())? {
                    self.choke(cx, player).await?;
                }
                if !player.get_cache(cx)?.has_key(cx, Some("dolmen_zombie"))? {
                    self.spawn_and_move_away(cx, player, NpcId::NAZASTAROOL_ZOMBIE.id()).await?;
                    return Ok(());
                }
                if !player.get_cache(cx)?.has_key(cx, Some("dolmen_skeleton"))? {
                    self.spawn_and_move_away(cx, player, NpcId::NAZASTAROOL_SKELETON.id()).await?;
                    return Ok(());
                }
                if !player.get_cache(cx)?.has_key(cx, Some("dolmen_ghost"))? {
                    self.spawn_and_move_away(cx, player, NpcId::NAZASTAROOL_GHOST.id()).await?;
                    return Ok(());
                }
            }
            Ok(())
        })
    }
}
impl SpellNpcTrigger for ShiloVillageNazastarool {
    fn block_spell_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        return Ok(((n.get_id(cx)? == NpcId::NAZASTAROOL_ZOMBIE.id())
            || (n.get_id(cx)? == NpcId::NAZASTAROOL_SKELETON.id()))
            || (n.get_id(cx)? == NpcId::NAZASTAROOL_GHOST.id()));
    }
    fn on_spell_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if ((n.get_id(cx)? == NpcId::NAZASTAROOL_ZOMBIE.id())
                || (n.get_id(cx)? == NpcId::NAZASTAROOL_SKELETON.id()))
                || (n.get_id(cx)? == NpcId::NAZASTAROOL_GHOST.id())
            {
                if !player.get_carried_items(cx)?.get_equipment(cx)?.has_equipped(cx, ItemId::BEADS_OF_THE_DEAD.id())? {
                    self.choke(cx, player).await?;
                }
                n.get_skills(cx)?.set_level(
                    cx,
                    skill::hits(cx)?.id(cx)?,
                    n.get_skills(cx)?.get_max_stat(cx, skill::hits(cx)?.id(cx)?)?,
                )?;
            }
            Ok(())
        })
    }
}
