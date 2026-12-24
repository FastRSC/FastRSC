// Translated from fastrsc/content/plugins/authentic/npcs/tutorial/FinancialAdvisor.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::npc_id::NpcId;
use fastrsc_content_api::api::model::entity::npc::npc::Npc;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::plugins::functions::npcsay;
use fastrsc_content_api::api::plugins::functions::say;
use fastrsc_content_api::api::plugins::triggers::talk_npc_trigger::TalkNpcTrigger;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct FinancialAdvisor {
    me: Weak<FinancialAdvisor>,
}
impl FinancialAdvisor {
    pub fn new(cx: &Cx) -> Result<Rc<FinancialAdvisor>> {
        Ok(Rc::new_cyclic(|me| FinancialAdvisor { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<FinancialAdvisor> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
}
impl TalkNpcTrigger for FinancialAdvisor {
    fn on_talk_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            npcsay(cx, Some(player), Some(n), &["Hello there", "I'm your designated financial advisor"]).await?;
            say(
                cx,
                Some(player),
                Some(n),
                &["That's good because I don't have any money at the moment", "How do I get rich?"],
            )
            .await?;
            npcsay(
                cx,
                Some(player),
                Some(n),
                &[
                    "There are many different ways to make money in runescape",
                    "for example certain monsters will drop a bit of loot",
                    "To start with killing men and goblins might be a good idea",
                    "Some higher level monsters will drop quite a lot of treasure",
                    "several of runescapes skills are good money making skills",
                    "two of these skills are mining and fishing",
                    "there are instructors on the island who will help you with this",
                    "using skills and combat to make money is a good plan",
                    "because using a skill also slowly increases your level in that skill",
                    "A high level in a skill opens up many more oppurtunites",
                    "Some other ways of making money include taking quests and tasks",
                    "You can find these by talking to certain game controlled characters",
                    "Our quest advisors will tell you about this",
                    "Sometimes you will find items lying around",
                    "Selling these to the shops makes some money too",
                    "Now continue through the next door",
                ],
            )
            .await?;
            if player.get_cache(cx)?.has_key(cx, Some("tutorial"))?
                && (player.get_cache(cx)?.get_int(cx, "tutorial")? < 40)
            {
                player.get_cache(cx)?.set(cx, "tutorial", 40)?;
            }
            Ok(())
        })
    }
    fn block_talk_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        return Ok(n.get_id(cx)? == NpcId::FINANCIAL_ADVISOR.id());
    }
}
/*
 * Tutorial island financial advisor
 */
