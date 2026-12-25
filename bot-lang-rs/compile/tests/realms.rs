//! What src/realms.rs refuses: a name a realm has not, in code that runs on that realm; each error at the name.

use bot_lang_compile::{Files, check, compile};

fn files(fs: &[(&str, &str)]) -> Files {
    fs.iter().map(|(p, t)| ((*p).to_owned(), (*t).to_owned())).collect()
}

/// The errors of the program of `fs[0]`, each as its file, the code it points at, and its message.
fn errors(fs: &[(&str, &str)]) -> Vec<(String, String, String)> {
    let files = files(fs);
    let Err(errors) = compile(&files, fs[0].0) else { return Vec::new() };
    said(&files, errors)
}

fn said(files: &Files, errors: Vec<bot_lang_compile::CompileError>) -> Vec<(String, String, String)> {
    errors
        .iter()
        .map(|e| {
            let src: Vec<u16> = files[&e.file].encode_utf16().collect();
            (e.file.clone(), String::from_utf16_lossy(&src[e.at as usize..e.end as usize]), e.message.clone())
        })
        .collect()
}

/// A script whose onTick's body is `body`, after `top`.
fn script(top: &str, body: &str) -> String {
    format!("{top}\nexport function onTick(): Action {{\n{body}\n}}\n")
}

fn alone(top: &str, body: &str) -> Vec<(String, String, String)> {
    errors(&[("main.ts", &script(top, body))])
}

fn one(file: &str, code: &str, message: &str) -> Vec<(String, String, String)> {
    vec![(file.to_owned(), code.to_owned(), message.to_owned())]
}

const AXE: &str = "ItemId.DRAGON_WOODCUTTING_AXE";
const ON_RADIUM: &str = "DRAGON_WOODCUTTING_AXE is Kimchi only; this runs on Radium.";

#[test]
fn a_kimchi_name_unguarded_is_an_error_at_the_name() {
    assert_eq!(
        alone("", &format!("    return bot.count({AXE}) > 0 ? idle() : done();")),
        one("main.ts", AXE, ON_RADIUM)
    );
    assert_eq!(
        alone("", "    return bot.level(\"Runecraft\") > 1 ? idle() : done();"),
        one("main.ts", "\"Runecraft\"", "\"Runecraft\" is Kimchi only; this runs on Radium.")
    );
    // The top level runs on every realm.
    assert_eq!(alone(&format!("const axe: Items = [{AXE}];"), "    return idle();"), one("main.ts", AXE, ON_RADIUM));
    assert_eq!(
        alone("", "    return bot.count(ItemDef.byName(\"Dragon Woodcutting Axe\")) > 0 ? idle() : done();").len(),
        1
    );
}

#[test]
fn a_test_of_bot_realm_guards_what_it_tests_for() {
    let n = format!("bot.count({AXE}) > 0");
    let guarded = [
        format!("    if (bot.realm == \"kimchi\") return {n} ? idle() : done();\n    return idle();"),
        format!("    if (bot.realm === \"radium\") return idle();\n    else return {n} ? idle() : done();"),
        format!("    if (bot.realm !== \"kimchi\") return idle();\n    return {n} ? idle() : done();"),
        format!(
            "    if (!(bot.realm == \"kimchi\")) {{\n        return idle();\n    }}\n    return {n} ? idle() : done();"
        ),
        format!("    return bot.realm == \"kimchi\" && {n} ? idle() : done();"),
        format!("    return bot.realm != \"kimchi\" || {n} ? idle() : done();"),
        format!("    return \"kimchi\" == bot.realm ? ({n} ? idle() : done()) : idle();"),
        format!("    return bot.realm == \"radium\" ? idle() : {n} ? idle() : done();"),
        format!(
            "    switch (bot.realm) {{\n        case \"kimchi\":\n            return {n} ? idle() : done();\n        default:\n            \
             return idle();\n    }}"
        ),
        format!(
            "    switch (bot.realm) {{\n        case \"radium\":\n            return idle();\n        default:\n            \
             return {n} ? idle() : done();\n    }}"
        ),
        format!("    const realm = bot.realm;\n    return realm == \"kimchi\" && {n} ? idle() : done();"),
    ];
    for body in &guarded {
        assert_eq!(alone("", body), vec![], "{body}");
    }
    let unguarded = [
        format!("    return bot.realm == \"radium\" ? ({n} ? idle() : done()) : idle();"),
        format!("    if (bot.realm == \"kimchi\") return idle();\n    return {n} ? idle() : done();"),
        format!("    return bot.realm == \"kimchi\" || {n} ? idle() : done();"),
        format!(
            "    switch (bot.realm) {{\n        case \"kimchi\":\n            return idle();\n        default:\n            \
             return {n} ? idle() : done();\n    }}"
        ),
        format!(
            "    switch (bot.realm) {{\n        case \"radium\":\n        case \"kimchi\":\n            return {n} ? idle() : \
             done();\n    }}\n    return idle();"
        ),
        format!(
            "    let realm = bot.realm;\n    realm = \"kimchi\";\n    return realm == \"kimchi\" && {n} ? idle() : done();"
        ),
    ];
    for body in &unguarded {
        assert_eq!(alone("", body), one("main.ts", AXE, ON_RADIUM), "{body}");
    }
    // The user's: the wrong branch.
    let wrong = format!("const dragonAxe: Items =\n    bot.realm == \"radium\" ? [{AXE}] : [];");
    assert_eq!(alone(&wrong, "    return idle();"), one("main.ts", AXE, ON_RADIUM));
}

