//! What src/types.rs refuses of numbers, strings and booleans: each error at its code, in its file.

use bot_lang_compile::{Files, compile};

/// The errors, each as its file, the code it points at, and its message; none when it compiles.
fn errors(fs: &[(&str, &str)]) -> Vec<(String, String, String)> {
    let files: Files = fs.iter().map(|(p, t)| ((*p).to_owned(), (*t).to_owned())).collect();
    let Err(errors) = compile(&files, fs[0].0) else { return Vec::new() };
    errors
        .iter()
        .map(|e| {
            let src: Vec<u16> = files[&e.file].encode_utf16().collect();
            (e.file.clone(), String::from_utf16_lossy(&src[e.at as usize..e.end as usize]), e.message.clone())
        })
        .collect()
}

/// `use`, the condition onTick tests, after `decls`, in one file.
fn alone(decls: &str, cond: &str) -> Vec<(String, String, String)> {
    let main = format!("{decls}\nexport function onTick(): Action {{\n    return {cond} ? idle() : done();\n}}\n");
    errors(&[("main.ts", &main)])
}

fn one(file: &str, code: &str, message: &str) -> Vec<(String, String, String)> {
    vec![(file.to_owned(), code.to_owned(), message.to_owned())]
}

#[test]
fn an_imported_functions_return_type_is_checked_where_it_is_used() {
    let count = "let runs = 0;\nexport function counted(): string {\n    runs += 1;\n    return runs + \"\";\n}\n";
    let main = "import {counted} from \"./count\";\nexport function onTick(): Action {\n    return counted() > 0 ? idle() : done();\n}\n";
    assert_eq!(
        errors(&[("main.ts", main), ("count.ts", count)]),
        one("main.ts", "counted() > 0", "`>` compares two numbers or two strings, not a string and a number.")
    );
    // Inferred, as TypeScript infers it, from what it returns.
    let inferred = "export function counted() {\n    return \"1\";\n}\n";
    assert_eq!(errors(&[("main.ts", main), ("count.ts", inferred)]).len(), 1);
    let number = "export function counted(): number {\n    return 1;\n}\n";
    assert_eq!(errors(&[("main.ts", main), ("count.ts", number)]), vec![]);
}

#[test]
fn operators_take_the_kinds_typescript_lets_them() {
    let word = "const word = \"a\";";
    assert_eq!(alone(word, "word * 2 > 0"), one("main.ts", "word * 2", "`*` takes numbers, not a string."));
    assert_eq!(alone(word, "-word > 0"), one("main.ts", "-word", "`-` takes numbers, not a string."));
    assert_eq!(
        alone("const yes = true;", "yes + 1 > 0"),
        one("main.ts", "yes + 1", "`+` adds numbers or joins strings, not a boolean.")
    );
    assert_eq!(
        alone("const n = 1;", "n == \"1\""),
        one("main.ts", "n == \"1\"", "A number is never equal to a string.")
    );
    assert_eq!(alone(word, "word + 1 == \"a1\""), vec![]);
    assert_eq!(alone(word, "word < \"b\""), vec![]);
    assert_eq!(
        alone(word, "Math.floor(word) > 0"),
        one("main.ts", "word", "`Math.floor` takes numbers, not a string.")
    );
    assert_eq!(alone(word, "word.length > 0 && word.includes(\"a\")"), vec![]);
    assert_eq!(alone(word, "word.distance > 0"), one("main.ts", "word.distance", "A string has no `distance`."));
}

#[test]
fn the_bot_apis_types_are_its_declarations() {
    assert_eq!(
        alone("const word = \"a\";", "bot.x > word"),
        one("main.ts", "bot.x > word", "`>` compares two numbers or two strings, not a number and a string.")
    );
    assert_eq!(
        alone("", "bot.inCombat == 0"),
        one("main.ts", "bot.inCombat == 0", "A boolean is never equal to a number.")
    );
    assert_eq!(
        alone("", "bot.reachable(\"1\", 2)"),
        one("main.ts", "\"1\"", "bot.reachable takes a number here: this is a string.")
    );
    let walk = "export function onTick(): Action {\n    return bot.walk(1, \"2\");\n}\n";
    assert_eq!(
        errors(&[("main.ts", walk)]),
        one("main.ts", "\"2\"", "bot.walk takes a number here: this is a string.")
    );
}

