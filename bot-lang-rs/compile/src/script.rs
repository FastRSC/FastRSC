//! A script compiled for a bot, as the website asks before it keeps one and as the self-hosted engine compiles its
//! folder's (docs/hosted-engine.md §12.2, docs/self-hosted-bots.md §6.3): the files, an entry and each file's bot API
//! version where it is an earlier one, answered as `bot-lang-compile` answers (its doc comment has the shape). A file of
//! an earlier API is migrated to the current one first; one a migration cannot rewrite stays as it is.

use crate::Files;
use crate::migrate::{API_VERSION, migrate};
use serde_json::{Map, Value, json};

/// The most bytes of a file, as a user's file is held to.
pub const FILE_MOST: usize = 128 << 10;

/// `entry` of `files` compiled as [`answer`] compiles it: the program's IR, or why not, each error or file stuck at an
/// earlier API as `file: message`.
pub fn ir(files: Files, entry: &str, api: Vec<(String, u32)>) -> Result<String, String> {
    ir_of(&answer(files, Some(entry.to_owned()), api), entry)
}

/// [`answer`]'s `out` for `entry` as [`ir`] gives it: the program's IR, or why not.
pub fn ir_of(out: &Value, entry: &str) -> Result<String, String> {
    if let Some(ir) = out.get("ir").and_then(Value::as_str) {
        return Ok(ir.to_owned());
    }
    let mut why = Vec::new();
    for (key, message) in [("errors", 3), ("stuck", 4)] {
        for e in out.get(key).and_then(Value::as_array).into_iter().flatten() {
            let file = e.get(0).and_then(Value::as_str).unwrap_or(entry);
            why.push(format!("{file}: {}", e.get(message).and_then(Value::as_str).unwrap_or("")));
        }
    }
    Err(why.join("; "))
}

/// The answer to `files`, compiled from `entry` (none to migrate alone), each file `api` names of that version.
pub fn answer(mut files: Files, entry: Option<String>, api: Vec<(String, u32)>) -> Value {
    if let Some((path, _)) = files.iter().find(|(_, t)| t.len() > FILE_MOST) {
        return json!({"errors": [[path, 0, 0, format!("The file is more than {FILE_MOST} bytes.")]]});
    }
    let mut migrated = Map::new();
    let mut stuck = Vec::new();
    for (path, from) in api {
        let Some(text) = files.get_mut(&path) else { continue };
        if from >= API_VERSION {
            continue;
        }
        match migrate(text, from) {
            Ok(m) if m.text != *text => {
                migrated.insert(path, Value::String(m.text.clone()));
                *text = m.text;
            }
            Ok(_) => {}
            Err(e) => stuck.push(json!([path, e.version, e.at, e.end, e.message])),
        }
    }
    let mut out = match entry {
        None => json!({"stuck": stuck}),
        Some(entry) => {
            let mut out = compiled(&files, &entry);
            if !stuck.is_empty() {
                let used: Vec<Value> = out.get("files").and_then(Value::as_array).cloned().unwrap_or_default();
                let mine: Vec<Value> = if out.get("errors").is_some() {
                    stuck
                } else {
                    stuck.into_iter().filter(|s| used.contains(&s[0])).collect()
                };
                if !mine.is_empty() {
                    let errors = out.get("errors").cloned();
                    out = json!({"stuck": mine});
                    if let Some(e) = errors {
                        out["errors"] = e;
                    }
                }
            }
            out
        }
    };
    out["api"] = json!(API_VERSION);
    out["migrated"] = Value::Object(migrated);
    out
}

