//! Experience earned: `Player.incExp` (Player.java:1732-1918) and `Skills.addExperience` (model/Skills.java:209-291),
//! the party's share included, on a custom client that takes single stat updates.

use super::xp;
use crate::action::actions;
use crate::combat::gear;
use crate::fault::Fault;
use crate::login::skill_table;
use crate::model::player::CacheValue;
use crate::model::player::player::MAX_FATIGUE;
use crate::model::{GameWorld, PlayerId};
use crate::npc::npc_ai;
use crate::persist::game_log_row::Table;
use crate::protocol::outbound;
use crate::rng::purpose;
use fastrsc_java::string::to_lower_case;

/// The skills upstream counts as combat for the experience rate (Player.java:1706-1710), by name.
const COMBAT_SKILLS: [&str; 11] = [
    "Attack",
    "Defense",
    "Strength",
    "Hits",
    "Ranged",
    "PrayGood",
    "PrayEvil",
    "Prayer",
    "GoodMagic",
    "EvilMagic",
    "Magic",
];
const HITS: usize = 3;
/// `Skill.PRAYER` on a world with one prayer skill.
const PRAYER: usize = 5;
const CROWN_OF_THE_ARTISAN: i32 = 1511;
/// `ARTISAN_CROWN_USES`.
const ARTISAN_CROWN_USES: i32 = 15;
/// The skills the crown of the artisan doubles (Player.java:1786-1787).
const ARTISAN_SKILLS: [&str; 6] = ["Herblaw", "Crafting", "Fletching", "Smithing", "Runecraft", "Cooking"];

fn among(world: &GameWorld, names: &[&str], skill: usize) -> bool {
    names.iter().any(|n| world.skills.index(n) == skill as i32)
}

/// `incExp(int[] skillDist, int skillXP, boolean useFatigue)` (Player.java:1732-1747).
pub fn award_split(world: &mut GameWorld, p: PlayerId, dist: &[i32], xp: i32, use_fatigue: bool) -> Result<(), Fault> {
    if world.config.game.want_fatigue && use_fatigue && world.player(p).fatigue >= MAX_FATIGUE {
        // Authentic: four lines for a melee kill at full fatigue, whatever the style.
        for _ in 0..4 {
            actions::message(world, p, "@gre@You are too tired to gain experience, get some rest!")?;
        }
        return Ok(());
    }
    for (skill, share) in dist.iter().enumerate() {
        let x = xp.wrapping_mul(*share);
        if x == 0 {
            continue;
        }
        award(world, p, skill, x, use_fatigue, false)?;
    }
    Ok(())
}

/// `incExp(skill, origSkillXP, useFatigue, fromQuest)` (Player.java:1753-1918).
pub fn award(
    world: &mut GameWorld,
    p: PlayerId,
    skill: usize,
    orig_xp: i32,
    use_fatigue: bool,
    from_quest: bool,
) -> Result<(), Fault> {
    let want_fatigue = world.config.game.want_fatigue;
    if world.player(p).cache_bool("freezexp", false) {
        if want_fatigue {
            actions::message(world, p, "You can not gain experience right now!")?;
        } else if !world.player(p).warned_xp_off {
            actions::message(world, p, "You have disabled experience gain.Use a sleeping bag or bed to re-enable,")?;
            world.player_mut(p).warned_xp_off = true;
        }
        return Ok(());
    }
    let mut skill_xp = orig_xp;
    // The crown's roll comes before the fatigue test, so a wearer too tired still rolls (Player.java:1774-1780).
    let mut doubled_xp = false;
    if use_fatigue
        && !from_quest
        && among(world, &ARTISAN_SKILLS, skill)
        && world.config.custom.want_custom_sprites
        && wears_crown_of_the_artisan(world, p)
        && artisan(world, p)
    {
        skill_xp = skill_xp.wrapping_mul(2);
        doubled_xp = true;
    }
    if want_fatigue && use_fatigue {
        if world.player(p).fatigue >= MAX_FATIGUE {
            return actions::message(world, p, "@gre@You are too tired to gain experience, get some rest!");
        }
        // Melee skills, ids 0 to 3, tire at 5 a point; every other skill at 8 (Player.java:1805-1817).
        let player = world.player_mut(p);
        player.fatigue = player.fatigue.wrapping_add(skill_xp.wrapping_mul(if skill <= 3 { 5 } else { 8 }));
        if player.fatigue > MAX_FATIGUE {
            player.fatigue = MAX_FATIGUE;
        }
    }
    if doubled_xp {
        // Player.java:1812-1815.
        actions::quest_message(world, p, "Your crown shines and you become more experienced")?;
        use_artisan_charge(world, p)?;
    }
    let uncapped = xp::uncapped(&world.config);
    // Tutorial island caps fishing at 200 experience, the catch counted as its multiplier makes it, so it holds 200
    // at any skilling rate, a deliberate deviation (design §2, U70).
    let gain = (f64::from(skill_xp) * multiplier(world, p, skill)) as i32;
    if world.player(p).in_bounds(190, 720, 240, 770)
        && xp::add(uncapped, world.player(p).xp[skill], i64::from(gain)) > 200
        && skill as i32 == world.skills.index("Fishing")
    {
        set_experience(world, p, skill, 200)?;
        skill_xp = 0;
    }
    let mut this_xp = skill_xp;
    let party = &world.config.party;
    if party.want_party_xp_share
        && world.player(p).party.is_some()
        && (party.party_iron_man_can_share || !is_iron_man(world, p))
    {
        this_xp = share_with_party(world, p, skill, skill_xp)?;
    }
    // Upstream's compound assignment, int *= double, truncates the product (Player.java:1923-1924).
    this_xp = (f64::from(this_xp.min(skill_xp)) * multiplier(world, p, skill)) as i32;
    if world.config.custom.want_openpk_points {
        add_open_pk_points(world, p, i64::from(this_xp))?;
    } else {
        add_experience(world, p, skill, this_xp)?;
    }
    if want_fatigue && use_fatigue {
        let fatigue = world.player(p).fatigue;
        actions::send(world, p, outbound::Fatigue { server_fatigue: fatigue })?;
    }
    Ok(())
}

