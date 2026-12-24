// Translated from fastrsc/content/plugins/authentic/skills/agility/AgilityUtils.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::skill;
use fastrsc_content_api::api::model::entity::player::player::Player;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct AgilityUtils {
    me: Weak<AgilityUtils>,
}
impl AgilityUtils {
    pub fn new(cx: &Cx) -> Result<Rc<AgilityUtils>> {
        Ok(Rc::new_cyclic(|me| AgilityUtils { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<AgilityUtils> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
    pub fn completed_obstacle(
        cx: &Cx,
        player: Option<Player>,
        id: i32,
        obstacles: Set<i32>,
        last_obstacle: i32,
        bonus: i32,
    ) -> Result<()> {
        if nn(&player)?.get_attribute_str::<Obj>(cx, "obstaclesDone")?.is_none() {
            if id == last_obstacle {
                nn(&player)?.set_attribute(cx, "obstaclesDone", Obj::from(Set::<i32>::hash()))?;
            } else {
                nn(&player)?.set_attribute(cx, "obstaclesDone", Obj::from(Set::from_vec(list![id,].to_vec())))?;
            }
        } else {
            let obstacles_done: Option<Set<i32>> =
                nn(&player)?.get_attribute::<Set<i32>>(cx, "obstaclesDone", Some(Set::hash()))?;
            if obstacles.contains(&id) {
                nn(&obstacles_done)?.add(id);
                nn(&player)?.set_attribute(cx, "obstaclesDone", Obj::from(obstacles_done.clone()))?;
            } else if (id == last_obstacle) && nn(&obstacles_done)?.contains_all(obstacles.to_vec()) {
                nn(&player)?.inc_exp(cx, skill::agility(cx)?.id(cx)?, bonus, true)?;
                nn(&player)?.set_attribute(cx, "obstaclesDone", Obj::from(Set::<i32>::hash()))?;
            }
        }
        Ok(())
    }
    pub fn has_done_obstacle(cx: &Cx, player: Player, id: i32, obstacles: Set<i32>) -> Result<bool> {
        return Ok(player.get_attribute_str::<Obj>(cx, "obstaclesDone")?.is_some()
            && nn(&player.get_attribute::<Set<i32>>(cx, "obstaclesDone", Some(Set::hash()))?)?.contains(&id));
    }
    // old method - where order matters
    pub fn set_next_obstacle(cx: &Cx, player: Player, id: i32, obstacle_order: Arr<i32>, bonus: i32) -> Result<()> {
        if player.get_attribute::<i32>(cx, "nextObstacle", Some(-1))? == Some((-1)) {
            if id == obstacle_order.get(0)? {
                player.set_attribute(cx, "nextObstacle", Obj::from(obstacle_order.get(1)?))?;
            } else {
                player.set_attribute(cx, "nextObstacle", Obj::from(obstacle_order.get(0)?))?;
            }
        } else {
            if nn(&player.get_attribute_str::<i32>(cx, "nextObstacle")?)? != id {
                player.set_attribute(cx, "nextObstacle", Obj::from(obstacle_order.get(0)?))?;
            } else {
                for i in 0..obstacle_order.len() {
                    if obstacle_order.get(i)? == id {
                        if i == (obstacle_order.len() - 1) {
                            player.inc_exp(cx, skill::agility(cx)?.id(cx)?, bonus, true)?;
                            player.set_attribute(cx, "nextObstacle", Obj::from(obstacle_order.get(0)?))?;
                            break;
                        }
                        player.set_attribute(cx, "nextObstacle", Obj::from(obstacle_order.get(i + 1)?))?;
                        break;
                    }
                }
            }
        }
        Ok(())
    }
}
