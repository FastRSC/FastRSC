// Translated from fastrsc/content/plugins/custom/minigames/micetomeetyou/MiceQuestStates.java by tools/content-tools (RustPort); not edited by hand.

#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct MiceQuestStates {
    me: Weak<MiceQuestStates>,
}
impl MiceQuestStates {
    pub const COMPLETED: i32 = -1;
    pub const NOT_STARTED: i32 = 0;
    pub const TALKED_TO_HETTY: i32 = 1;
    pub const RECEIVED_EAK: i32 = 2;
    pub const NEED_ASH_TO_ENCHANT: i32 = 3;
    pub const EAK_CAN_TALK: i32 = 4;
    pub const AGREED_TO_BRING_BETTY_INGREDIENTS: i32 = 5;
    pub const GIVEN_BETTY_IMMORTAL_MOUSE_INGREDIENTS: i32 = 6;
    pub const EAK_IS_IMMORTAL: i32 = 7;
    pub const EAK_HAS_COMPLETED_RECON: i32 = 8;
    pub const EAK_HAS_TOLD_PLAYER_RECON_INFO: i32 = 9;
    pub const AGGIE_HAS_GIVEN_PIE: i32 = 10;
    pub const SCARED_DEATH_WITH_EAK: i32 = 11;
    pub const DEATH_CONSIDERS_PUMPKIN_PIE_SIDEGIG: i32 = 12;
    pub const UNLOCKED_DEATH_ISLAND: i32 = 13;
    pub fn new(cx: &Cx) -> Result<Rc<MiceQuestStates>> {
        Ok(Rc::new_cyclic(|me| MiceQuestStates { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<MiceQuestStates> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
}
