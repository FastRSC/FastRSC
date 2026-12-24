// Translated from fastrsc/content/plugins/authentic/npcs/wilderness/banditcamp/FatTony.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::constants::npc_id::NpcId;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::npc::npc::Npc;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::model::shop::Shop;
use fastrsc_content_api::api::model::world::world::World;
use fastrsc_content_api::api::net::rsc::action_sender;
use fastrsc_content_api::api::plugins::abstract_shop::AbstractShop;
use fastrsc_content_api::api::plugins::functions::multi;
use fastrsc_content_api::api::plugins::functions::npcsay;
use fastrsc_content_api::api::plugins::triggers::op_npc_trigger::OpNpcTrigger;
use fastrsc_content_api::api::plugins::triggers::talk_npc_trigger::TalkNpcTrigger;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct FatTony {
    me: Weak<FatTony>,
    pub shop: Field<Shop>,
}
impl FatTony {
    pub fn new(cx: &Cx) -> Result<Rc<FatTony>> {
        #[allow(unused_mut)]
        let mut this_shop: Shop =
            Shop::new(cx, false, 5000, 100, 60, 2, &[Item::new_i32_i32(cx, ItemId::PIZZA_BASE.id(), 30)?])?;
        Ok(Rc::new_cyclic(|me| FatTony { me: me.clone(), shop: Field::new(this_shop) }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<FatTony> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
    pub async fn wants_pizza(&self, cx: &Cx, n: Npc, player: Player) -> Result<()> {
        npcsay(
            cx,
            Some(player),
            Some(n),
            &[
                "Well this pizza is really meant to be for the bandits",
                "I guess I could sell you some pizza bases though",
            ],
        )
        .await?;
        let next_option: i32 =
            multi(cx, player, Some(n), &["Yes, Okay", "Oh if I have to pay I don't want any"]).await?;
        if next_option == 0 {
            player.set_accessing_shop(cx, Some(self.shop.get()))?;
            action_sender::show_shop(cx, Some(player), Some(self.shop.get()))?;
        }
        Ok(())
    }
}
impl AbstractShop for FatTony {
    fn get_shops(&self, cx: &Cx, world: Option<World>) -> Result<Option<Arr<Option<Shop>>>> {
        return Ok(Some(arr![Some(self.shop.get()),]));
    }
    fn is_members(&self, cx: &Cx) -> Result<bool> {
        return Ok(false);
    }
    fn get_shop(&self, cx: &Cx) -> Result<Option<Shop>> {
        return Ok(Some(self.shop.get()));
    }
}
impl OpNpcTrigger for FatTony {
    fn on_op_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc, command: String) -> ScriptFuture<'a, ()> {
        Box::pin(fastrsc_content_api::api::plugins::abstract_shop::on_op_npc(self, cx, player, n, command))
    }
    fn block_op_npc(&self, cx: &Cx, player: Player, n: Npc, command: String) -> Result<bool> {
        fastrsc_content_api::api::plugins::abstract_shop::block_op_npc(self, cx, player, n, command)
    }
}
impl TalkNpcTrigger for FatTony {
    fn block_talk_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        return Ok(n.get_id(cx)? == NpcId::FAT_TONY.id());
    }
    fn on_talk_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            npcsay(cx, Some(player), Some(n), &["Go away I'm very busy"]).await?;
            let option: i32 = multi(
                cx,
                player,
                Some(n),
                &["Sorry to disturb you", "What are you busy doing?", "Have you anything to sell?"],
            )
            .await?;
            if option == 1 {
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "I'm cooking pizzas for the people in this camp",
                        "Not that these louts appreciate my gourmet cooking",
                    ],
                )
                .await?;
                let sub_option: i32 = multi(
                    cx,
                    player,
                    Some(n),
                    &[
                        "So what is a gourmet chef doing cooking for bandits?",
                        "Can I have some pizza too?",
                        "Okay, I'll leave you to it",
                    ],
                )
                .await?;
                if sub_option == 0 {
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &[
                            "Well I'm an outlaw",
                            "I was accused of giving the king food poisoning",
                            "The thought of it - I think he just drank to much wine that night",
                            "I had to flee the kingdom of Misthalin",
                            "The bandits give me refuge here as long as I cook for them",
                        ],
                    )
                    .await?;
                    let remaining_option: i32 =
                        multi(cx, player, Some(n), &["Can I have some pizza too?", "Okay, I'll leave you to it"])
                            .await?;
                    if remaining_option == 0 {
                        self.wants_pizza(cx, n, player).await?;
                    } else if remaining_option == 1 {
                        //nothing
                    }
                } else if sub_option == 1 {
                    self.wants_pizza(cx, n, player).await?;
                }
            } else if option == 2 {
                npcsay(cx, Some(player), Some(n), &["Well I guess I can sell you some half made pizzas"]).await?;
                player.set_accessing_shop(cx, Some(self.shop.get()))?;
                action_sender::show_shop(cx, Some(player), Some(self.shop.get()))?;
            }
            Ok(())
        })
    }
}