/// `Player.isIronMan`: iron man, ultimate or hardcore, not transfer (Player.java:522-526).
fn is_iron_man(world: &GameWorld, p: PlayerId) -> bool {
    (1..=3).contains(&world.player(p).iron_man)
}

/// `shouldActivate(player, CROWN_OF_THE_ARTISAN)` (EnchantedCrowns.java:13-34, :160-166): on a world with custom
/// sprites and the crown worn, one U[1, 99] roll on (crown-artisan, wearer) of 15 or under.
fn artisan(world: &mut GameWorld, p: PlayerId) -> bool {
    if !world.config.custom.want_custom_sprites || !gear::equipped(world, p, CROWN_OF_THE_ARTISAN) {
        return false;
    }
    let hash = world.player(p).username_hash;
    let s = world.streams.stream(purpose::CROWN_ARTISAN, hash);
    ((world.streams.next_double(s) * 99.0) as i32) < 15
}

/// `useCharge(player, CROWN_OF_THE_ARTISAN)` (EnchantedCrowns.java:36-49, :85-98): a new crown counts from one, a
/// worn one counts up, and its fifteenth use shatters it.
fn use_artisan_charge(world: &mut GameWorld, p: PlayerId) -> Result<(), Fault> {
    if !world.config.custom.want_custom_sprites || !gear::equipped(world, p, CROWN_OF_THE_ARTISAN) {
        return Ok(());
    }
    if world.player(p).cache.contains_key("artisancrown") {
        let uses = world.player(p).cache_int("artisancrown", 0);
        if uses.wrapping_add(1) == ARTISAN_CROWN_USES {
            world.player_mut(p).cache.remove("artisancrown");
            crate::combat::shatter(world, p, CROWN_OF_THE_ARTISAN)?;
        } else {
            world.player_mut(p).cache.put("artisancrown", CacheValue::Int(uses.wrapping_add(1)));
        }
    } else {
        world.player_mut(p).cache.put("artisancrown", CacheValue::Int(1));
        actions::message(world, p, "@or1@You start a new crown of the artisan")?;
    }
    Ok(())
}

