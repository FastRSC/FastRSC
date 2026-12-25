//! `ItemTopics`: the items topics, read from the application's [`ItemHoldings`]: `items/owned`, one row per item any
//! bot a viewer may see holds, most held first; and `items/item` (`id`), the item's holders, with the bots gaining it
//! that hold none yet. A logged-in viewer's per-hour figures are every bot's; an anonymous viewer's, only those of the
//! bots it may see. Nothing is registered when the application has no holdings.

use std::collections::HashMap;
use std::sync::Arc;

use fastrsc_account_data::eligibility::Holding;
use fastrsc_game_data::server_data::ServerData;

use super::per_hour;
use crate::obj::{Obj, ToObj};
use crate::stream::topic_hub::{Access, BACKSTOP_MS};
use crate::stream::{TopicHub, keyed, parts::Parts};

/// The items the bots hold, as the application knows them, and how fast they come in where it keeps track.
pub trait ItemHoldings: Send + Sync {
    /// Every bot's holdings by item id; each list holds a bot at most once.
    fn by_item(&self) -> Vec<(i32, Vec<Holding>)>;

    /// The bots holding the item.
    fn holders_of(&self, item_id: i32) -> Vec<Holding>;

    /// Whether a viewer of that kind may see the holdings of the bot named.
    fn visible(&self, authed: bool, username: &str) -> bool;

    /// Items gained per hour, summed over every bot, by item id; empty where no rates are kept.
    fn rates(&self) -> HashMap<i32, f64> {
        HashMap::new()
    }