#[test]
fn a_function_runs_on_the_realms_of_its_calls() {
    let helper = format!("function axe(): boolean {{\n    return bot.count({AXE}) > 0;\n}}");
    assert_eq!(alone(&helper, "    return bot.realm == \"kimchi\" && axe() ? idle() : done();"), vec![]);
    // Never called, it never runs.
    assert_eq!(alone(&helper, "    return idle();"), vec![]);
    assert_eq!(
        alone(&helper, "    if (bot.realm == \"kimchi\" && axe()) return idle();\n    return axe() ? idle() : done();"),
        one("main.ts", AXE, "DRAGON_WOODCUTTING_AXE is Kimchi only; this runs on Radium (via axe(…) at main.ts:6).")
    );
    let twice = format!("function twice(): boolean {{\n    return axe();\n}}\n{helper}");
    assert_eq!(alone(&twice, "    return bot.realm == \"kimchi\" && twice() ? idle() : done();"), vec![]);
    assert_eq!(
        alone(&twice, "    return twice() ? idle() : done();"),
        one("main.ts", AXE, "DRAGON_WOODCUTTING_AXE is Kimchi only; this runs on Radium (via axe(…) at main.ts:2).")
    );
}

#[test]
fn across_files_the_error_is_at_the_name_and_says_the_script_and_the_call() {
    let lib = format!("export function axe(): boolean {{\n    return bot.count({AXE}) > 0;\n}}\n");
    let main = |body: &str| script("import {axe} from \"./lib/axe\";", body);
    assert_eq!(
        errors(&[
            ("main.ts", &main("    return bot.realm == \"kimchi\" && axe() ? idle() : done();")),
            ("lib/axe.ts", &lib)
        ]),
        vec![]
    );
    assert_eq!(
        errors(&[("main.ts", &main("    return axe() ? idle() : done();")), ("lib/axe.ts", &lib)]),
        one(
            "lib/axe.ts",
            AXE,
            "DRAGON_WOODCUTTING_AXE is Kimchi only; main.ts runs this on Radium (via axe(…) at main.ts:3)."
        )
    );
}

#[test]
fn a_script_of_kimchi_alone_uses_its_names_unguarded() {
    let body = format!("    return bot.count({AXE}) > 0 ? idle() : done();");
    assert_eq!(alone("export const scriptConfig = {realms: [\"kimchi\"]};", &body), vec![]);
    assert_eq!(alone("export const scriptConfig = {realms: [\"radium\", \"kimchi\"]};", &body).len(), 1);
    assert_eq!(alone("export const scriptConfig = {};", &body).len(), 1);
    // Another script's realms are its own.
    let other = ("other.ts", "export const scriptConfig = {realms: [\"kimchi\"]};\nexport const AXES = 1;\n");
    let main = script("import {AXES} from \"./other\";", &body);
    assert_eq!(errors(&[("main.ts", &main), other]).len(), 1);
}

#[test]
fn a_library_is_checked_against_each_script_that_imports_it() {
    let lib = format!("export function axe(): boolean {{\n    return bot.count({AXE}) > 0;\n}}\n");
    let user = |top: &str| {
        script(&format!("{top}\nimport {{axe}} from \"../lib/axe\";"), "    return axe() ? idle() : done();")
    };
    let kimchi = user("export const scriptConfig = {realms: [\"kimchi\"]};");
    let both = user("export const scriptConfig = {};");
    let fs = files(&[("scripts/k.ts", &kimchi), ("scripts/b.ts", &both), ("lib/axe.ts", &lib)]);
    assert_eq!(compile(&fs, "scripts/k.ts").err(), None);
    assert_eq!(
        said(&fs, check(&fs, "lib/axe.ts")),
        one(
            "lib/axe.ts",
            AXE,
            "DRAGON_WOODCUTTING_AXE is Kimchi only; scripts/b.ts runs this on Radium (via axe(…) at scripts/b.ts:4)."
        )
    );
    let alone = files(&[("scripts/k.ts", &kimchi), ("lib/axe.ts", &lib)]);
    assert_eq!(check(&alone, "lib/axe.ts"), vec![]);
    let unused = files(&[("lib/axe.ts", &lib)]);
    assert_eq!(check(&unused, "lib/axe.ts"), vec![]);
}