/// The party's experience share (Player.java:1830-1914): the members in range, on another IP and not iron men share
/// the experience, raised by the party size and lowered by each one's distance; what the skiller keeps is returned.
/// Each compound assignment of a double to an int truncates, as upstream's do.
fn share_with_party(world: &mut GameWorld, p: PlayerId, skill: usize, skill_xp: i32) -> Result<i32, Fault> {
    let cfg = world.config.clone();
    let cfg = &cfg.party;
    let party = world.player(p).party.clone().expect("a party, tested by the caller");
    let members: Vec<Option<PlayerId>> = party.borrow().members.iter().map(|m| m.borrow().player).collect();
    let (px, py) = (world.player(p).mob.x, world.player(p).mob.y);
    let mut sharers = Vec::new();
    let mut xp_left_to_reward = skill_xp;
    for member in members {
        // A member with no player attached is a null, dereferenced where upstream's tests first read it.
        let other = || member.ok_or_else(Fault::null_pointer);
        let in_range = cfg.party_share_infinite_range || {
            let o = world.player(other()?);
            py / 944 == o.mob.y / 944
                && (px - o.mob.x).abs() <= cfg.party_share_max_x
                && (normalize_floor(py) - normalize_floor(o.mob.y)).abs() <= cfg.party_share_max_y
        };
        let not_same_ip = cfg.party_share_with_same_ip || {
            let own = world.player(p).login_ip.as_ref().ok_or_else(Fault::null_pointer)?;
            Some(own) != world.player(other()?).login_ip.as_ref()
        };
        let not_iron_man = cfg.party_iron_man_can_share || !is_iron_man(world, other()?);
        if in_range && not_same_ip && not_iron_man && member != Some(p) {
            sharers.push(member);
        }
    }
    let mut share_count = sharers.len() as i32;
    if share_count == 0 {
        return Ok(xp_left_to_reward);
    }
    share_count += 1;
    let sized = share_count.min(cfg.party_max_size_for_additional_xp);
    match cfg.party_share_size_algorithm.as_str() {
        "linear" => {
            xp_left_to_reward = (f64::from(xp_left_to_reward)
                * (1.0 + cfg.party_additional_xp_percent_per_player * f64::from(sized)))
                as i32;
        }
        "exponential" => {
            xp_left_to_reward = (f64::from(xp_left_to_reward)
                * (1.0 + cfg.party_additional_xp_percent_per_player).powf(f64::from(sized)))
                as i32;
        }
        _ => world.log("Unrecognized PARTY_SHARE_SIZE_ALGORITHM provided in config"),
    }
    let total_xp_to_reward = xp_left_to_reward;
    let max_xp_per_shared_player = (((1.0 / f64::from(share_count)) * (1.0 - cfg.party_save_xp_for_skiller_percent))
        * f64::from(total_xp_to_reward)) as i32;
    for other in sharers {
        let other = other.ok_or_else(Fault::null_pointer)?;
        let mut dropoff = 1.0_f64;
        let o = world.player(other);
        let distance = (px - o.mob.x).abs() + (normalize_floor(py) - normalize_floor(o.mob.y)).abs();
        match cfg.party_share_distance_algorithm.as_str() {
            "linear" => dropoff *= 1.0 - cfg.party_distance_percent_decrease * f64::from(distance),
            "exponential" => dropoff *= (1.0 - cfg.party_distance_percent_decrease).powf(f64::from(distance)),
            _ => world.log("Unrecognized PARTY_SHARE_DISTANCE_ALGORITHM provided in config"),
        }
        let mut player_xp = (f64::from(max_xp_per_shared_player) * dropoff) as i32;
        xp_left_to_reward = xp_left_to_reward.wrapping_sub(player_xp);
        player_xp = (f64::from(player_xp) * multiplier(world, other, skill)) as i32;
        if world.config.custom.want_openpk_points {
            add_open_pk_points(world, other, i64::from(player_xp))?;
        } else {
            add_experience(world, other, skill, player_xp)?;
        }
    }
    Ok(xp_left_to_reward)
}

/// `Player.addOpenPkPoints` (Player.java:3084-3087): the points, and the count sent (148).
pub fn add_open_pk_points(world: &mut GameWorld, p: PlayerId, points: i64) -> Result<(), Fault> {
    let player = world.player_mut(p);
    player.open_pk_points = player.open_pk_points.wrapping_add(points);
    let amount = player.open_pk_points;
    actions::send(world, p, outbound::OpenPkPoints { amount })
}

/// `Entity.normalizeFloor`: the y within its floor, floors 944 apart (Entity.java:157-161).
fn normalize_floor(y: i32) -> i32 {
    y - 944 * (y / 944)
}

/// `SkillTable.levelForExperience` of a world's held experience: a value of an int's range, or one an unsigned int
/// holds read as upstream reads that int, negative past 2^31; one past every step the curve has is the limit.
fn level_for_experience(exp: i64, start: i32, limit: i32) -> i32 {
    if exp > xp::UNSIGNED_INT_MAX { limit } else { skill_table::level_for_experience(exp as i32, start, limit) }
}