fn compiled(files: &Files, entry: &str) -> Value {
    let compiled = match crate::compile(files, entry) {
        Ok(c) => c,
        Err(es) => {
            return json!({"errors": es.iter().map(|e| json!([e.file, e.at, e.end, e.message])).collect::<Vec<_>>()});
        }
    };
    let ir = compiled.ir_json();
    let program = match bot_lang::Program::load(&ir) {
        Ok(p) => p,
        Err(e) => return json!({"errors": [[entry, 0, 0, format!("the compiled program does not load: {e}")]]}),
    };
    let used: Vec<Value> = serde_json::from_str::<Value>(&ir)
        .ok()
        .and_then(|v| v.get("files").and_then(Value::as_array).cloned())
        .unwrap_or_default();
    json!({"ir": ir, "interests": program.interests(), "files": used})
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The compile's stack, as `bot-lang-compile` runs it.
    const STACK: usize = 256 << 20;

    #[test]
    fn a_script_gives_its_ir_interests_and_files_and_a_broken_one_its_errors() {
        let mut files = Files::new();
        files.insert("lib/walk.ts".into(), "export function home(): Action { return bot.walk(120, 650); }\n".into());
        files.insert(
            "main.ts".into(),
            "import { home } from \"./lib/walk\";\nexport const scriptConfig: ScriptConfig = {};\n\
             export function onTick(): Action { return bot.npcs().length > 0 ? idle() : home(); }\n"
                .into(),
        );
        let a = answer(files.clone(), Some("main.ts".into()), Vec::new());
        assert!(a["ir"].as_str().is_some_and(|ir| bot_lang::Program::load(ir).is_ok()), "{a}");
        assert_eq!(a["files"], json!(["main.ts", "lib/walk.ts"]));
        assert_eq!(a["interests"].as_u64(), Some(u64::from(bot_lang::interest::NPCS)));
        files.insert("main.ts".into(), "export function onTick(): Action { return nope(); }\n".into());
        let e = answer(files, Some("main.ts".into()), Vec::new());
        assert!(e["errors"].as_array().is_some_and(|es| !es.is_empty() && es[0][0] == "main.ts"), "{e}");
    }

    fn one(src: &str) -> Value {
        let mut files = Files::new();
        files.insert(
            "main.ts".into(),
            format!("export const scriptConfig: ScriptConfig = {{}};\nexport function onTick(): Action {{ return idle(); }}\n{src}"),
        );
        // On a stack as the compile's, in a test's build.
        std::thread::Builder::new()
            .stack_size(STACK)
            .spawn(move || answer(files, Some("main.ts".into()), Vec::new()))
            .expect("a thread")
            .join()
            .expect("an answer")
    }

    fn refused(a: &Value) -> &str {
        a["errors"][0][3].as_str().unwrap_or_else(|| panic!("not refused: {a}"))
    }

    #[test]
    fn code_nested_past_the_bound_is_refused_in_its_words_and_brackets_in_text_count_nothing() {
        for deep in [
            format!("const v = {}1{};", "[".repeat(50_000), "]".repeat(50_000)),
            format!("const v = {}1{};", "(".repeat(300), ")".repeat(300)),
            format!("const v = {}1;", "!".repeat(20_000)),
            format!("const v = {}1;", "1+".repeat(20_000)),
            format!("const v = {}1;", "1?1:".repeat(5_000)),
            format!("const v = `{}1{}`;", "${`".repeat(300), "`}".repeat(300)),
        ] {
            assert!(refused(&one(&deep)).contains("nested more than 256 deep"), "{}", &deep[..40]);
        }
        let quoted = format!(
            "const s = \"{}\"; const t = '{}'; // {}\n/* {} */",
            "(".repeat(400),
            "[".repeat(400),
            "{".repeat(400),
            "(".repeat(400)
        );
        assert!(one(&quoted)["ir"].is_string(), "brackets in strings and comments are text");
        let fine = format!("const v = {}1{};", "[".repeat(40), "]".repeat(40));
        assert!(one(&fine)["ir"].is_string());
        let big = format!("const v = \"{}\";", "x".repeat(FILE_MOST));
        assert!(refused(&one(&big)).contains("more than 131072 bytes"));
    }

    /// A file of an earlier API is migrated before the compile, and answered as it became; one a migration cannot
    /// rewrite is stuck, its version and why, and nothing is compiled.
    #[test]
    fn a_file_of_an_earlier_api_is_migrated_first_and_a_stuck_one_compiles_nothing() {
        let old = "import {walkTo} from \"@fastrsc/library\";\nexport const scriptConfig: ScriptConfig = {};\n\
                   export function onTick(): Action { return walkTo(120, 650) ?? idle(); }\n";
        let mut files = Files::new();
        files.insert("main.ts".into(), old.into());
        let ask = |files: &Files, entry: Option<&str>, from: u32| {
            let files = files.clone();
            let entry = entry.map(str::to_owned);
            std::thread::Builder::new()
                .stack_size(STACK)
                .spawn(move || answer(files, entry, vec![("main.ts".into(), from)]))
                .expect("a thread")
                .join()
                .expect("an answer")
        };
        let walk_to = crate::migrate::MIGRATIONS.iter().position(|m| m.covers.contains(&"library.walkTo"));
        let a = ask(&files, Some("main.ts"), walk_to.expect("the migration of walkTo") as u32);
        assert!(a["ir"].is_string(), "{a}");
        assert_eq!(a["api"], json!(API_VERSION));
        let text = a["migrated"]["main.ts"].as_str().unwrap_or_else(|| panic!("migrated: {a}"));
        assert!(text.contains("bot.walkTo(120, 650)") && !text.contains("import"), "{text}");
        let now = ask(&files, Some("main.ts"), API_VERSION);
        assert!(
            now["errors"].is_array() && now["migrated"] == json!({}),
            "of the current API it compiles as it is: {now}"
        );
        files.insert("main.ts".into(), "const f = bot.wallAt;\n".into());
        let s = ask(&files, Some("main.ts"), 0);
        assert_eq!(s["stuck"], json!([["main.ts", 0, 10, 20, "bot.wallAt not called"]]), "{s}");
        assert!(s["ir"].is_null(), "{s}");
        files.insert(
            "other.ts".into(),
            "export const scriptConfig: ScriptConfig = {};\nexport function onTick(): Action { return idle(); }\n"
                .into(),
        );
        let other = ask(&files, Some("other.ts"), 0);
        assert!(
            other["ir"].is_string() && other["stuck"].is_null(),
            "a stuck file the program is not of stops nothing: {other}"
        );
        files.insert("main.ts".into(), "const f = bot.wallAt;\n".into());
        let alone = ask(&files, None, 0);
        assert_eq!(alone["stuck"][0][4], "bot.wallAt not called", "{alone}");
        files.insert("main.ts".into(), old.into());
        let fine = ask(&files, None, walk_to.expect("the migration of walkTo") as u32);
        assert_eq!((fine["stuck"].clone(), fine["migrated"]["main.ts"].is_string()), (json!([]), true), "{fine}");
    }
}
