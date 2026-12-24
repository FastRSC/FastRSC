// Translated from fastrsc/content/plugins/authentic/minigames/kittencare/KittenMessageSolver.java by tools/content-tools (RustPort); not edited by hand.

use crate::plugins::authentic::minigames::kittencare::kitten_indicator::KittenIndicator;
use crate::plugins::authentic::minigames::kittencare::kitten_to_cat::KittenToCat;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct KittenMessageSolver {
    me: Weak<KittenMessageSolver>,
}
impl KittenMessageSolver {
    pub fn new(cx: &Cx) -> Result<Rc<KittenMessageSolver>> {
        Ok(Rc::new_cyclic(|me| KittenMessageSolver { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<KittenMessageSolver> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
    pub fn messages_combined(cx: &Cx, hunger_gauge: i32, loneliness_gauge: i32) -> Result<List<String>> {
        let messages: List<String> = List::new();
        let hunger_messages: List<String> = KittenMessageSolver::messages_hunger(cx, hunger_gauge)?;
        let loneliness_messages: List<String> = KittenMessageSolver::messages_loneliness(cx, loneliness_gauge)?;
        if hunger_gauge >= (4 * KittenToCat::BASE_FACTOR) {
            return Ok(hunger_messages.clone());
        } else if loneliness_gauge >= (4 * KittenToCat::BASE_FACTOR) {
            return Ok(loneliness_messages.clone());
        }
        messages.add(hunger_messages.get(0)?);
        for message in loneliness_messages.to_vec() {
            messages.add(message.clone());
        }
        for message in hunger_messages.sub_list(1, hunger_messages.size())?.to_vec() {
            messages.add(message.clone());
        }
        return Ok(messages.clone());
    }
    pub fn messages_hunger(cx: &Cx, hunger_gauge: i32) -> Result<List<String>> {
        let messages: List<String> = List::new();
        let hunger_enum: KittenIndicator = KittenMessageSolver::resolve_hunger(cx, hunger_gauge)?;
        if hunger_enum.get_signal(cx)?.is_some() {
            messages.add(nn(&hunger_enum.get_signal(cx)?)?);
        }
        if hunger_enum.get_interpretation(cx)?.is_some() {
            messages.add_all(&nn(&hunger_enum.get_interpretation(cx)?)?.as_list());
        }
        return Ok(messages.clone());
    }
    pub fn messages_loneliness(cx: &Cx, loneliness_gauge: i32) -> Result<List<String>> {
        let messages: List<String> = List::new();
        let loneliness_enum: KittenIndicator = KittenMessageSolver::resolve_loneliness(cx, loneliness_gauge)?;
        if loneliness_enum.get_signal(cx)?.is_some() {
            messages.add(nn(&loneliness_enum.get_signal(cx)?)?);
        }
        if loneliness_enum.get_interpretation(cx)?.is_some() {
            messages.add_all(&nn(&loneliness_enum.get_interpretation(cx)?)?.as_list());
        }
        return Ok(messages.clone());
    }
    pub fn resolve_loneliness(cx: &Cx, loneliness_gauge: i32) -> Result<KittenIndicator> {
        let mut loneliness_enum: KittenIndicator;
        if loneliness_gauge < KittenToCat::BASE_FACTOR {
            loneliness_enum = KittenIndicator::KITTEN_NONE;
        } else if loneliness_gauge < (2 * KittenToCat::BASE_FACTOR) {
            loneliness_enum = KittenIndicator::KITTEN_LONELINESS_1;
        } else if loneliness_gauge < (3 * KittenToCat::BASE_FACTOR) {
            loneliness_enum = KittenIndicator::KITTEN_LONELINESS_2;
        } else if loneliness_gauge < (4 * KittenToCat::BASE_FACTOR) {
            loneliness_enum = KittenIndicator::KITTEN_LONELINESS_3;
        } else {
            loneliness_enum = KittenIndicator::KITTEN_LONELINESS_4;
        }
        return Ok(loneliness_enum);
    }
    pub fn resolve_hunger(cx: &Cx, hunger_gauge: i32) -> Result<KittenIndicator> {
        let mut hunger_enum: KittenIndicator;
        if hunger_gauge < KittenToCat::BASE_FACTOR {
            hunger_enum = KittenIndicator::KITTEN_NONE;
        } else if hunger_gauge < (2 * KittenToCat::BASE_FACTOR) {
            hunger_enum = KittenIndicator::KITTEN_HUNGER_1;
        } else if hunger_gauge < (3 * KittenToCat::BASE_FACTOR) {
            hunger_enum = KittenIndicator::KITTEN_HUNGER_2;
        } else if hunger_gauge < (4 * KittenToCat::BASE_FACTOR) {
            hunger_enum = KittenIndicator::KITTEN_HUNGER_3;
        } else {
            hunger_enum = KittenIndicator::KITTEN_HUNGER_4;
        }
        return Ok(hunger_enum);
    }
}
