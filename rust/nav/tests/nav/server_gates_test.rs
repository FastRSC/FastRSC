//! `ServerGatesTest`: gates that must admit exactly the accounts the server's handler lets through.

use std::collections::{HashMap, HashSet};

use fastrsc_account_data::cache::CacheValues;
use fastrsc_account_data::quest::QuestId;
use fastrsc_account_data::stats::Skill;
use fastrsc_game_data::data::item_id;
use fastrsc_game_data::geometry::Point;
use fastrsc_game_data::server_data::ServerData;
use fastrsc_nav::eligibility::eligibility_inputs::Kind;
use fastrsc_nav::eligibility::route_context::RouteContext;
use fastrsc_nav::nav_policy::{DangerAvoidance, NavPolicy};
use fastrsc_nav::planner::inputs_probe_bot::InputsProbeBot;
use fastrsc_nav::transport::{Consumed, Transport};
use fastrsc_nav::transports::agility_obstacles::AgilityObstacles;
use fastrsc_nav::transports::ladder_specials::LadderSpecials;
use fastrsc_nav::transports::npc_routes::NpcRoutes;
use fastrsc_nav::transports::quest_obstacles::QuestObstacles;
use fastrsc_nav::transports::spec::transport_def::TransportDef;
use fastrsc_nav::transports::special_door::SpecialDoor;
use fastrsc_nav::transports::teleport_spell_routes::TeleportSpellRoutes;

use crate::real_defs;

/// The worlds each test runs on, Java's `@ValueSource(strings = {"uranium", "rsccoleslaw"})`.
const WORLDS: [&str; 2] = ["uranium", "rsccoleslaw"];

#[test]
fn prince_ali_jail_opens_with_the_key_at_stage_two_only() {
    for world in WORLDS {
        let env = real_defs::server_data_of(world);
        let in_ = from(&SpecialDoor::DOOR_PRINCE_ALI_JAIL, env, Point::of(198, 640));
        for stage in [1, 2, 3, 4, -1] {
            let a = Account::new().item(item_id::BRONZE_KEY, 1).quest(QuestId::PRINCE_ALI_RESCUE, stage);
            assert_eq!(stage == 2, in_.prereq().test(&context(&a.bot(env), env)), "{world}: stage {stage}");
        }
    }
}

#[test]
fn black_knight_guard_door_takes_the_chain_mail_body_or_top() {
    for world in WORLDS {
        let env = real_defs::server_data_of(world);
        let in_ = from(&SpecialDoor::DOOR_BLACK_KNIGHT_GUARD, env, Point::of(270, 441));
        let helmet = item_id::MEDIUM_BRONZE_HELMET;
        for mail in [item_id::IRON_CHAIN_MAIL_BODY, item_id::IRON_CHAIN_MAIL_TOP] {
            assert!(
                in_.prereq().test(&context(&Account::new().item(mail, 1).item(helmet, 1).bot(env), env)),
                "{world}: mail {mail}"
            );
            assert!(
                !in_.prereq().test(&context(&Account::new().item(mail, 1).bot(env), env)),
                "{world}: mail {mail}, no helmet"
            );
        }
        assert!(!in_.prereq().test(&context(&Account::new().item(helmet, 1).bot(env), env)), "{world}");
    }
}

#[test]
fn omart_crosses_the_wall_at_stages_three_to_five() {
    for world in WORLDS {
        let env = real_defs::server_data_of(world);
        let ladder = from(&NpcRoutes::OMART_ROPE_LADDER_EAST_WEST_ARDOUGNE, env, Point::of(624, 616));
        for stage in [2, 3, 4, 5, 6, -1] {
            let crosses = (3..=5).contains(&stage);
            assert_eq!(
                crosses,
                ladder.prereq().test(&context(&account(QuestId::BIOHAZARD, stage).bot(env), env)),
                "{world}: stage {stage}"
            );
        }
    }
}

#[test]
fn cavernous_opening_admits_the_crystal_or_a_finished_quest() {
    for world in WORLDS {
        let env = real_defs::server_data_of(world);
        let in_ = from(&AgilityObstacles::KHARAZI_CAVERNOUS_OPENING, env, Point::of(395, 3725));
        let key = "cavernous_opening";
        assert!(
            in_.prereq().test(&context(&account(QuestId::LEGENDS_QUEST, 8).cache(key, true).bot(env), env)),
            "{world}"
        );
        assert!(
            in_.prereq().test(&context(&account(QuestId::LEGENDS_QUEST, -1).cache(key, false).bot(env), env)),
            "{world}"
        );
        assert!(
            !in_.prereq().test(&context(&account(QuestId::LEGENDS_QUEST, 8).cache(key, false).bot(env), env)),
            "{world}"
        );
    }
}

