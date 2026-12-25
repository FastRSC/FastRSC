//! game-data's Java tests, translated: `DataViewsTest`, `WorldProfileStartPointsTest`, `WorldProfileEventFeaturesTest`,
//! `ServerRulesTest` and `XmlTreeParityTest`. They read the server conf tree [`ServerConf::resolve`] finds, as the
//! Java tests do.

use std::path::PathBuf;

use fastrsc_game_data::data::npc_id;
use fastrsc_game_data::data_views;
use fastrsc_game_data::defs::{NpcDef, NpcDefs};
use fastrsc_game_data::geometry::Point;
use fastrsc_game_data::server_conf::ServerConf;
use fastrsc_game_data::server_properties::ServerProperties;
use fastrsc_game_data::server_rules::{
    CUSTOM_BANK_CAPACITY, F2P_BANK_CAPACITY, MEMBERS_BANK_CAPACITY, NpcBlocking, ServerRules, UNRESTRICTED,
};
use fastrsc_game_data::world_profile::{Feature, WorldProfile};

fn conf() -> ServerConf {
    ServerConf::resolve().expect("the server conf tree")
}

fn conf_file(world: &str) -> PathBuf {
    conf().server_dir().expect("the server's directory").join(format!("{world}.conf"))
}

fn rules(world: &str) -> ServerRules {
    WorldProfile::from_conf(&conf(), world).expect("the world's conf").rules().clone()
}

fn parse(lines: &[&str]) -> ServerRules {
    ServerRules::from(&ServerProperties::parse(lines))
}

fn temp_dir(name: &str) -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("game-data").join(name);
    if dir.exists() {
        std::fs::remove_dir_all(&dir).expect("the case's old directory");
    }
    std::fs::create_dir_all(&dir).expect("the case's directory");
    dir
}

mod data_views_test {
    use super::*;

    #[test]
    fn npc_respawn_scale_is_the_worlds_multiplier_whatever_its_tick() {
        let conf = conf();
        let scale = |w: &WorldProfile| data_views::npc_respawn_scale(&conf, w).expect("the scale");
        assert!((scale(WorldProfile::authentic()) - 1.0).abs() < 1e-9);
        assert!((scale(&WorldProfile::from_conf(&conf, "uranium").expect("uranium")) - 1.0).abs() < 1e-9);
        assert!((scale(&WorldProfile::from_conf(&conf, "rsccoleslaw").expect("coleslaw")) - 0.7).abs() < 1e-9);
    }

    #[test]
    fn npc_respawn_seconds_is_zero_only_for_never() {
        assert_eq!(0, data_views::respawn_seconds(0, 0.47));
        assert_eq!(1, data_views::respawn_seconds(1, 0.7));
        assert_eq!(57, data_views::respawn_seconds(82, 0.7));
    }
}

mod world_profile_start_points_test {
    use super::*;

    #[test]
    fn a_new_character_starts_on_tutorial_island_unless_it_arrives_in_lumbridge() {
        let conf = temp_dir("start-points-tutorial").join("w.conf");
        std::fs::write(&conf, "respawn_location_x: 130\nrespawn_location_y: 640\n").expect("written");
        let tutorial = WorldProfile::from_conf_file(&conf, &[]).expect("the conf");
        assert_eq!(Point::of(130, 640), tutorial.respawn());
        assert_eq!(Point::of(216, 744), tutorial.first_login());
        let lumbridge = WorldProfile::from_conf_file(&conf, &[("arrive_lumbridge", "true")]).expect("the conf");
        assert_eq!(Point::of(130, 640), lumbridge.first_login());
    }

    #[test]
    fn an_unset_respawn_is_the_servers_default() {
        let conf = temp_dir("start-points-default").join("w.conf");
        std::fs::write(&conf, "").expect("written");
        assert_eq!(Point::of(120, 648), WorldProfile::from_conf_file(&conf, &[]).expect("the conf").respawn());
        assert_eq!(Point::of(120, 648), WorldProfile::builder("b").build().respawn());
    }
}

mod world_profile_event_features_test {
    use super::*;

    fn from_file(world: &str, overrides: &[(&str, &str)]) -> WorldProfile {
        WorldProfile::from_conf_file(&conf_file(world), overrides).expect("the world's conf")
    }

