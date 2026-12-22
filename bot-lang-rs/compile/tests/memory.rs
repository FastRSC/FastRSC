//! bot's memories as the compiler reads them: `bot.memory`, `bot.worldMemory` and `bot.botMemory(name)` are objects
//! whose fields are the script's, `bot.userMemory` has its methods, and `memory` is a script's own name.

use bot_lang_compile::{Files, compile};

/// The errors of `main.ts`, each as the code it points at and its message.
fn errors(main: &str) -> Vec<(String, String)> {
    let files: Files = [("main.ts".to_owned(), main.to_owned())].into();
    let Err(errors) = compile(&files, "main.ts") else { return Vec::new() };
    let src: Vec<u16> = main.encode_utf16().collect();
    errors.iter().map(|e| (String::from_utf16_lossy(&src[e.at as usize..e.end as usize]), e.message.clone())).collect()
}

fn script(body: &str) -> String {
    format!("export function onTick(): Action {{\n{body}\n    return idle();\n}}\n")
}

#[test]
fn a_memorys_fields_are_the_scripts() {
    let body = "    bot.memory.runs = (bot.memory.runs ?? 0) + 1;
    bot.worldMemory[`at${bot.x}`] = [bot.x, bot.y];
    delete bot.memory.done;
    if (\"leader\" in bot.worldMemory && bot.worldMemory.leader.length > 0) return idle();
    const peer = bot.botMemory(\"bot2\");
    if (peer !== undefined && peer.runs > Object.keys(bot.memory).length) return idle();
    if (bot.botMemory(\"bot3\")?.runs > 1) return idle();
    if (bot.userMemory.size > 0 && bot.userMemory.get(\"k\") === undefined) bot.userMemory.getAndIncrement(\"k\");";
    assert_eq!(errors(&script(body)), vec![]);
}

/// The memory migration's fixture, as it rewrites it, and the price bench's probe of memory.
#[test]
fn the_migrations_output_and_the_probe_compile() {
    for path in ["tests/migrations/4-memory-objects/after.ts", "../ruler/probes/p-memory.ts"] {
        let text = std::fs::read_to_string(format!("{}/{path}", env!("CARGO_MANIFEST_DIR"))).expect(path);
        assert_eq!(errors(&text), vec![], "{path}");
    }
}

#[test]
fn memory_alone_is_refused_and_a_scripts_own_is_its_own() {
    assert_eq!(
        errors(&script("    if (memory.world.get(\"a\")) return idle();")),
        vec![(
            "memory".to_owned(),
            "`memory` is bot's: bot.worldMemory, bot.userMemory, bot.botMemory(name).".to_owned()
        )]
    );
    assert_eq!(
        errors(&format!("const memory = new Map<string, number>();\n{}", script("    memory.set(\"a\", 1);"))),
        vec![]
    );
}
