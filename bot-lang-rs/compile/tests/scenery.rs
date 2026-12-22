//! `bot.nearestScenery` finds only scenery a player acts on: a def written in place that none acts on in either realm
//! (its commands WalkTo and Examine) is refused where it is written.

use bot_lang_compile::{Files, compile};

fn errors(body: &str) -> Vec<(String, String)> {
    let src = format!("export function onTick(): Action {{\n    return {body} ? done() : idle();\n}}\n");
    let files: Files = [("main.ts".to_owned(), src.clone())].into();
    match compile(&files, "main.ts") {
        Ok(_) => Vec::new(),
        Err(e) => e.into_iter().map(|e| (src[e.at as usize..e.end as usize].to_owned(), e.message)).collect(),
    }
}

#[test]
fn scenery_no_player_acts_on_is_refused_where_it_is_written() {
    let range = "SceneryId.RANGE has no command but WalkTo and Examine: bot.nearestScenery finds only scenery a player \
                 acts on.";
    assert_eq!(errors("bot.nearestScenery(SceneryId.RANGE)"), [("SceneryId.RANGE".to_owned(), range.to_owned())]);
    assert_eq!(
        errors("bot.nearestScenery([SceneryId.TREE_WILLOW, SceneryId.RANGE])"),
        [("SceneryId.RANGE".to_owned(), range.to_owned())]
    );
    assert_eq!(errors("bot.nearestScenery(SceneryId.TREE_WILLOW)"), []);
    assert_eq!(errors("bot.nearestScenery([SceneryId.STALL_BAKERS, SceneryId.FLAX])"), []);
    assert_eq!(errors("bot.nearestScenery(SceneryId.TREE_WILLOW, {command: \"Chop\"})"), []);
    assert_eq!(errors("bot.sceneryAt(1, 2, SceneryId.RANGE)"), [], "sceneryAt finds any");
    assert_eq!(
        errors("bot.nearestScenery(SceneryDef.byId(11))"),
        [("SceneryDef.byId(11)".to_owned(), range.to_owned())]
    );
    assert_eq!(errors("bot.nearestScenery(SceneryDef.byId(bot.x))"), [], "a lookup is the host's to answer");
}