/// `Skills.setExperience` (Skills.java:132-151): the level moves with the experience, current and max alike, and a
/// new maximum goes to the store at once. `exp` is held as the world holds experience ([`xp::set`]).
pub fn set_experience(world: &mut GameWorld, p: PlayerId, skill: usize, exp: i64) -> Result<(), Fault> {
    let uncapped = xp::uncapped(&world.config);
    let limit = world.config.game.player_level_limit;
    let player = world.player_mut(p);
    let old_level = player.max_level[skill];
    player.xp[skill] = xp::set(uncapped, exp);
    let new_level = level_for_experience(player.xp[skill], 1, limit);
    if old_level != new_level {
        let diff = new_level.wrapping_sub(old_level);
        player.level[skill] = player.level[skill].wrapping_add(diff);
        player.max_level[skill] = player.max_level[skill].wrapping_add(diff);
        player.appearance_changed = true;
        let max = player.max_level[skill];
        world.max_skills_asked.push((p, skill as i32, max));
    }
    send_stat(world, p, skill)
}

/// `Player.incQuestExp` (Player.java:1674-1684): a frozen player is told a quarter of the experience it would have had
/// with the world's rates, which a one-experience player does not take; the award itself is the bare amount.
pub fn award_quest(
    world: &mut GameWorld,
    p: PlayerId,
    skill: usize,
    amount: i32,
    use_fatigue: bool,
) -> Result<(), Fault> {
    let mut applied = amount;
    if !world.player(p).cache_bool("onexp_mode", false) {
        applied = fastrsc_java::number::round(multiplier(world, p, skill) * f64::from(amount)) as i32;
    }
    if world.player(p).cache_bool("freezexp", false) {
        let name = world.skills.names[skill];
        let text = format!("You passed on {} {name} experience because your exp is frozen.", applied / 4);
        return actions::message(world, p, &text);
    }
    award(world, p, skill, amount, use_fatigue, true)
}

/// `getExperienceMultiplier` (Player.java:1692-1730).
fn multiplier(world: &GameWorld, p: PlayerId, skill: usize) -> f64 {
    let game = &world.config.game;
    let mut m = 1.0;
    if game.is_double_exp {
        m *= 2.0;
    }
    let player = world.player(p);
    if player.cache_bool("onexp_mode", false) {
        return m;
    }
    m = if among(world, &COMBAT_SKILLS, skill) { game.combat_exp_rate } else { game.skilling_exp_rate };
    // The mage bank's entrance does not count as the wilderness here.
    if npc_ai::in_wilderness(player.mob.x, player.mob.y) && !player.in_bounds(220, 108, 225, 111) {
        m += game.wilderness_boost;
        if player.skulled() {
            m += game.skull_boost;
        }
    }
    m
}