    /// Items gained per hour, by bot and then item id, in the map's order; empty where no rates are kept.
    fn rates_by_bot(&self) -> Vec<(String, HashMap<i32, f64>)> {
        Vec::new()
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct ItemAggregateDto {
    pub id: i32,
    pub name: String,
    pub total: i64,
    pub in_inventory: i64,
    pub in_bank: i64,
    pub per_hour: f64,
    pub holders: Vec<ItemHolderDto>,
}

impl ItemAggregateDto {
    pub fn new(
        id: i32,
        name: String,
        total: i64,
        in_inventory: i64,
        in_bank: i64,
        per_hour: f64,
        holders: Vec<ItemHolderDto>,
    ) -> ItemAggregateDto {
        ItemAggregateDto { id, name, total, in_inventory, in_bank, per_hour: per_hour::shown(per_hour), holders }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct ItemHolderDto {
    pub username: String,
    pub inventory: i32,
    pub bank: i32,
    pub equipped: bool,
    pub per_hour: f64,
}

impl ItemHolderDto {
    pub fn new(username: &str, inventory: i32, bank: i32, equipped: bool, per_hour: f64) -> ItemHolderDto {
        ItemHolderDto { username: username.to_string(), inventory, bank, equipped, per_hour: per_hour::shown(per_hour) }
    }
}

/// One row of the items list: what it shows of an item, its holders counted rather than listed.
#[derive(Clone, Debug, PartialEq)]
pub struct ItemRowDto {
    pub id: i32,
    pub name: String,
    pub total: i64,
    pub in_inventory: i64,
    pub in_bank: i64,
    pub per_hour: f64,
    pub bots: i32,
}

impl ItemRowDto {
    fn of(a: &ItemAggregateDto) -> ItemRowDto {
        ItemRowDto {
            id: a.id,
            name: a.name.clone(),
            total: a.total,
            in_inventory: a.in_inventory,
            in_bank: a.in_bank,
            per_hour: a.per_hour,
            bots: a.holders.len() as i32,
        }
    }
}

impl ToObj for ItemAggregateDto {
    fn to_obj(&self) -> Obj {
        Obj::record(
            "ItemAggregateDto",
            vec![
                ("id", Obj::Int(self.id)),
                ("name", Obj::str(&self.name)),
                ("total", Obj::Long(self.total)),
                ("inInventory", Obj::Long(self.in_inventory)),
                ("inBank", Obj::Long(self.in_bank)),
                ("perHour", Obj::Double(self.per_hour)),
                ("holders", Obj::List(self.holders.iter().map(ToObj::to_obj).collect())),
            ],
        )
    }
}

impl ToObj for ItemHolderDto {
    fn to_obj(&self) -> Obj {
        Obj::record(
            "ItemHolderDto",
            vec![
                ("username", Obj::str(&self.username)),
                ("inventory", Obj::Int(self.inventory)),
                ("bank", Obj::Int(self.bank)),
                ("equipped", Obj::Bool(self.equipped)),
                ("perHour", Obj::Double(self.per_hour)),
            ],
        )
    }
}

impl ToObj for ItemRowDto {
    fn to_obj(&self) -> Obj {
        Obj::record(
            "ItemRowDto",
            vec![
                ("id", Obj::Int(self.id)),
                ("name", Obj::str(&self.name)),
                ("total", Obj::Long(self.total)),
                ("inInventory", Obj::Long(self.in_inventory)),
                ("inBank", Obj::Long(self.in_bank)),
                ("perHour", Obj::Double(self.per_hour)),
                ("bots", Obj::Int(self.bots)),
            ],
        )
    }
}

pub struct ItemTopics {
    holdings: Option<Arc<dyn ItemHoldings>>,
    data: &'static ServerData,
}

impl ItemTopics {
    pub fn new(
        holdings: Option<Arc<dyn ItemHoldings>>,
        data: &'static ServerData,
        topics: &TopicHub,
    ) -> Arc<ItemTopics> {
        let me = Arc::new(ItemTopics { holdings, data });
        if me.holdings.is_none() {
            return me;
        }
        let t = Arc::clone(&me);
        topics.polled("items/owned", Access::Anyone, BACKSTOP_MS, move |q| {
            Ok(keyed::by(t.owned(q.authed).iter().map(ItemRowDto::of), |r| r.id.to_string(), |r| r.to_obj()))
        });
        let t = Arc::clone(&me);
        topics.polled_with("items/item", Access::Anyone, BACKSTOP_MS, &["id"], move |q| {
            Ok(Parts::of(&t.item(q.int_arg("id")?, q.authed).to_obj())
                .list("holders", |h| h.component("username").map(Obj::string_value).unwrap_or_default())
                .to_map())
        });
        me
    }

    pub fn owned(&self, authed: bool) -> Vec<ItemAggregateDto> {
        let source = self.holdings.as_ref().expect("holdings");
        let by_item = source.by_item();
        let defs = self.data.item_defs();
        let rates = source.rates();
        let rates_by_bot = source.rates_by_bot();
        let mut out = Vec::with_capacity(by_item.len());
        for (id, all) in by_item {
            let holders: Vec<Holding> =
                if authed { all } else { all.into_iter().filter(|h| source.visible(authed, name(h))).collect() };
            if holders.is_empty() {
                continue;
            }
            let per_hour = if authed {
                rates.get(&id).copied().unwrap_or(0.0)
            } else {
                visible_per_hour(id, &holders, &rates_by_bot)
            };
            out.push(to_dto(id, &holders, Some(defs.name_of(id)), per_hour, &rates_by_bot));
        }
        out.sort_by(|a, b| {
            b.total
                .cmp(&a.total)
                .then_with(|| fastrsc_java::string::compare_to(&a.name, &b.name).cmp(&0))
                .then_with(|| a.id.cmp(&b.id))
        });
        out
    }

    pub fn item(&self, id: i32, authed: bool) -> ItemAggregateDto {
        let source = self.holdings.as_ref().expect("holdings");
        let mut holders = source.holders_of(id);
        let rates_by_bot = source.rates_by_bot();
        let mut present: std::collections::HashSet<String> = holders.iter().map(|h| name(h).to_string()).collect();
        for (bot, rates) in &rates_by_bot {
            if rates.get(&id).copied().unwrap_or(0.0).abs() >= 0.5 && present.insert(bot.clone()) {
                holders.push(Holding::new(Some(bot.clone()), id, 0, 0, false));
            }
        }
        if !authed {
            holders.retain(|h| source.visible(authed, name(h)));
        }
        let total = if authed {
            source.rates().get(&id).copied().unwrap_or(0.0)
        } else {
            visible_per_hour(id, &holders, &rates_by_bot)
        };
        to_dto(id, &holders, Some(self.data.item_defs().name_of(id)), total, &rates_by_bot)
    }
}

/// A holding's bot; the application's holdings always name it.
fn name(h: &Holding) -> &str {
    h.username.as_deref().unwrap_or_default()
}

fn rate_of(rates_by_bot: &[(String, HashMap<i32, f64>)], bot: &str, id: i32) -> Option<f64> {
    rates_by_bot.iter().find(|(b, _)| b == bot).map(|(_, r)| r.get(&id).copied().unwrap_or(0.0))
}

fn visible_per_hour(id: i32, holders: &[Holding], rates_by_bot: &[(String, HashMap<i32, f64>)]) -> f64 {
    holders.iter().filter_map(|h| rate_of(rates_by_bot, name(h), id)).fold(0.0, |sum, r| sum + r)
}

fn to_dto(
    id: i32,
    holders: &[Holding],
    name_of: Option<String>,
    per_hour: f64,
    rate_by_bot: &[(String, HashMap<i32, f64>)],
) -> ItemAggregateDto {
    let mut in_inventory = 0i64;
    let mut in_bank = 0i64;
    let mut rows = Vec::with_capacity(holders.len());
    for h in holders {
        in_inventory += h.inventory as i64;
        in_bank += h.bank as i64;
        let hr = rate_of(rate_by_bot, name(h), id).unwrap_or(0.0);
        rows.push(ItemHolderDto::new(name(h), h.inventory, h.bank, h.equipped, hr));
    }
    ItemAggregateDto::new(
        id,
        name_of.unwrap_or_else(|| "?".into()),
        in_inventory + in_bank,
        in_inventory,
        in_bank,
        per_hour,
        rows,
    )
}