#[test]
fn script_config_gives_a_realms_names_in_its_block() {
    let lab = |lab: &str| {
        alone(&format!("export const scriptConfig = {{lab: {{start: {{x: 1, y: 2}}, {lab}}}}};"), "    return idle();")
    };
    let item = format!("[{{item: {AXE}, amount: 1}}]");
    assert_eq!(lab(&format!("kimchi: {{bank: {item}}}")), vec![]);
    assert_eq!(
        lab(&format!("bank: {item}")),
        one("main.ts", AXE, "DRAGON_WOODCUTTING_AXE is Kimchi only; this sets up Radium too: give it in lab.kimchi.")
    );
    assert_eq!(lab(&format!("radium: {{bank: {item}}}")).len(), 1);
    assert_eq!(lab("kimchi: {stats: {Runecraft: 5}}"), vec![]);
    assert_eq!(lab("stats: {Runecraft: 5}").len(), 1);
    let kimchi =
        format!("export const scriptConfig = {{realms: [\"kimchi\"], lab: {{start: {{x: 1, y: 2}}, bank: {item}}}}};");
    assert_eq!(alone(&kimchi, "    return idle();"), vec![]);
    // Spread from another file's, where its block is not this one's.
    let base = format!("export const scriptConfig = {{lab: {{start: {{x: 1, y: 2}}, kimchi: {{bank: {item}}}}}}};\n");
    let main = script(
        "import {scriptConfig as base} from \"./base\";\nexport const scriptConfig = {lab: {...base.lab}};",
        "    return idle();",
    );
    assert_eq!(errors(&[("main.ts", &main), ("base.ts", &base)]), vec![]);
    let main = script(
        "import {scriptConfig as base} from \"./base\";\nexport const scriptConfig = {lab: {start: {x: 1, y: 2}, ...base.lab.kimchi}};",
        "    return idle();",
    );
    assert_eq!(errors(&[("main.ts", &main), ("base.ts", &base)]).len(), 1);
}

#[test]
fn script_config_realms_is_a_list_of_realms_written_out() {
    let refused = |realms: &str| {
        alone(&format!("export const scriptConfig = {{realms: {realms}}};"), "    return idle();")
            .into_iter()
            .map(|e| e.2)
            .collect::<Vec<_>>()
    };
    assert_eq!(refused("[\"kimchi\"]"), Vec::<String>::new());
    assert_eq!(refused("\"kimchi\""), ["scriptConfig.realms lists the realms the script runs on: [\"kimchi\"]."]);
    assert_eq!(refused("[]"), ["scriptConfig.realms names at least one realm."]);
    assert_eq!(refused("[\"moon\"]"), ["A realm is one of \"radium\", \"kimchi\"."]);
    assert_eq!(refused("[\"kimchi\", \"kimchi\"]"), ["kimchi is given twice."]);
    let config = compile(
        &files(&[("main.ts", &script("export const scriptConfig = {realms: [\"kimchi\"]};", "    return idle();"))]),
        "main.ts",
    )
    .expect("compiles")
    .ir_json();
    assert!(config.contains(r#""config":"{\"realms\":[\"kimchi\"]}""#), "{config}");
}

#[test]
fn a_packet_only_kimchis_client_sends_is_an_error_at_its_call_on_radium() {
    let call = "bot.packet.bankDepositInventory()";
    assert_eq!(
        alone("", &format!("    return {call};")),
        one("main.ts", call, "bot.packet.bankDepositInventory is Kimchi only; this runs on Radium.")
    );
    assert_eq!(alone("", "    return bot.packet.bankDeposit(ItemId.COINS, 5);"), Vec::new());
    let kimchi = "export const scriptConfig: ScriptConfig = {realms: [\"kimchi\"]};";
    assert_eq!(alone(kimchi, &format!("    return {call};")), Vec::new());
}

#[test]
fn a_bank_of_the_librarys_kimchi_alone_has_is_an_error_where_it_runs_on_radium() {
    let top = "import {Bank} from \"@fastrsc/library\";";
    assert_eq!(
        alone(top, "    return bot.openBank(Bank.CRAFTING_GUILD) ?? idle();"),
        one("main.ts", "Bank.CRAFTING_GUILD", "CRAFTING_GUILD is Kimchi only; this runs on Radium.")
    );
    assert_eq!(alone(top, "    return bot.openBank(Bank.DRAYNOR) ?? idle();"), vec![]);
    let kimchi = format!("{top}\nexport const scriptConfig = {{realms: [\"kimchi\"]}};");
    assert_eq!(alone(&kimchi, "    return bot.openBank(Bank.FISHING_GUILD) ?? idle();"), vec![]);
    let guarded = "    return bot.realm == \"kimchi\" ? (bot.openBank(Bank.FISHING_GUILD) ?? idle()) : idle();";
    assert_eq!(alone(top, guarded), vec![]);
}
