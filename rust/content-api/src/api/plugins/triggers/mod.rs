// Written by tools/content-tools (RustPort); not edited by hand.
pub mod attack_npc_trigger;
pub mod attack_player_trigger;
pub mod cat_growth_trigger;
pub mod command_trigger;
pub mod drop_obj_trigger;
pub mod escape_npc_trigger;
pub mod kill_npc_trigger;
pub mod op_bound_trigger;
pub mod op_inv_trigger;
pub mod op_loc_trigger;
pub mod op_npc_trigger;
pub mod player_death_trigger;
pub mod player_killed_player_trigger;
pub mod player_login_trigger;
pub mod player_logout_trigger;
pub mod player_range_npc_trigger;
pub mod player_range_player_trigger;
pub mod remove_obj_trigger;
pub mod spell_inv_trigger;
pub mod spell_loc_trigger;
pub mod spell_npc_trigger;
pub mod spell_player_trigger;
pub mod startup_trigger;
pub mod take_obj_trigger;
pub mod talk_npc_trigger;
pub mod timed_event_trigger;
pub mod use_bound_trigger;
pub mod use_inv_trigger;
pub mod use_loc_trigger;
pub mod use_npc_trigger;
pub mod use_obj_trigger;
pub mod use_player_trigger;
pub mod wear_obj_trigger;
pub mod wine_ferment_trigger;

/// A plugin under each trigger it implements.
#[derive(Clone, Default)]
pub struct Triggers {
    pub attack_npc: Option<std::rc::Rc<dyn attack_npc_trigger::AttackNpcTrigger>>,
    pub attack_player: Option<std::rc::Rc<dyn attack_player_trigger::AttackPlayerTrigger>>,
    pub cat_growth: Option<std::rc::Rc<dyn cat_growth_trigger::CatGrowthTrigger>>,
    pub command: Option<std::rc::Rc<dyn command_trigger::CommandTrigger>>,
    pub drop_obj: Option<std::rc::Rc<dyn drop_obj_trigger::DropObjTrigger>>,
    pub escape_npc: Option<std::rc::Rc<dyn escape_npc_trigger::EscapeNpcTrigger>>,
    pub kill_npc: Option<std::rc::Rc<dyn kill_npc_trigger::KillNpcTrigger>>,
    pub op_bound: Option<std::rc::Rc<dyn op_bound_trigger::OpBoundTrigger>>,
    pub op_inv: Option<std::rc::Rc<dyn op_inv_trigger::OpInvTrigger>>,
    pub op_loc: Option<std::rc::Rc<dyn op_loc_trigger::OpLocTrigger>>,
    pub op_npc: Option<std::rc::Rc<dyn op_npc_trigger::OpNpcTrigger>>,
    pub player_death: Option<std::rc::Rc<dyn player_death_trigger::PlayerDeathTrigger>>,
    pub player_killed_player: Option<std::rc::Rc<dyn player_killed_player_trigger::PlayerKilledPlayerTrigger>>,
    pub player_login: Option<std::rc::Rc<dyn player_login_trigger::PlayerLoginTrigger>>,
    pub player_logout: Option<std::rc::Rc<dyn player_logout_trigger::PlayerLogoutTrigger>>,
    pub player_range_npc: Option<std::rc::Rc<dyn player_range_npc_trigger::PlayerRangeNpcTrigger>>,
    pub player_range_player: Option<std::rc::Rc<dyn player_range_player_trigger::PlayerRangePlayerTrigger>>,
    pub remove_obj: Option<std::rc::Rc<dyn remove_obj_trigger::RemoveObjTrigger>>,
    pub spell_inv: Option<std::rc::Rc<dyn spell_inv_trigger::SpellInvTrigger>>,
    pub spell_loc: Option<std::rc::Rc<dyn spell_loc_trigger::SpellLocTrigger>>,
    pub spell_npc: Option<std::rc::Rc<dyn spell_npc_trigger::SpellNpcTrigger>>,
    pub spell_player: Option<std::rc::Rc<dyn spell_player_trigger::SpellPlayerTrigger>>,
    pub startup: Option<std::rc::Rc<dyn startup_trigger::StartupTrigger>>,
    pub take_obj: Option<std::rc::Rc<dyn take_obj_trigger::TakeObjTrigger>>,
    pub talk_npc: Option<std::rc::Rc<dyn talk_npc_trigger::TalkNpcTrigger>>,
    pub timed_event: Option<std::rc::Rc<dyn timed_event_trigger::TimedEventTrigger>>,
    pub use_bound: Option<std::rc::Rc<dyn use_bound_trigger::UseBoundTrigger>>,
    pub use_inv: Option<std::rc::Rc<dyn use_inv_trigger::UseInvTrigger>>,
    pub use_loc: Option<std::rc::Rc<dyn use_loc_trigger::UseLocTrigger>>,
    pub use_npc: Option<std::rc::Rc<dyn use_npc_trigger::UseNpcTrigger>>,
    pub use_obj: Option<std::rc::Rc<dyn use_obj_trigger::UseObjTrigger>>,
    pub use_player: Option<std::rc::Rc<dyn use_player_trigger::UsePlayerTrigger>>,
    pub wear_obj: Option<std::rc::Rc<dyn wear_obj_trigger::WearObjTrigger>>,
    pub wine_ferment: Option<std::rc::Rc<dyn wine_ferment_trigger::WineFermentTrigger>>,
}