#[test]
fn femi_is_paid_a_thousand_coins() {
    for world in WORLDS {
        let env = real_defs::server_data_of(world);
        let cart = from(&NpcRoutes::FEMIS_SMUGGLE_CART_INTO_THE_GNOME_STRONGHOLD_STAGE_10, env, Point::of(703, 532));
        let paid = account(QuestId::GRAND_TREE, 10).item(item_id::COINS, 1000).cache("helped_femi", false).bot(env);
        assert!(cart.prereq().test(&context(&paid, env)), "{world}");
        assert_eq!(vec![Consumed::new(item_id::COINS, 1000)], cart.consumes(&paid), "{world}");
        assert!(
            !cart.prereq().test(&context(&account(QuestId::GRAND_TREE, 10).item(item_id::COINS, 999).bot(env), env)),
            "{world}"
        );
    }
}

#[test]
fn ogre_chasm_jump_pays_the_twenty_coin_toll() {
    for world in WORLDS {
        let env = real_defs::server_data_of(world);
        let jump = from(&AgilityObstacles::WATCHTOWER_OGRE_CHASM_JUMP_OVER_TOLL, env, Point::of(646, 802));
        let paid = Account::new().level(Skill::AGILITY, 30).item(item_id::COINS, 20).bot(env);
        assert!(jump.prereq().test(&context(&paid, env)), "{world}");
        assert_eq!(vec![Consumed::new(item_id::COINS, 20)], jump.consumes(&paid), "{world}");
        assert!(
            !jump
                .prereq()
                .test(&context(&Account::new().level(Skill::AGILITY, 30).item(item_id::COINS, 19).bot(env), env)),
            "{world}"
        );
    }
}

#[test]
fn quest_teleports_need_their_scroll_read() {
    struct Case {
        spell: TeleportSpellRoutes,
        quest: QuestId,
        key: &'static str,
        earth_or_water: i32,
    }
    for world in WORLDS {
        let env = real_defs::server_data_of(world);
        let spells = NavPolicy::new(DangerAvoidance::ON, true, false, HashMap::new(), false);
        for c in [
            Case {
                spell: TeleportSpellRoutes::ARDOUGNE_TELEPORT,
                quest: QuestId::PLAGUE_CITY,
                key: "ardougne_scroll",
                earth_or_water: item_id::WATER_RUNE,
            },
            Case {
                spell: TeleportSpellRoutes::WATCHTOWER_TELEPORT,
                quest: QuestId::WATCHTOWER,
                key: "watchtower_scroll",
                earth_or_water: item_id::EARTH_RUNE,
            },
        ] {
            let cast = c.spell.expand(env).remove(0);
            let caster =
                account(c.quest, -1).level(Skill::MAGIC, 99).item(item_id::LAW_RUNE, 2).item(c.earth_or_water, 2);
            assert!(
                cast.prereq().test(&context_under(&caster.clone().cache(c.key, true).bot(env), env, &spells)),
                "{world}: {}",
                c.key
            );
            assert!(
                !cast.prereq().test(&context_under(&caster.clone().cache(c.key, false).bot(env), env, &spells)),
                "{world}: {} unread",
                c.key
            );
            assert!(
                !cast.prereq().test(&context_under(
                    &account(c.quest, 5)
                        .level(Skill::MAGIC, 99)
                        .item(item_id::LAW_RUNE, 2)
                        .item(c.earth_or_water, 2)
                        .bot(env),
                    env,
                    &spells
                )),
                "{world}: {} before the quest is done",
                c.key
            );
        }
    }
}

#[test]
fn black_arm_door_opens_for_the_black_arm_gang_only() {
    for world in WORLDS {
        let env = real_defs::server_data_of(world);
        let in_ = from(&SpecialDoor::DOOR_BLACKARM_HQ, env, Point::of(148, 532));
        for stage in [5, -1] {
            assert!(
                in_.prereq()
                    .test(&context(&account(QuestId::SHIELD_OF_ARRAV, stage).cache_int("arrav_gang", 0).bot(env), env)),
                "{world}"
            );
            assert!(
                !in_.prereq()
                    .test(&context(&account(QuestId::SHIELD_OF_ARRAV, stage).cache_int("arrav_gang", 1).bot(env), env)),
                "{world}: a Phoenix Gang member at stage {stage}"
            );
        }
        assert!(
            !in_.prereq()
                .test(&context(&account(QuestId::SHIELD_OF_ARRAV, 4).cache_int("arrav_gang", 0).bot(env), env)),
            "{world}"
        );
        assert!(
            in_.prereq()
                .test(&context(&account(QuestId::SHIELD_OF_ARRAV, -2).cache_int("arrav_gang", 1).bot(env), env)),
            "{world}: the quest done as a Black Arm member names the gang whatever the cache says"
        );
    }
}

