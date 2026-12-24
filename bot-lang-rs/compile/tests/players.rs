//! `bot.players`' filters are written in place, alone or after the names, as the host takes them.

use bot_lang_compile::{Files, compile};

fn errors(body: &str) -> Vec<(String, String)> {
    let src = format!("export function onTick(): Action {{\n    return {body}.length > 0 ? done() : idle();\n}}\n");
    let files: Files = [("main.ts".to_owned(), src.clone())].into();
    match compile(&files, "main.ts") {
        Ok(_) => Vec::new(),
        Err(e) => e.into_iter().map(|e| (src[e.at as usize..e.end as usize].to_owned(), e.message)).collect(),
    }
}

#[test]
fn the_filters_are_written_in_place_alone_or_after_the_names() {
    assert_eq!(errors("bot.players({skulled: true, maxDistance: 5, sort: \"distance\", limit: 3})"), []);
    assert_eq!(errors("bot.players([\"Zezima\"], {attackable: true})"), []);
    assert_eq!(errors("bot.players()"), []);
    assert_eq!(errors("bot.players([\"Zezima\"])"), []);
    let e = errors("bot.players({skull: true})");
    assert_eq!(e.len(), 1, "{e:?}");
    assert_eq!(e[0].0, "skull");
    assert!(e[0].1.starts_with("bot.players has no option skull"), "{}", e[0].1);
    let e = errors("bot.players({skulled: true, skulled: false})");
    assert_eq!(e.first().map(|e| e.1.as_str()), Some("skulled is given twice."));
}
