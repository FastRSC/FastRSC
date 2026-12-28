//! A bot's script compiled from the scripts folder (docs/self-hosted-bots.md §4.2, §6.3): with the folder's files it
//! imports, as the website compiles an account's, or an example (`examples/<name>.ts`) as this build ships it beside
//! them. Each file is of the bot API `.fastrsc/api.json` gives it (`fastrsc_cli::lab::Apis`): one of an earlier API is
//! migrated in memory to compile, and one written for a later API than this engine's is refused.

use crate::serve::{compile_answer, folder_files};
use bot_lang_compile::migrate::API_VERSION;
use fastrsc_cli::lab::{self, Apis};
use serde_json::Value;
use std::path::Path;

/// What a script that uses a file of a later bot API is told.
pub const NEWER: &str = "Written for a newer bot API: update the bot engine";

/// Script `entry` of `folder`, or the example it names, compiled.
pub fn compile(folder: &Path, entry: &str) -> Result<bot_lang::Program, String> {
    let entry = entry.replace('\\', "/");
    let mut files = folder_files(folder)?;
    if let Some(text) = lab::example(&entry) {
        files.insert(entry.clone(), text.to_string());
    } else if !files.contains_key(&entry) {
        return Err(format!("{entry}: no such script in {}", folder.display()));
    }
    let apis = Apis::load(folder);
    let api: Vec<(String, u32)> = files.keys().filter_map(|p| apis.of.get(p).map(|v| (p.clone(), *v))).collect();
    let newer = |p: &str| api.iter().any(|(f, v)| f == p && *v > API_VERSION);
    if newer(&entry) {
        return Err(format!("{entry}: {NEWER}"));
    }
    let out = compile_answer(files, &entry, api.clone())?;
    let named = |key: &str, at: Option<usize>| -> Vec<String> {
        out.get(key)
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(|v| match at {
                Some(i) => v.get(i).and_then(Value::as_str),
                None => v.as_str(),
            })
            .map(str::to_owned)
            .collect()
    };
    let mut reached = named("files", None);
    reached.extend(named("errors", Some(0)));
    if let Some(f) = reached.iter().find(|f| newer(f)) {
        return Err(format!("{f}: {NEWER}"));
    }
    let ir = bot_lang_compile::script::ir_of(&out, &entry)?;
    bot_lang::Program::load(&ir).map_err(|e| format!("{entry}: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder(name: &str) -> std::path::PathBuf {
        let n = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
        let d = std::env::temp_dir().join(format!("fastrsc-scripts-{name}-{}-{n}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    const MAIN: &str = "import { home } from \"./lib/walk\";\nexport const scriptConfig: ScriptConfig = {};\n\
                        export function onTick(): Action { return home(); }\n";
    const WALK: &str = "export function home(): Action { return bot.walk(120, 650); }\n";

    fn apis(dir: &Path, of: &[(&str, u32)]) {
        Apis { of: of.iter().map(|(p, v)| (p.to_string(), *v)).collect() }.save(dir).unwrap();
    }

    #[test]
    fn an_example_compiles_by_its_name_and_a_folders_script_with_its_imports() {
        let dir = folder("examples");
        std::fs::create_dir_all(dir.join("lib")).unwrap();
        std::fs::write(dir.join("main.ts"), MAIN).unwrap();
        std::fs::write(dir.join("lib/walk.ts"), WALK).unwrap();
        compile(&dir, "main.ts").unwrap();
        compile(&dir, "examples/woodcutter.ts").unwrap();
        assert!(compile(&dir, "examples/nope.ts").unwrap_err().contains("no such script"));
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_file_of_an_earlier_api_is_migrated_and_one_of_a_later_api_refused() {
        let dir = folder("apis");
        std::fs::create_dir_all(dir.join("lib")).unwrap();
        std::fs::write(dir.join("main.ts"), MAIN).unwrap();
        // bot.wallAt is bot API 0's, which the first migration rewrites.
        let old = "export function home(): Action { const w = bot.wallAt(120, 650); return bot.walk(120, 650); }\n";
        std::fs::write(dir.join("lib/walk.ts"), old).unwrap();
        apis(&dir, &[("main.ts", API_VERSION), ("lib/walk.ts", 0)]);
        compile(&dir, "main.ts").unwrap();
        assert_eq!(std::fs::read_to_string(dir.join("lib/walk.ts")).unwrap(), old, "in memory alone");

        std::fs::write(dir.join("lib/walk.ts"), WALK).unwrap();
        std::fs::write(dir.join("other.ts"), "export const scriptConfig: ScriptConfig = {};\n").unwrap();
        apis(&dir, &[("main.ts", API_VERSION), ("lib/walk.ts", API_VERSION + 1), ("other.ts", API_VERSION + 1)]);
        assert_eq!(compile(&dir, "main.ts").unwrap_err(), format!("lib/walk.ts: {NEWER}"), "an import of a later API");
        assert_eq!(compile(&dir, "other.ts").unwrap_err(), format!("other.ts: {NEWER}"));
        apis(&dir, &[("main.ts", API_VERSION), ("lib/walk.ts", API_VERSION), ("other.ts", API_VERSION + 1)]);
        compile(&dir, "main.ts").expect("a later file it does not import is none of its business");
        std::fs::remove_dir_all(dir).unwrap();
    }
}