#[test]
fn a_value_goes_where_its_type_is_declared() {
    let set = "let n = 0;\nfunction set(): boolean {\n    n = \"1\";\n    return true;\n}\n";
    assert_eq!(alone(set, "set()"), one("main.ts", "\"1\"", "`n` is a number: this is a string."));
    let add = "let n = 0;\nfunction add(): boolean {\n    n += \"1\";\n    return true;\n}\n";
    assert_eq!(alone(add, "add()"), one("main.ts", "\"1\"", "`n` is a number: this is a string."));
    let joined = "let s = \"a\";\nfunction add(): boolean {\n    s += 1;\n    return true;\n}\n";
    assert_eq!(alone(joined, "add()"), vec![]);
    let half = "function half(n: number): number {\n    return n / 2;\n}\n";
    assert_eq!(alone(half, "half(\"2\") > 0"), one("main.ts", "\"2\"", "half's `n` is a number: this is a string."));
    let ret = "function half(n: number): number {\n    return \"2\";\n}\n";
    assert_eq!(alone(ret, "half(2) > 0"), one("main.ts", "\"2\"", "half returns a number: this is a string."));
    assert_eq!(
        alone("const n: number = \"1\";", "n > 0"),
        one("main.ts", "\"1\"", "`n` is a number: this is a string.")
    );
    // A constant is its value's type, as TypeScript narrows it.
    assert_eq!(alone("const n: number | string = \"1\";", "n > 0").len(), 1);
    // What it cannot tell it leaves to TypeScript.
    let either = "function either(): number | string {\n    return \"1\";\n}\n";
    assert_eq!(alone(either, "either() > 0"), vec![]);
}

#[test]
fn a_packet_call_is_called_by_its_name_with_its_fields() {
    let e = |body: &str| {
        let mut files = Files::new();
        files.insert("main.ts".into(), format!("export function onTick(): Action {{ {body} }}\n"));
        compile(&files, "main.ts").err().map(|es| es.into_iter().map(|e| e.message).collect::<Vec<_>>())
    };
    assert_eq!(e("return bot.packet.nope();"), Some(vec!["bot.packet has no nope.".to_owned()]));
    assert_eq!(e("const f = bot.packet.chat; return idle();"), Some(vec!["Call bot.packet.chat(…).".to_owned()]));
    assert_eq!(
        e("const p = bot.packet; return idle();"),
        Some(vec!["Call a command of bot.packet, as bot.packet.bankDeposit(item, amount).".to_owned()])
    );
    assert_eq!(e("return bot.packet.chat();"), Some(vec!["bot.packet.chat takes 1 argument.".to_owned()]));
    assert_eq!(
        e("return bot.packet.chat(5);"),
        Some(vec!["bot.packet.chat takes a string here: this is a number.".to_owned()])
    );
    assert_eq!(
        e("bot.packet.chat(\"hi\"); return idle();"),
        Some(vec!["bot.packet.chat(…) does nothing unless returned: return it.".to_owned()])
    );
    assert_eq!(e("return [bot.packet.chat(\"hi\"), bot.packet.walk(1, 2, [[1, 0]])];"), None);
}