/// `Skills.addExperience` (model/Skills.java:209-291). Without `want_experience_cap` the sum is the true one, held
/// at `i64::MAX`, the first time it reaches that top stamped, `experience_limit` unread: no wrap and no other limit;
/// a deliberate deviation (design §2, D-uncapped-experience).
pub fn add_experience(world: &mut GameWorld, p: PlayerId, skill: usize, exp: i32) -> Result<(), Fault> {
    let uncapped = xp::uncapped(&world.config);
    let limit_xp = world.config.game.experience_limit;
    let stamp = world.wall_time() / 1000;
    let player = world.player_mut(p);
    let old_level = player.max_level[skill];
    let old_exp = player.xp[skill];
    player.xp[skill] = xp::add(uncapped, old_exp, i64::from(exp));
    let completed_cycle = !uncapped && old_exp < 0 && player.xp[skill] >= 0;
    let achieved_max =
        if uncapped { player.xp[skill] == i64::MAX } else { (player.xp[skill] as i32 as u32) >= limit_xp as u32 };
    if completed_cycle || achieved_max {
        // Skills.java:217-228: held at the limit on a world that caps; the first time is stamped on any world.
        if !uncapped {
            player.xp[skill] = i64::from(limit_xp);
        }
        if player.exp_caps[skill] == 0 {
            // The player's next save stores the stamp with the experience that earned it, in one transaction:
            // a deliberate deviation (design §2, D-cap-stamp-saved).
            player.exp_caps[skill] = stamp;
        }
    }
    let limit = world.config.game.player_level_limit;
    let player = world.player(p);
    let mut new_level = old_level;
    if old_level < limit {
        new_level = level_for_experience(player.xp[skill], old_level, limit);
    }
    let level_diff = new_level.wrapping_sub(old_level);
    let change = outbound::ExperienceChange {
        skill: skill as i32,
        current: player.level[skill],
        max: player.max_level[skill],
        xp: player.xp[skill],
    };
    actions::send(world, p, change)?;
    if level_diff > 0 {
        let player = world.player_mut(p);
        player.level[skill] = player.level[skill].wrapping_add(level_diff);
        player.max_level[skill] = player.max_level[skill].wrapping_add(level_diff);
        let max = player.max_level[skill];
        world.max_skills_asked.push((p, skill as i32, max));
        let name = if skill == 1 {
            "defence".to_string()
        } else if skill == HITS {
            "hitpoints".to_string()
        } else {
            to_lower_case(world.skills.names[skill])
        };
        // An OpenPK world neither tells nor sounds a level gained (Skills.java:265).
        if world.config.custom.want_openpk_points {
            send_stat(world, p, skill)?;
            world.player_mut(p).appearance_changed = true;
            return Ok(());
        }
        // Skills.java:265-273: the live feed's row for the last levels before the limit, and another for the limit.
        let top = if world.config.game.skilling_exp_rate > 1.0 && !world.player(p).cache_bool("onexp_mode", false) {
            9
        } else {
            19
        };
        let username = world.player(p).username.clone();
        if new_level >= limit - top && new_level < limit {
            let line = format!("has achieved level-{new_level} in {name}!");
            world.game_log(Table::LiveFeeds, Some(p), None, &[&username, &line]);
        } else if new_level == limit {
            let line = format!("has achieved level-{new_level} in {name}, the maximum possible! Congratulations!");
            world.game_log(Table::LiveFeeds, Some(p), None, &[&username, &line]);
        }
        actions::sound(world, p, "advance")?;
        actions::message(world, p, &format!("@gre@You just advanced {level_diff} {name} level!"))?;
        let req = world.config.game.global_message_reading_total_level_req;
        let total = world.player(p).total_level();
        if (world.config.custom.want_global_chat || world.config.custom.want_global_friend)
            && total >= req
            && total.wrapping_sub(level_diff) < req
        {
            crate::player::friends::became_eligible_for_global_chat(world, p)?;
        }
        send_stat(world, p, skill)?;
        world.player_mut(p).appearance_changed = true;
    }
    Ok(())
}

/// `Skills.setLevel(skill, level, sendUpdate)` (Skills.java:106-122): never below 0, then SEND_STAT unless
/// `send_update` is off; a stat other than prayer and hits resyncs the stat restoration. A prayer's level set keeps
/// the drain's count, a deliberate deviation (design §2, U200).
pub fn set_level(world: &mut GameWorld, p: PlayerId, skill: usize, level: i32, send_update: bool) -> Result<(), Fault> {
    world.player_mut(p).level[skill] = level.max(0);
    if send_update {
        send_stat(world, p, skill)?;
    }
    if skill != PRAYER && skill != HITS {
        let now = world.game_time();
        world.player_mut(p).stat_restore.as_mut().ok_or_else(Fault::null_pointer)?.try_resync_stat(now);
    }
    Ok(())
}

/// Whether the player's client takes single stat updates (`ClientProfile.skillUpdatePacket`).
pub fn single_stat_updates(world: &GameWorld, p: PlayerId) -> bool {
    world.player(p).profile.skill_update_packet
}

/// `Skills.sendUpdate` (Skills.java:299-308): the one stat, or every stat to a client with no single stat update.
pub fn send_stat(world: &mut GameWorld, p: PlayerId, skill: usize) -> Result<(), Fault> {
    if !single_stat_updates(world, p) {
        return send_stats(world, p);
    }
    send_one_stat(world, p, skill)
}

/// `Outbound.Stat` of the skill as it stands.
pub fn send_one_stat(world: &mut GameWorld, p: PlayerId, skill: usize) -> Result<(), Fault> {
    let player = world.player(p);
    let stat = outbound::Stat {
        skill: skill as i32,
        current: player.level[skill],
        max: player.max_level[skill],
        xp: player.xp[skill],
    };
    actions::send(world, p, stat)
}

/// `Skills.sendUpdateAll` (Skills.java:317-320): every stat, `ActionSender.sendStats`.
pub fn send_stats(world: &mut GameWorld, p: PlayerId) -> Result<(), Fault> {
    let stats = crate::login::world_entry::stats(&world.config, world.player(p))?;
    actions::send(world, p, stats)
}

fn wears_crown_of_the_artisan(world: &GameWorld, p: PlayerId) -> bool {
    let player = world.player(p);
    player.equipment.iter().flatten().any(|i| i.id() == CROWN_OF_THE_ARTISAN)
        || player.inventory.iter().any(|i| i.wielded() && i.id() == CROWN_OF_THE_ARTISAN)
}