    #[test]
    fn both_worlds_ship_every_event_off() {
        for world in ["uranium", "rsccoleslaw"] {
            let profile = from_file(world, &[]);
            assert!(!profile.has(Feature::MiceToMeetYou), "{world}");
            assert!(!profile.has(Feature::ABoneToPick), "{world}");
            assert!(!profile.has(Feature::ArmyOfObscurity), "{world}");
        }
    }

    #[test]
    fn only_coleslaw_loads_the_custom_quest_locs() {
        assert!(!from_file("uranium", &[]).has(Feature::CustomQuestsLocs));
        assert!(!WorldProfile::authentic().has(Feature::CustomQuestsLocs));
        assert!(from_file("rsccoleslaw", &[]).has(Feature::CustomQuestsLocs));
    }

    #[test]
    fn custom_quest_locs_need_location_data_two_as_well_as_the_switch() {
        assert!(
            !WorldProfile::builder("custom-quests-on-authentic-locs")
                .location_data(1)
                .enable(&[Feature::CustomQuests])
                .build()
                .has(Feature::CustomQuestsLocs)
        );
        assert!(
            WorldProfile::builder("custom")
                .location_data(2)
                .enable(&[Feature::CustomQuests])
                .build()
                .has(Feature::CustomQuestsLocs)
        );
        assert!(
            !WorldProfile::builder("claims-it")
                .location_data(2)
                .enable(&[Feature::CustomQuestsLocs])
                .build()
                .has(Feature::CustomQuestsLocs)
        );
    }

    #[test]
    fn overrides_turn_an_event_on_over_the_conf() {
        let events = from_file("rsccoleslaw", &[("a_bone_to_pick", "true"), ("army_of_obscurity", "true")]);
        assert!(events.has(Feature::ABoneToPick));
        assert!(events.has(Feature::ArmyOfObscurity));
        assert!(!events.has(Feature::MiceToMeetYou));
        assert!(events.has(Feature::CustomQuestsLocs));
        assert!(!from_file("rsccoleslaw", &[("want_custom_quests", "false")]).has(Feature::CustomQuestsLocs));
    }
}

mod server_rules_test {
    use super::*;

    #[test]
    fn uranium_and_coleslaw_differ_where_the_bot_plays_differently() {
        let uranium = rules("uranium");
        let coleslaw = rules("rsccoleslaw");

        assert_eq!(NpcBlocking::Aggressive, uranium.npc_blocking);
        assert_eq!(NpcBlocking::None, coleslaw.npc_blocking);

        assert!(uranium.fatigue);
        assert!(!coleslaw.fatigue);

        assert!(!uranium.equipment_tab);
        assert!(coleslaw.equipment_tab);

        assert!(!uranium.batching);
        assert!(coleslaw.batching);

        assert_eq!(MEMBERS_BANK_CAPACITY, uranium.bank_capacity);
        assert_eq!(CUSTOM_BANK_CAPACITY, coleslaw.bank_capacity);

        assert_eq!(2, uranium.max_pvp_melee_distance);
        assert_eq!(3, coleslaw.max_pvp_melee_distance);

        assert_eq!(640, uranium.game_tick_ms);
        assert_eq!(430, coleslaw.game_tick_ms);

        assert_eq!(1.0, uranium.npc_respawn_multiplier);
        assert_eq!(0.7, coleslaw.npc_respawn_multiplier);

        assert_eq!(1289, uranium.max_item_id);
        assert_eq!(UNRESTRICTED, coleslaw.max_item_id);

        assert_eq!(1.0, uranium.skilling_exp_rate);
        assert_eq!(2.0, coleslaw.skilling_exp_rate);

        assert!(coleslaw.custom_banks);
        assert!(!uranium.custom_banks);

        assert!(coleslaw.quick_bank);
        assert!(coleslaw.bank_notes);
        assert!(coleslaw.drop_x);
        assert!(coleslaw.quick_trade);
        assert!(coleslaw.post_quest_regions_open);
        assert!(!uranium.quick_bank);
        assert!(!uranium.bank_notes);
        assert!(!uranium.drop_x);
        assert!(!uranium.quick_trade);
        assert!(!uranium.post_quest_regions_open);
    }

    #[test]
    fn authentic_carries_uraniums_rules() {
        assert_eq!(&rules("uranium"), WorldProfile::authentic().rules());
        // Java's assertSame: here the profile holds its own copy.
        assert_eq!(ServerRules::uranium(), WorldProfile::authentic().rules());
    }