#[test]
fn a_string_literal_is_one_of_the_strings_its_declared_type_takes() {
    let call =
        |arg: &str| errors(&[("main.ts", &format!("export function onTick(): Action {{\n    return {arg};\n}}\n"))]);
    assert_eq!(
        call("bot.setCombatStyle(\"Agressive\")"),
        one("main.ts", "\"Agressive\"", "\"Agressive\" is no CombatStyle: did you mean \"Aggressive\"?")
    );
    assert_eq!(call("bot.setCombatStyle(\"Aggressive\")"), vec![]);
    // In the objects and lists of a declared type: a loadout's bands' items, one or many.
    let typo = one("main.ts", "\"Lobstr\"", "\"Lobstr\" is no ItemName: did you mean \"Lobster\"?");
    assert_eq!(call("bot.ensureLoadout({items: [{item: \"Lobstr\", min: 1}]}) ?? idle()"), typo);
    assert_eq!(call("bot.ensureLoadout({items: [{item: [\"Shark\", \"Lobstr\"], min: 1}]}) ?? idle()"), typo);
    assert_eq!(call("bot.ensureLoadout({items: [], fill: {item: \"Lobstr\"}}) ?? idle()"), typo);
    assert_eq!(call("bot.ensureLoadout({items: [{item: [\"Shark\", \"Lobster\"], target: 2}]}) ?? idle()"), vec![]);
    // A name several defs share: the item is named by its constant.
    let shared = call("bot.ensureLoadout({items: [{item: \"Cabbage\", min: 1}]}) ?? idle()");
    assert_eq!(shared.len(), 1);
    assert!(shared[0].2.starts_with("2 items are named \"Cabbage\": name one by its ItemId, ItemId."), "{shared:?}");
    // Where a script declares the type, a variable's, a parameter's or a return's.
    let declared = "const loadout: Loadout = {items: [{item: \"Lobstr\", min: 1}]};\nexport function onTick(): Action {\n    return bot.ensureLoadout(loadout) ?? idle();\n}\n";
    assert_eq!(errors(&[("main.ts", declared)]), typo);
    let param = "function fight(style: CombatStyle): Action {\n    return bot.setCombatStyle(style);\n}\nexport function onTick(): Action {\n    return fight(bot.inCombat ? \"Accurate\" : \"Defense\");\n}\n";
    assert_eq!(
        errors(&[("main.ts", param)]),
        one("main.ts", "\"Defense\"", "\"Defense\" is no CombatStyle: did you mean \"Defensive\"?")
    );
    let ret = "function style(): CombatStyle {\n    return \"Controled\";\n}\nexport function onTick(): Action {\n    return bot.setCombatStyle(style());\n}\n";
    assert_eq!(
        errors(&[("main.ts", ret)]),
        one("main.ts", "\"Controled\"", "\"Controled\" is no CombatStyle: did you mean \"Controlled\"?")
    );
    let inline = "let mode: \"fish\" | \"cook\" = \"fish\";\nfunction cook(): boolean {\n    mode = \"cok\";\n    return true;\n}\n";
    assert_eq!(
        alone(inline, "cook()"),
        one("main.ts", "\"cok\"", "\"cok\" is none of the strings declared here: did you mean \"cook\"?")
    );
    // What it cannot tell it leaves to TypeScript: a script's own type, a type parameter, a computed string.
    let own = "type Style = string;\nconst style: Style = \"Agressive\";\nexport function onTick(): Action {\n    return idle();\n}\n";
    assert_eq!(errors(&[("main.ts", own)]), vec![]);
    let shadow = "type CombatStyle = string;\nconst style: CombatStyle = \"Agressive\";\nexport function onTick(): Action {\n    return idle();\n}\n";
    assert_eq!(errors(&[("main.ts", shadow)]), vec![]);
    let computed = "const name = \"Lobstr\";\nexport function onTick(): Action {\n    return bot.ensureLoadout({items: [{item: name, min: 1}]}) ?? idle();\n}\n";
    assert_eq!(errors(&[("main.ts", computed)]), vec![]);
}

#[test]
fn a_name_of_a_set_is_checked_where_the_set_is_declared() {
    // Compared with a fact of that type.
    let realm = "export function onTick(): Action {\n    return bot.realm == \"kimchy\" ? idle() : done();\n}\n";
    assert_eq!(
        errors(&[("main.ts", realm)]),
        one("main.ts", "\"kimchy\"", "\"kimchy\" is no Realm: did you mean \"kimchi\"?")
    );
    let switch = "export function onTick(): Action {\n    switch (bot.combatStyle) {\n        case \"Agressive\":\n            return idle();\n    }\n    return done();\n}\n";
    assert_eq!(
        errors(&[("main.ts", switch)]),
        one("main.ts", "\"Agressive\"", "\"Agressive\" is no CombatStyle: did you mean \"Aggressive\"?")
    );
    // scriptConfig's: a realm (as its own check has it), a skill's name as a key, a quest's.
    let config = |lab: &str| {
        let main = format!(
            "export const scriptConfig: ScriptConfig = {lab};\nexport function onTick(): Action {{\n    return idle();\n}}\n"
        );
        errors(&[("main.ts", &main)])
    };
    assert_eq!(
        config("{realms: [\"kimchy\"]}"),
        one("main.ts", "\"kimchy\"", "A realm is one of \"radium\", \"kimchi\".")
    );
    assert_eq!(
        config("{lab: {start: {x: 1, y: 2}, stats: {Hit: 10}}}"),
        one("main.ts", "Hit", "\"Hit\" is no Skill: did you mean \"Hits\"?")
    );
    assert_eq!(
        config("{lab: {start: {x: 1, y: 2}, quests: {all: \"done\", \"Cooks Assistant\": 1}}}"),
        one(
            "main.ts",
            "\"Cooks Assistant\"",
            "\"Cooks Assistant\" is no key of QuestNames: did you mean \"Cook's assistant\"?"
        )
    );
    assert_eq!(
        config("{lab: {start: {x: 1, y: 2}, quests: \"done\", stats: {Hits: 10}, kimchi: {stats: {Runecraft: 5}}}}"),
        vec![]
    );
}
