// Translated from fastrsc/content/plugins/authentic/minigames/gnomeball/GnomeField.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::model::point::Point;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

/// The static fields of `GnomeField` that are no constants, one set per world.
pub struct GnomeFieldStatics {
    pub instance: Field<Option<Rc<GnomeField>>>,
}
impl Statics for GnomeFieldStatics {
    fn init(cx: &Cx) -> Result<Self> {
        #[allow(unused_mut)]
        let mut st_instance: Option<Rc<GnomeField>> = None;
        Ok(GnomeFieldStatics { instance: Field::new(st_instance) })
    }
}
pub struct GnomeField {
    me: Weak<GnomeField>,
    pub gnome_goal: Field<Point>,
    pub low_field: Field<Point>,
}
impl GnomeField {
    pub fn new(cx: &Cx) -> Result<Rc<GnomeField>> {
        #[allow(unused_mut)]
        let mut this_gnome_goal: Point = Point::new(cx, 729, 450)?;
        #[allow(unused_mut)]
        let mut this_low_field: Point = Point::new(cx, 742, 450)?;
        Ok(Rc::new_cyclic(|me| GnomeField {
            me: me.clone(),
            gnome_goal: Field::new(this_gnome_goal),
            low_field: Field::new(this_low_field),
        }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<GnomeField> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
    pub fn get_instance(cx: &Cx) -> Result<Option<Rc<GnomeField>>> {
        if cx.statics::<GnomeFieldStatics>()?.instance.get().is_none() {
            cx.statics::<GnomeFieldStatics>()?.instance.set(Some(GnomeField::new(cx)?));
        }
        return Ok(cx.statics::<GnomeFieldStatics>()?.instance.get());
    }
    //since the field is odd, takes into account unwalkable pos to simplify when possible
    pub fn resolve_position_to_zone(&self, cx: &Cx, player: Player) -> Result<Zone> {
        let distance_x_to_goal: i32 = player.get_x(cx)? - self.gnome_goal.get().get_x(cx)?;
        let distance_y_to_goal: i32 = player.get_y(cx)? - self.gnome_goal.get().get_y(cx)?;
        let skewed_ydist_to_goal: f64 = (distance_y_to_goal as f64) + 0.5;
        //the central Y-ref of low field is the same as the gnome goal
        //so additionally only the x distance to low field is calculated
        let distance_x_to_low_field: i32 = player.get_x(cx)? - self.low_field.get().get_x(cx)?;
        //zone of 2XP (inner)
        if ((distance_y_to_goal.wrapping_abs() <= 2) && (distance_x_to_goal >= 0)) && (distance_x_to_goal <= 2) {
            return Ok(Zone::ZONE_2XP_INNER);
        } else {
            //zone of 2XP (outer)
            if ((skewed_ydist_to_goal.abs() < 4.0) && (distance_x_to_goal >= 5)) && (distance_x_to_goal <= 8) {
                return Ok(Zone::ZONE_2XP_OUTER);
            } else {
                //zone of 1XP (intercepts of zone 2 checked before)
                //so these checks are safe now
                //(inner)
                if ((skewed_ydist_to_goal.abs() < 6.0) && (distance_x_to_goal >= 1)) && (distance_x_to_goal <= 4) {
                    return Ok(Zone::ZONE_1XP_INNER);
                } else {
                    //(outer)
                    if ((skewed_ydist_to_goal.abs() < 6.0) && (distance_x_to_goal >= 9)) && (distance_x_to_goal <= 12) {
                        return Ok(Zone::ZONE_1XP_OUTER);
                    } else {
                        //zone of passing the ball
                        //pyramid-like from low field
                        if (((player.get_x(cx)? == self.low_field.get().get_x(cx)?) && (distance_y_to_goal >= (-5)))
                            && (distance_y_to_goal <= (-1)))
                            || ((player.get_x(cx)? > self.low_field.get().get_x(cx)?)
                                && (self.discrete_distance(
                                    cx,
                                    Point::new(
                                        cx,
                                        self.low_field.get().get_x(cx)? + 1,
                                        self.low_field.get().get_y(cx)?,
                                    )?,
                                    Point::new(cx, player.get_x(cx)?, player.get_y(cx)?)?,
                                    true,
                                    true,
                                )? <= 3))
                        {
                            return Ok(Zone::ZONE_PASS);
                        } else {
                            //zone of no pass (intercepts of zone of passes checked earlier)
                            if (((skewed_ydist_to_goal.abs() < 6.0) && (distance_x_to_low_field >= 1))
                                && (distance_x_to_low_field <= 5))
                                || ((distance_x_to_low_field == 6) && (skewed_ydist_to_goal.abs() < 5.0))
                            {
                                return Ok(Zone::ZONE_NO_PASS);
                            } else {
                                //no visibility zone
                                if (((((player.get_x(cx)? == self.low_field.get().get_x(cx)?)
                                    && (distance_y_to_goal >= 0))
                                    && (distance_y_to_goal <= 4))
                                    || (((distance_x_to_low_field >= (-2)) && (distance_x_to_low_field <= (-1)))
                                        && ((skewed_ydist_to_goal.abs() as i32) == 6)))
                                    || (((skewed_ydist_to_goal.abs() < 5.0) && (distance_x_to_goal >= (-1)))
                                        && (distance_x_to_low_field <= 0)))
                                    || ((distance_x_to_low_field == 2) && (skewed_ydist_to_goal.abs() < 4.0))
                                {
                                    return Ok(Zone::ZONE_NOT_VISIBLE);
                                } else {
                                    //outside but throwable
                                    if ((player.get_x(cx)? >= 720) && (player.get_x(cx)? <= 743))
                                        && ((player.get_y(cx)? >= 440) && (player.get_y(cx)? <= 463))
                                    {
                                        return Ok(Zone::ZONE_OUTSIDE_THROWABLE);
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
        //outside but non-throwable (kept by player)
        return Ok(Zone::ZONE_OUTSIDE_KEEP);
    }
    pub fn discrete_distance(&self, cx: &Cx, base: Point, point: Point, skew_x: bool, skew_y: bool) -> Result<i32> {
        let offset_x: f64 = if skew_x { 0.5 } else { 0.0 };
        let offset_y: f64 = if skew_y { 0.5 } else { 0.0 };
        let distance_x: i32 = (((point.get_x(cx)? - base.get_x(cx)?) as f64) + offset_x).abs() as i32; //skew to right
        let distance_y: i32 = (((point.get_y(cx)? - base.get_y(cx)?) as f64) + offset_y).abs() as i32; //skew to up
        return Ok(distance_x + distance_y);
    }
}
//see gnome field map
java_enum!(Zone {
    ZONE_1XP_INNER,
    ZONE_1XP_OUTER,
    ZONE_2XP_INNER,
    ZONE_2XP_OUTER,
    ZONE_PASS,
    ZONE_NO_PASS,
    ZONE_NOT_VISIBLE,
    ZONE_OUTSIDE_THROWABLE,
    ZONE_OUTSIDE_KEEP
});
impl Zone {}