    #[test]
    fn wield_rules_per_world() {
        for world in ["uranium", "rsccoleslaw"] {
            let r = rules(world);
            assert!(!r.no_level_requirement_wield, "{world}");
            assert!(!r.equip_quest_items_without_quests, "{world}");
            assert!(!r.strict_check_all, "{world}");
            assert!(!r.strict_poisoned_dart_check, "{world}");
            assert!(!r.strict_poisoned_knife_check, "{world}");
            assert!(!r.strict_poisoned_spear_check, "{world}");
        }
        assert!(!rules("uranium").form_fitting_chainmail);
        assert!(rules("rsccoleslaw").form_fitting_chainmail);
        assert!(!rules("uranium").combat_odyssey);
        assert!(rules("rsccoleslaw").combat_odyssey);

        let none = parse(&[]);
        assert!(none.strict_check_all && none.strict_poisoned_dart_check);
        assert!(none.strict_poisoned_knife_check && none.strict_poisoned_spear_check);
        assert!(!parse(&["form_fitting_chainmail: true"]).form_fitting_chainmail, "only with custom_sprites");
    }

    #[test]
    fn kbd_rare_drop_table_per_world() {
        assert!(!rules("uranium").kbd_rare_drop_table);
        assert!(rules("rsccoleslaw").kbd_rare_drop_table);
        assert!(!parse(&[]).kbd_rare_drop_table);
        assert!(!parse(&["custom_sprites: true"]).kbd_rare_drop_table, "the table is built with custom quests");
        assert!(parse(&["custom_sprites: true", "want_custom_quests: true"]).kbd_rare_drop_table);
        assert!(
            !parse(&["custom_sprites: true", "want_custom_quests: true", "want_openpk_points: true"])
                .kbd_rare_drop_table,
            "OpenPK rolls its own tables instead"
        );
    }

    #[test]
    fn bank_capacity_follows_the_servers_derivation() {
        assert_eq!(F2P_BANK_CAPACITY, parse(&["member_world: false", "want_custom_banks: true"]).bank_capacity);
        assert_eq!(MEMBERS_BANK_CAPACITY, parse(&["member_world: true"]).bank_capacity);
        assert_eq!(CUSTOM_BANK_CAPACITY, parse(&["want_custom_banks: true"]).bank_capacity);
    }

    #[test]
    fn an_npc_blocking_mode_the_server_does_not_know_blocks_nothing() {
        assert_eq!(NpcBlocking::All, parse(&["npc_blocking: 4"]).npc_blocking);
        assert_eq!(NpcBlocking::None, parse(&["npc_blocking: 7"]).npc_blocking);
    }

    #[test]
    fn each_npc_blocking_mode_blocks_what_the_server_blocks() {
        let conf = conf();
        let defs =
            NpcDefs::load(Some(&conf.defs().join("NpcDefs.json")), Some(&conf.defs().join("NpcDefsCustom.json")))
                .expect("the NPC defs");
        let mugger = defs.get(npc_id::MUGGER).expect("the mugger");
        let unicorn = defs.get(npc_id::UNICORN).expect("the unicorn");
        let banker = defs.get(npc_id::BANKER).expect("the banker");
        assert!(mugger.aggressive && mugger.attackable, "premise: the mugger is aggressive");
        assert!(unicorn.attackable && !unicorn.aggressive, "premise: the unicorn is passive");
        assert!(!(banker.attackable || banker.aggressive), "premise: the banker is neither");
        let below = mugger.combat_level * 2;
        let above = mugger.combat_level * 2 + 1;
        let all: [Option<&NpcDef>; 4] = [Some(mugger), Some(unicorn), Some(banker), None];

        for d in all {
            assert!(!NpcBlocking::None.blocks(d, below), "Coleslaw's 0: nothing blocks");
        }

        assert!(NpcBlocking::AggressiveToLevel.blocks(Some(mugger), below));
        assert!(!NpcBlocking::AggressiveToLevel.blocks(Some(mugger), above));
        assert!(NpcBlocking::AggressiveToLevel.blocks(Some(mugger), 0), "an unknown level is below it");
        assert!(!NpcBlocking::AggressiveToLevel.blocks(Some(unicorn), 3));

        assert!(NpcBlocking::Aggressive.blocks(Some(mugger), above), "Uranium's 2: level plays no part");
        assert!(!NpcBlocking::Aggressive.blocks(Some(unicorn), 3));
        assert!(!NpcBlocking::Aggressive.blocks(Some(banker), 3));
        assert!(!NpcBlocking::Aggressive.blocks(None, 3));

        assert!(NpcBlocking::Attackable.blocks(Some(mugger), above));
        assert!(NpcBlocking::Attackable.blocks(Some(unicorn), above));
        assert!(!NpcBlocking::Attackable.blocks(Some(banker), 3));

        for d in all {
            assert!(NpcBlocking::All.blocks(d, above), "4: every NPC blocks");
        }
    }