#[test]
fn phoenix_door_opens_for_the_phoenix_gang_only() {
    for world in WORLDS {
        let env = real_defs::server_data_of(world);
        let in_ = from(&SpecialDoor::DOOR_PHOENIX_HQ, env, Point::of(110, 3369));
        for stage in [5, -2] {
            assert!(
                in_.prereq()
                    .test(&context(&account(QuestId::SHIELD_OF_ARRAV, stage).cache_int("arrav_gang", 1).bot(env), env)),
                "{world}"
            );
            assert!(
                !in_.prereq()
                    .test(&context(&account(QuestId::SHIELD_OF_ARRAV, stage).cache_int("arrav_gang", 0).bot(env), env)),
                "{world}: a Black Arm member at stage {stage}"
            );
        }
        assert!(
            !in_.prereq()
                .test(&context(&account(QuestId::SHIELD_OF_ARRAV, 4).cache_int("arrav_gang", 1).bot(env), env)),
            "{world}"
        );
        assert!(
            in_.prereq()
                .test(&context(&account(QuestId::SHIELD_OF_ARRAV, -1).cache_int("arrav_gang", 0).bot(env), env)),
            "{world}: the quest done as a Phoenix member names the gang whatever the cache says"
        );
    }
}

#[test]
fn dormitory_ladder_buys_its_ticket_with_coins() {
    for world in WORLDS {
        let env = real_defs::server_data_of(world);
        let climb = from(&LadderSpecials::PARAMAYA_DORMITORY_LADDER_UP, env, Point::of(395, 1771));
        assert_eq!(Point::of(395, 2713), climb.destination_from(Point::of(395, 1771)), "{world}");
        let paid = Account::new().item(item_id::COINS, 35).bot(env);
        assert!(climb.prereq().test(&context(&paid, env)), "{world}");
        assert_eq!(vec![Consumed::new(item_id::COINS, 35)], climb.consumes(&paid), "{world}");
        assert!(!climb.prereq().test(&context(&Account::new().item(item_id::COINS, 34).bot(env), env)), "{world}");
        assert!(climb.eligibility_inputs().any_fact_of_kind(Kind::ROOM_FOR), "{world}: the ticket needs a slot");
    }
}

#[test]
fn bervirius_tomb_rocks_admit_from_stage_five_until_the_quest_is_done() {
    for world in WORLDS {
        let env = real_defs::server_data_of(world);
        let in_ = from(&QuestObstacles::SHILO_VILLAGE_WELL_ROCKS_688_CRAWL_IN, env, Point::of(472, 825));
        for stage in [3, 5, 6, 8, -1] {
            let crawls = stage >= 5;
            assert_eq!(
                crawls,
                in_.prereq()
                    .test(&context(&account(QuestId::SHILO_VILLAGE, stage).level(Skill::HITS, 10).bot(env), env)),
                "{world}: stage {stage}"
            );
        }
    }
}

fn account(quest: QuestId, stage: i32) -> Account {
    Account::new().quest(quest, stage)
}

/// The one transport of `def` fired from `entry`.
fn from(def: &dyn TransportDef, env: &ServerData, entry: Point) -> Box<dyn Transport> {
    let mut hits: Vec<Box<dyn Transport>> =
        def.expand(env).into_iter().filter(|t| t.is_entry(entry.x, entry.y)).collect();
    assert!(!hits.is_empty(), "{} from {}", def.name(), entry);
    let names: Vec<&str> = hits.iter().map(|t| t.name()).collect();
    assert_eq!(1, hits.len(), "{} from {}: {:?}", def.name(), entry, names);
    hits.remove(0)
}

/// Java's `Account.context(env)`: the account under the default policy.
fn context<'a>(bot: &'a InputsProbeBot<'a>, env: &'a ServerData) -> RouteContext<'a> {
    context_under(bot, env, NavPolicy::default_policy())
}

/// Java's `Account.context(env, policy)`.
fn context_under<'a>(bot: &'a InputsProbeBot<'a>, env: &'a ServerData, policy: &'a NavPolicy) -> RouteContext<'a> {
    RouteContext::new(bot, policy, env)
}

/// An account described by its levels, pack, quest stages and cache values. Java's `context` builds its
/// [`InputsProbeBot`] and the [`RouteContext`] over it at once; here [`Account::bot`] builds the bot, which the
/// context borrows.
#[derive(Clone, Default)]
struct Account {
    skills: HashMap<Skill, i32>,
    items: HashMap<i32, i32>,
    quests: HashMap<i32, i32>,
    bools: HashMap<String, bool>,
    ints: HashMap<String, i32>,
}

impl Account {
    fn new() -> Account {
        Account::default()
    }

    fn level(mut self, skill: Skill, level: i32) -> Account {
        self.skills.insert(skill, level);
        self
    }

    fn item(mut self, id: i32, count: i32) -> Account {
        self.items.insert(id, count);
        self
    }

    fn quest(mut self, q: QuestId, stage: i32) -> Account {
        self.quests.insert(q.id(), stage);
        self
    }

    fn cache(mut self, key: &str, on: bool) -> Account {
        self.bools.insert(key.to_string(), on);
        self
    }

    /// Java's `cache(String, int)`.
    fn cache_int(mut self, key: &str, value: i32) -> Account {
        self.ints.insert(key.to_string(), value);
        self
    }

    fn bot<'a>(&self, env: &'a ServerData) -> InputsProbeBot<'a> {
        InputsProbeBot::new(
            env,
            &self.skills,
            &self.items,
            &HashSet::new(),
            &HashMap::new(),
            &self.quests,
            CacheValues::new(self.bools.clone(), self.ints.clone()),
        )
    }
}
