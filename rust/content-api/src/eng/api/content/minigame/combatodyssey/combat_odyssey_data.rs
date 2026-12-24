//! `CombatOdysseyData` (content/minigame/combatodyssey/CombatOdysseyData.java): the odyssey's tiers, read once a world
//! with the odyssey asks for them (World.java:564-572).

use super::task::TaskObj;
use super::tier::TierObj;
use crate::api::content::minigame::combatodyssey::combat_odyssey_data::CombatOdysseyData;
use crate::api::content::minigame::combatodyssey::task::Task;
use crate::api::content::minigame::combatodyssey::tier::Tier;
use crate::cx::{Cx, Statics};
use crate::eng::handles::{self, Tag};
use crate::eng::world;
use crate::fault::Result;
use crate::handle::HandleType;
use crate::lang::{Arr, List};
use fastrsc_world::org_json::{JSONException, JSONObject};

/// The data's tiers, a heap object of a world with the odyssey; a world without it has the world's part, which
/// holds none.
pub(crate) struct DataObj {
    tiers: List<Tier>,
}

/// `World.combatOdysseyData`: made at the first `getCombatOdyssey` of a world with the odyssey, then kept.
struct Loaded(CombatOdysseyData);

impl Statics for Loaded {
    fn init(cx: &Cx) -> Result<Loaded> {
        let tiers = List::new();
        if let Err(e) = load(cx, &tiers) {
            // CombatOdysseyData.java:89-91: logged, the tiers read so far kept.
            world(cx, |w| w.log(&format!("CombatOdysseyData: {e}")));
        }
        Ok(Loaded(cx.content().heap.alloc(DataObj { tiers })))
    }
}

/// `World.getCombatOdyssey` of a world with the odyssey.
pub(crate) fn loaded(cx: &Cx) -> Result<CombatOdysseyData> {
    Ok(cx.statics::<Loaded>()?.0)
}

/// `load` (CombatOdysseyData.java:29-95): the first top-level array's tiers, each task numbered from 0 within its tier;
/// an `IOException` or a `RuntimeException` ends it.
fn load(cx: &Cx, tiers: &List<Tier>) -> std::result::Result<(), String> {
    let text = world(cx, |w| w.image.combat_odyssey.clone()).map_err(|e| format!("java.io.IOException: {e}"))?;
    let json = |e: JSONException| e.to_string();
    let object = JSONObject::parse(&text).map_err(json)?;
    // JSONObject.getNames(object)[0]: null for an empty object, whose index throws.
    let names = object.get_names().ok_or("java.lang.NullPointerException")?;
    let tier_array = object.get_json_array(names[0]).map_err(json)?;
    for i in 0..tier_array.length() {
        let tier = tier_array.get_json_object(i).map_err(json)?;
        // tierId: read, as its absence throws, and not kept.
        tier.get_int("tierId").map_err(json)?;
        let tier_master_id = tier.get_int("tierMasterId").map_err(json)?;
        let rewards = tier.get_json_array("rewards").map_err(json)?;
        let reward_list = List::new();
        for j in 0..rewards.length() {
            let reward = rewards.get_json_object(j).map_err(json)?;
            reward_list.add((reward.get_int("itemId").map_err(json)?, reward.get_int("amount").map_err(json)?));
        }
        let tasks = tier.get_json_array("tasks").map_err(json)?;
        let co_tasks = List::new();
        for j in 0..tasks.length() {
            let task = tasks.get_json_object(j).map_err(json)?;
            let description = task.get_string("description").map_err(json)?.to_string();
            let npc_ids = task.get_json_array("npcIds").map_err(json)?;
            let mut npc_id_array = Vec::with_capacity(npc_ids.length());
            for k in 0..npc_ids.length() {
                npc_id_array.push(npc_ids.get_int(k).map_err(json)?);
            }
            let kills = task.get_int("kills").map_err(json)?;
            let monster_info_dialog = task.get_json_array("monsterInfoDialog").map_err(json)?;
            let mut dialog = Vec::with_capacity(monster_info_dialog.length());
            for k in 0..monster_info_dialog.length() {
                dialog.push(Some(monster_info_dialog.get_string(k).map_err(json)?.to_string()));
            }
            let made: Task = cx.content().heap.alloc(TaskObj {
                task_id: j as i32,
                description,
                npc_ids: Arr::from_vec(npc_id_array),
                kills,
                monster_info_dialog: Arr::from_vec(dialog),
            });
            co_tasks.add(made);
        }
        let co_tier: Tier = cx.content().heap.alloc(TierObj { tasks: co_tasks, tier_master_id, rewards: reward_list });
        tiers.add(co_tier);
    }
    Ok(())
}

/// `getTier` (CombatOdysseyData.java:101-107): none past the tiers; a world without the odyssey has none.
pub fn combat_odyssey_data_get_tier(cx: &Cx, this: CombatOdysseyData, tier: i32) -> Result<Option<Tier>> {
    if handles::is(this.handle(), Tag::CombatOdyssey) {
        return Ok(None);
    }
    let data = cx.content().heap.get::<DataObj>(this.handle())?;
    Ok(if (0..data.tiers.size()).contains(&tier) { Some(data.tiers.get(tier)?) } else { None })
}