    #[test]
    fn every_negative_ceiling_is_none() {
        assert_eq!(UNRESTRICTED, parse(&["restrict_item_id: -5"]).max_item_id);
        assert_eq!(UNRESTRICTED, parse(&["restrict_scenery_id: -2"]).max_scenery_id);
    }
}

/// `XmlTreeParityTest`: the JDK's StAX reader is Java's alone, so its trees and its tele points are the ones
/// `tests/java/XmlTreeVectors.java` froze from the same conf tree.
mod xml_tree_parity_test {
    use std::collections::BTreeMap;
    use std::path::Path;

    use fastrsc_game_data::defs::object_tele_points;
    use fastrsc_game_data::defs::xml_tree::XmlTree;
    use sha2::{Digest, Sha256};

    use super::conf;

    const VECTORS: &str = include_str!("vectors/xml_tree.txt");

    /// `XmlTreeVectors.canonical`: each name and text by its length in UTF-8 bytes, then its children.
    fn canonical(t: &XmlTree, out: &mut String) {
        out.push_str(&format!("{}:{}{}:{}{}(", t.name.len(), t.name, t.text().len(), t.text(), t.children().len()));
        for c in t.children() {
            canonical(c, out);
        }
        out.push(')');
    }

    fn count(t: &XmlTree) -> usize {
        1 + t.children().iter().map(count).sum::<usize>()
    }

    fn xmls(dir: &Path, root: &Path, out: &mut Vec<String>) {
        for e in std::fs::read_dir(dir).expect("the defs directory") {
            let p = e.expect("an entry").path();
            if p.is_dir() {
                xmls(&p, root, out);
            } else if p.to_string_lossy().ends_with(".xml") {
                out.push(p.strip_prefix(root).expect("under defs").to_string_lossy().into_owned());
            }
        }
    }

    #[test]
    fn every_conf_xml_parses_as_stax_did() {
        let defs = conf().defs();
        let mut files = Vec::new();
        xmls(&defs, &defs, &mut files);
        files.sort();
        assert!(files.len() > 20, "the conf tree's XMLs: {}", files.len());
        let want: BTreeMap<&str, (usize, &str)> = VECTORS
            .lines()
            .filter_map(|l| l.strip_prefix("tree "))
            .map(|l| {
                let [f, n, sha] = l.split(' ').collect::<Vec<_>>()[..] else { panic!("{l}") };
                (f, (n.parse().expect(n), sha))
            })
            .collect();
        assert_eq!(want.keys().copied().collect::<Vec<_>>(), files, "the XMLs StAX read");
        for f in &files {
            let tree = XmlTree::parse_file(&defs.join(f)).expect(f);
            let mut c = String::new();
            canonical(&tree, &mut c);
            let sha: String = Sha256::digest(c.as_bytes()).iter().map(|b| format!("{b:02x}")).collect();
            assert_eq!(want[f.as_str()], (count(&tree), sha.as_str()), "{f}");
        }
    }

    #[test]
    fn teleport_points_read_as_the_stax_loop_read_them() {
        let parsed = object_tele_points::load(&conf().extras().join("ObjectTelePoints.xml")).expect("the points");
        assert!(parsed.len() > 10, "overrides: {}", parsed.len());
        let got: Vec<String> =
            parsed.iter().map(|p| format!("{} {} {} {} {}", p.x, p.y, p.dest_x, p.dest_y, p.command)).collect();
        let want: Vec<&str> = VECTORS.lines().filter_map(|l| l.strip_prefix("point ")).collect();
        assert_eq!(want, got);
    }
}
