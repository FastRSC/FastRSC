// Translated from fastrsc/content/plugins/authentic/minigames/kittencare/KittenState.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::model::entity::player::player::Player;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct KittenState {
    me: Weak<KittenState>,
    pub events: Field<i32>,
    pub hunger: Field<i32>,
    pub loneliness: Field<i32>,
}
impl KittenState {
    pub fn new(cx: &Cx) -> Result<Rc<KittenState>> {
        Self::new_i32_i32_i32(cx, 0, 0, 0)
    }
    pub fn new_i32_i32_i32(cx: &Cx, events: i32, hunger: i32, loneliness: i32) -> Result<Rc<KittenState>> {
        #[allow(unused_mut)]
        let mut this_events: i32 = 0;
        #[allow(unused_mut)]
        let mut this_hunger: i32 = 0;
        #[allow(unused_mut)]
        let mut this_loneliness: i32 = 0;
        this_events = events;
        this_hunger = hunger;
        this_loneliness = loneliness;
        Ok(Rc::new_cyclic(|me| KittenState {
            me: me.clone(),
            events: Field::new(this_events),
            hunger: Field::new(this_hunger),
            loneliness: Field::new(this_loneliness),
        }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<KittenState> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
    pub fn get_events(&self, cx: &Cx) -> Result<i32> {
        return Ok(self.events.get());
    }
    pub fn set_events(&self, cx: &Cx, events: i32) -> Result<()> {
        self.events.set(events);
        Ok(())
    }
    pub fn get_hunger(&self, cx: &Cx) -> Result<i32> {
        return Ok(self.hunger.get());
    }
    pub fn set_hunger(&self, cx: &Cx, hunger: i32) -> Result<()> {
        self.hunger.set(hunger);
        Ok(())
    }
    pub fn get_loneliness(&self, cx: &Cx) -> Result<i32> {
        return Ok(self.loneliness.get());
    }
    pub fn set_loneliness(&self, cx: &Cx, loneliness: i32) -> Result<()> {
        self.loneliness.set(loneliness);
        Ok(())
    }
    pub fn load_state(&self, cx: &Cx, player: Player) -> Result<()> {
        if (player.get_attribute::<i32>(cx, "kitten_events", Some(-1))? == Some((-1)))
            && player.get_cache(cx)?.has_key(cx, Some("kitten_events"))?
        {
            self.events.set(player.get_cache(cx)?.get_int(cx, "kitten_events")?);
        } else {
            self.events.set(nn(&player.get_attribute::<i32>(cx, "kitten_events", Some(0))?)?);
        }
        if (player.get_attribute::<i32>(cx, "kitten_hunger", Some(-1))? == Some((-1)))
            && player.get_cache(cx)?.has_key(cx, Some("kitten_hunger"))?
        {
            self.hunger.set(player.get_cache(cx)?.get_int(cx, "kitten_hunger")?);
        } else {
            self.hunger.set(nn(&player.get_attribute::<i32>(cx, "kitten_hunger", Some(0))?)?);
        }
        if (player.get_attribute::<i32>(cx, "kitten_loneliness", Some(-1))? == Some((-1)))
            && player.get_cache(cx)?.has_key(cx, Some("kitten_loneliness"))?
        {
            self.loneliness.set(player.get_cache(cx)?.get_int(cx, "kitten_loneliness")?);
        } else {
            self.loneliness.set(nn(&player.get_attribute::<i32>(cx, "kitten_loneliness", Some(0))?)?);
        }
        Ok(())
    }
    pub fn save_state(&self, cx: &Cx, player: Player) -> Result<()> {
        player.set_attribute(cx, "kitten_events", Obj::from(self.events.get()))?;
        player.set_attribute(cx, "kitten_hunger", Obj::from(self.hunger.get()))?;
        player.set_attribute(cx, "kitten_loneliness", Obj::from(self.loneliness.get()))?;
        Ok(())
    }
}
