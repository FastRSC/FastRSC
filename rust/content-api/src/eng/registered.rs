//! What the plugins register with the world as they load (PluginHandler.java:82-114): the quests, the minigames
//! and the shops, each list in the order its plugins loaded (`World.quests`, `World.minigames`, `World.shops`).

// What the facade's bodies not yet written name is kept with what those written do.
#![allow(dead_code)]

use crate::api::constants::quests;
use crate::api::model::entity::player::player::Player;
use crate::api::model::shop::Shop;
use crate::api::plugins::mini_game_interface::MiniGameInterface;
use crate::api::plugins::quest_interface::QuestInterface;
use crate::cx::Cx;
use crate::eng::api::model::entity::player::player::player_get_quest_stage;
use crate::eng::{engine, handles, objects, world};
use crate::fault::{Fault, Result, Throwable};
use fastrsc_server::login::world_entry;
use fastrsc_server::persist::game_log_row::Table;
use fastrsc_server::player::experience;
use std::cell::RefCell;
use std::rc::Rc;

#[derive(Default)]
pub struct Registered {
    quests: RefCell<Vec<Rc<dyn QuestInterface>>>,
    mini_games: RefCell<Vec<Rc<dyn MiniGameInterface>>>,
    shops: RefCell<Vec<Shop>>,
}

impl Registered {
    /// `World.getQuests` (World.java:377-379).
    pub fn quests(&self) -> Vec<Rc<dyn QuestInterface>> {
        self.quests.borrow().clone()
    }

    /// `World.getMiniGames` (World.java:381-383).
    pub fn mini_games(&self) -> Vec<Rc<dyn MiniGameInterface>> {
        self.mini_games.borrow().clone()
    }

    /// `World.getShops` (World.java:385-387).
    pub fn shops(&self) -> Vec<Shop> {
        self.shops.borrow().clone()
    }
}

fn illegal(message: &str) -> Fault {
    Fault::with(Throwable::IllegalArgumentException, message)
}

/// `World.getQuest` (World.java:352-359).
pub(crate) fn quest(cx: &Cx, id: i32) -> Result<Rc<dyn QuestInterface>> {
    for quest in cx.content().registered.quests() {
        if quest.get_quest_id(cx)? == id {
            return Ok(quest);
        }
    }
    Err(illegal("No quest found"))
}

/// `World.getMiniGame` (World.java:368-375).
pub(crate) fn mini_game(cx: &Cx, id: i32) -> Result<Rc<dyn MiniGameInterface>> {
    for mini_game in cx.content().registered.mini_games() {
        if mini_game.get_mini_game_id(cx)? == id {
            return Ok(mini_game);
        }
    }
    Err(illegal("No mini-game found"))
}

/// `World.registerQuest` (World.java:701-718): custom quests only on a world that wants them.
pub(crate) fn register_quest(cx: &Cx, quest: Rc<dyn QuestInterface>) -> Result<()> {
    match quest.get_quest_name(cx)? {
        None => return Err(illegal("Quest name cannot be null")),
        // `String.length`, in UTF-16 units.
        Some(name) if name.encode_utf16().count() > 40 => {
            return Err(illegal("Quest name cannot be longer then 40 characters"));
        }
        Some(_) => {}
    }
    for q in cx.content().registered.quests() {
        if q.get_quest_id(cx)? == quest.get_quest_id(cx)? {
            return Err(illegal("Quest ID must be unique"));
        }
    }
    if !world(cx, |w| w.config.custom.want_custom_quests) && quest.get_quest_id(cx)? > quests::LEGENDS_QUEST {
        return Ok(());
    }
    crate::regions::escaped();
    cx.content().registered.quests.borrow_mut().push(quest);
    Ok(())
}

/// `World.registerMiniGame` (World.java:720-732).
pub(crate) fn register_mini_game(cx: &Cx, mini_game: Rc<dyn MiniGameInterface>) -> Result<()> {
    match mini_game.get_mini_game_name(cx)? {
        None => return Err(illegal("Minigame name cannot be null")),
        Some(name) if name.encode_utf16().count() > 40 => {
            return Err(illegal("Minigame name cannot be longer then 40 characters"));
        }
        Some(_) => {}
    }
    for m in cx.content().registered.mini_games() {
        if m.get_mini_game_id(cx)? == mini_game.get_mini_game_id(cx)? {
            return Err(illegal("MiniGame ID must be unique"));
        }
    }
    crate::regions::escaped();
    cx.content().registered.mini_games.borrow_mut().push(mini_game);
    Ok(())
}

/// A shop plugin's shop as the plugins load (PluginHandler.java:107-114): into the world's list, the engine's with
/// its restock.
pub(crate) fn register_shop(cx: &Cx, shop: Shop) -> Result<()> {
    let o = objects::shop(cx, shop)?;
    crate::regions::escaped();
    cx.content().registered.shops.borrow_mut().push(shop);
    // The engine's list owns each shop once: one listed twice would be in it twice, restocked twice.
    let at = match (o.at.get(), o.pending.borrow_mut().take()) {
        (None, Some(engine_shop)) => world(cx, |w| w.register_shop(engine_shop)),
        _ => return Err(Fault::not_built("a shop registered twice")),
    };
    o.at.set(Some(at));
    Ok(())
}

/// `Player.sendQuestComplete` (Player.java:2770-2782): the quest's reward, its stage done, the stats, the live
/// feed's row.
pub(crate) async fn send_quest_complete(cx: &Cx, player: Player, quest_id: i32) -> Result<()> {
    let p = handles::player_id(player)?;
    if world(cx, |w| w.config.custom.want_openpk_points) {
        return Ok(());
    }
    if player_get_quest_stage(cx, player, quest_id)? != -1 {
        quest(cx, quest_id)?.handle_reward(cx, player).await?;
        // Player.updateQuestStage (Player.java:2851-2857), then ActionSender.sendStats.
        engine(cx, |w| {
            w.player_mut(p).set_quest_stage(quest_id, -1)?;
            world_entry::send_quest_info(w, p, quest_id, -1)?;
            experience::send_stats(w, p)
        })?;
        let name = quest(cx, quest_id)?.get_quest_name(cx)?.unwrap_or_else(|| "null".to_string());
        world(cx, |w| {
            let username = w.player_name(p);
            let points = w.player(p).quest_points;
            let line = format!("has completed the {name} quest and now has {points} quest points!");
            w.game_log(Table::LiveFeeds, Some(p), None, &[&username, &line]);
        });
    }
    Ok(())
}

/// `Player.sendMiniGameComplete` (Player.java:2784-2789): the minigame's reward, then its live-feed row. The reward
/// runs with no script: none waits, reads the context or draws.
pub(crate) fn send_mini_game_complete(cx: &Cx, player: Player, id: i32, message: Option<String>) -> Result<()> {
    let p = handles::player_id(player)?;
    mini_game(cx, id)?.handle_reward(&cx.detached(), player)?;
    let name = mini_game(cx, id)?.get_mini_game_name(cx)?.unwrap_or_else(|| "null".to_string());
    world(cx, |w| {
        let username = w.player_name(p);
        let line = format!("has completed the {name} minigame! {}", message.unwrap_or_default());
        w.game_log(Table::LiveFeeds, Some(p), None, &[&username, &line]);
    });
    Ok(())
}
