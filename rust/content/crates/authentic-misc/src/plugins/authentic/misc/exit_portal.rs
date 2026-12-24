// Translated from fastrsc/content/plugins/authentic/misc/ExitPortal.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::model::entity::game_object::GameObject;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::model::point::Point;
use fastrsc_content_api::api::plugins::triggers::op_loc_trigger::OpLocTrigger;
use fastrsc_content_api::api::util::rsc::data_conversions;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct ExitPortal {
    me: Weak<ExitPortal>,
    pub level1_portals: Field<Option<List<Point>>>,
    pub level2_portals: Field<Option<List<Point>>>,
    pub level3_portals: Field<Option<List<Point>>>,
}
impl ExitPortal {
    pub fn new(cx: &Cx) -> Result<Rc<ExitPortal>> {
        #[allow(unused_mut)]
        let mut this_level1_portals: Option<List<Point>> = None;
        #[allow(unused_mut)]
        let mut this_level2_portals: Option<List<Point>> = None;
        #[allow(unused_mut)]
        let mut this_level3_portals: Option<List<Point>> = None;
        {
            this_level1_portals = Some(List::new());
            this_level2_portals = Some(List::new());
            this_level3_portals = Some(List::new());
            nn(&this_level1_portals.clone())?.add(Point::new(cx, 825, 67)?);
            nn(&this_level1_portals.clone())?.add(Point::new(cx, 836, 76)?);
            nn(&this_level1_portals.clone())?.add(Point::new(cx, 843, 79)?);
            nn(&this_level1_portals.clone())?.add(Point::new(cx, 849, 83)?);
            nn(&this_level1_portals.clone())?.add(Point::new(cx, 859, 79)?);
            nn(&this_level2_portals.clone())?.add_all(&nn(&this_level1_portals)?);
            nn(&this_level2_portals.clone())?.add(Point::new(cx, 835, 71)?);
            nn(&this_level2_portals.clone())?.add(Point::new(cx, 839, 75)?);
            nn(&this_level2_portals.clone())?.add(Point::new(cx, 851, 60)?);
            nn(&this_level3_portals.clone())?.add_all(&nn(&this_level2_portals)?);
            nn(&this_level3_portals.clone())?.add(Point::new(cx, 842, 55)?);
            nn(&this_level3_portals.clone())?.add(Point::new(cx, 830, 57)?);
            nn(&this_level3_portals.clone())?.add(Point::new(cx, 829, 64)?);
            nn(&this_level3_portals.clone())?.add(Point::new(cx, 823, 51)?);
        }
        Ok(Rc::new_cyclic(|me| ExitPortal {
            me: me.clone(),
            level1_portals: Field::new(this_level1_portals),
            level2_portals: Field::new(this_level2_portals),
            level3_portals: Field::new(this_level3_portals),
        }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<ExitPortal> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
    pub fn init_portals(&self, cx: &Cx) -> Result<()> {
        self.level1_portals.set(Some(List::new()));
        self.level2_portals.set(Some(List::new()));
        self.level3_portals.set(Some(List::new()));
        nn(&self.level1_portals.get())?.add(Point::new(cx, 825, 67)?);
        nn(&self.level1_portals.get())?.add(Point::new(cx, 836, 76)?);
        nn(&self.level1_portals.get())?.add(Point::new(cx, 843, 79)?);
        nn(&self.level1_portals.get())?.add(Point::new(cx, 849, 83)?);
        nn(&self.level1_portals.get())?.add(Point::new(cx, 859, 79)?);
        nn(&self.level2_portals.get())?.add_all(&nn(&self.level1_portals.get())?);
        nn(&self.level2_portals.get())?.add(Point::new(cx, 835, 71)?);
        nn(&self.level2_portals.get())?.add(Point::new(cx, 839, 75)?);
        nn(&self.level2_portals.get())?.add(Point::new(cx, 851, 60)?);
        nn(&self.level3_portals.get())?.add_all(&nn(&self.level2_portals.get())?);
        nn(&self.level3_portals.get())?.add(Point::new(cx, 842, 55)?);
        nn(&self.level3_portals.get())?.add(Point::new(cx, 830, 57)?);
        nn(&self.level3_portals.get())?.add(Point::new(cx, 829, 64)?);
        nn(&self.level3_portals.get())?.add(Point::new(cx, 823, 51)?);
        Ok(())
    }
}
impl OpLocTrigger for ExitPortal {
    fn block_op_loc(&self, cx: &Cx, player: Player, obj: GameObject, command: String) -> Result<bool> {
        return Ok(fastrsc_java::string::equals_ignore_case(
            &nn(&nn(&obj.get_game_object_def(cx)?)?.get_object_model(cx)?)?,
            "portal",
        ));
    }
    fn on_op_loc<'a>(&'a self, cx: &'a Cx, player: Player, obj: GameObject, command: String) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if fastrsc_java::string::equals_ignore_case(&command, "exit") {
                match obj.get_id(cx)? {
                    1214 => {
                        //air altar
                        player.teleport_i32_i32_bool(cx, 305, 594, false)?;
                    }
                    1215 => {
                        //mind altar
                        player.teleport_i32_i32_bool(cx, 298, 441, false)?;
                    }
                    1216 => {
                        //water altar
                        player.teleport_i32_i32_bool(cx, 148, 683, false)?;
                    }
                    1217 => {
                        //earth altar
                        player.teleport_i32_i32_bool(cx, 63, 467, false)?;
                    }
                    1218 => {
                        //fire altar
                        player.teleport_i32_i32_bool(cx, 53, 634, false)?;
                    }
                    1219 => {
                        //body altar
                        player.teleport_i32_i32_bool(cx, 260, 502, false)?;
                    }
                    1220 => {
                        //cosmic altar
                        player.teleport_i32_i32_bool(cx, 104, 3566, false)?;
                    }
                    1221 => {
                        //chaos altar
                        player.teleport_i32_i32_bool(cx, 236, 376, false)?;
                    }
                    1222 => {
                        //nature altar
                        player.teleport_i32_i32_bool(cx, 393, 803, false)?;
                    }
                    1223 => {
                        //law altar
                        player.teleport_i32_i32_bool(cx, 410, 537, false)?;
                    }
                    1224 => {
                        //death altar
                        player.teleport_i32_i32_bool(cx, 0, 0, false)?;
                    }
                    1225 => {
                        //blood altar
                        player.teleport_i32_i32_bool(cx, 0, 0, false)?;
                    }
                    1226 => {
                        //rune stone mine
                        if player.get_cache(cx)?.has_key(cx, Some("essence_entrance"))? {
                            if player.get_cache(cx)?.get_int(cx, "essence_entrance")? == 0 {
                                player.teleport_i32_i32_bool(cx, 101, 523, false)?;
                            } else {
                                player.teleport_i32_i32_bool(cx, 222, 3517, false)?;
                            }
                            player.get_cache(cx)?.remove(cx, Some("essence_entrance"))?;
                        } else {
                            //shouldn't happen unless a gm teleports to essence
                            player.teleport_i32_i32_bool(cx, 101, 523, false)?;
                        }
                    }
                    _ => {}
                }
            } else if fastrsc_java::string::equals_ignore_case(&command, "take") {
                let mut rand: i32 = 0;
                match obj.get_id(cx)? {
                    1228 => {
                        //chaos altar maze begin
                        player.teleport_i32_i32_bool(cx, 835, 71, false)?;
                    }
                    1229 => {
                        //chaos altar maze begin
                        player.teleport_i32_i32_bool(cx, 825, 76, false)?;
                    }
                    1230 => {
                        //chaos altar maze begin
                        player.teleport_i32_i32_bool(cx, 842, 55, false)?;
                    }
                    1231 => {
                        //chaos altar maze begin
                        player.teleport_i32_i32_bool(cx, 819, 51, false)?;
                    }
                    1232 => {
                        //chaos altar maze begin
                        player.teleport_i32_i32_bool(cx, 859, 51, false)?;
                    }
                    1233 => {
                        //level1 random wrong portal
                        rand = data_conversions::random(cx, 1, nn(&self.level1_portals.get())?.size())? - 1;
                        player.teleport(
                            cx,
                            nn(&self.level1_portals.get())?.get(rand)?.get_x(cx)?,
                            nn(&self.level1_portals.get())?.get(rand)?.get_y(cx)?,
                        )?;
                    }
                    1234 => {
                        //level2 random wrong portal
                        rand = data_conversions::random(cx, 1, nn(&self.level2_portals.get())?.size())? - 1;
                        player.teleport(
                            cx,
                            nn(&self.level2_portals.get())?.get(rand)?.get_x(cx)?,
                            nn(&self.level2_portals.get())?.get(rand)?.get_y(cx)?,
                        )?;
                    }
                    1235 => {
                        //level3 random wrong portal
                        rand = data_conversions::random(cx, 1, nn(&self.level3_portals.get())?.size())? - 1;
                        player.teleport(
                            cx,
                            nn(&self.level3_portals.get())?.get(rand)?.get_x(cx)?,
                            nn(&self.level3_portals.get())?.get(rand)?.get_y(cx)?,
                        )?;
                    }
                    1236 => {}
                    _ => {} //exit portal at the altar
                }
            }
            Ok(())
        })
    }
}
