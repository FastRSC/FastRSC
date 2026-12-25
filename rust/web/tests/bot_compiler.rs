//! `BotCompiler` against a compiler of the test's own (a shell script), as `HostedEndpointsTest` reaches the real one
//! through the endpoints: its request and arguments; an answer of this build's bot API compiled; a stuck file and an
//! error the script's (422 `compile`, each error of its file); its memory and time the script's errors too; a
//! compiler of another API, or none, refused as `compiler_unavailable`; a migration's texts and stuck files.

use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Mutex, MutexGuard, PoisonError};

use fastrsc_admin::accounts::Error;
use fastrsc_admin::hosted_bots::API;
use fastrsc_admin::json;
use fastrsc_web::bot_compiler::{BotCompiler, Compiled, Stuck};
use fastrsc_web::site_settings::Hosted;

/// One test at a time: a script written while another test's compiler starts is held open by that fork until its
/// exec, and running it then fails with `ETXTBSY` ("Text file busy").
fn alone() -> MutexGuard<'static, ()> {
    static ALONE: Mutex<()> = Mutex::new(());
    ALONE.lock().unwrap_or_else(PoisonError::into_inner)
}

fn dir() -> PathBuf {
    static N: AtomicUsize = AtomicUsize::new(0);
    let d = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("bot-compiler").join(format!(
        "{}-{}",
        std::process::id(),
        N.fetch_add(1, Ordering::SeqCst)
    ));
    if d.exists() {
        std::fs::remove_dir_all(&d).unwrap();
    }
    std::fs::create_dir_all(&d).unwrap();
    d
}

/// A compiler that keeps its arguments and request beside it, then runs `body`.
fn compiler(d: &Path, body: &str) -> BotCompiler {
    let script = d.join("compile.sh");
    std::fs::write(&script, format!("#!/bin/sh\necho \"$@\" > '{0}/args'\ncat > '{0}/request'\n{body}\n", d.display()))
        .unwrap();
    std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
    BotCompiler::new(Hosted { compiler: Some(script), at_once: 2, seconds: 2, mib: 512 })
}

fn files() -> Vec<(String, String)> {
    vec![("main.ts".to_string(), "x".to_string())]
}

fn api() -> Vec<(String, i32)> {
    vec![("main.ts".to_string(), 8)]
}

/// The refusal's status, error, message and details as JSON.
fn refused(e: Error) -> (i32, String, String, String) {
    let Error::Hosted(h) = e else { panic!("not a hosted refusal: {e:?}") };
    let details = json::write(&json::Value::Map(h.details().to_vec()));
    (h.status(), h.error().to_string(), h.message().to_string(), details)
}

#[test]
fn an_answer_of_this_builds_api_is_compiled() {
    let _alone = alone();
    let d = dir();
    let c = compiler(
        &d,
        &format!(r#"printf '{{"api":{API},"ir":"IR","interests":3,"files":[],"migrated":{{"main.ts":"y"}}}}'"#),
    );
    let got = c.compile(7, &files(), &api(), "main.ts").expect("compiled");
    assert_eq!(
        Compiled {
            ir: "IR".to_string(),
            interests: 3,
            files: vec!["main.ts".to_string()],
            migrated: vec![("main.ts".to_string(), "y".to_string())]
        },
        got
    );
    assert_eq!("--memory-mib 512 --cpu-seconds 2\n", std::fs::read_to_string(d.join("args")).unwrap());
    assert_eq!(
        r#"{"files":{"main.ts":"x"},"api":{"main.ts":8},"entry":"main.ts"}"#,
        std::fs::read_to_string(d.join("request")).unwrap()
    );
}

#[test]
fn stuck_files_and_errors_are_the_scripts() {
    let _alone = alone();
    let d = dir();
    let c = compiler(
        &d,
        &format!(
            r#"printf '{{"api":{API},"stuck":[["old.ts",0,3,7,"bot.wallAt not called"]],"errors":[["main.ts",1,2,"no"]]}}'"#
        ),
    );
    assert_eq!(
        (
            422,
            "compile".to_string(),
            "the script does not compile: 2 errors".to_string(),
            r#"{"errors":[{"file":"old.ts","at":3,"end":7,"message":"Stuck at bot API version 0: bot.wallAt not called"},{"file":"main.ts","at":1,"end":2,"message":"no"}]}"#.to_string()
        ),
        refused(c.compile(7, &files(), &api(), "main.ts").unwrap_err())
    );
}

#[test]
fn memory_and_time_past_the_compilers_are_the_scripts_errors() {
    let _alone = alone();
    let d = dir();
    let c = compiler(&d, "exit 3");
    assert_eq!(
        (
            422,
            "compile".to_string(),
            "The script needs more than 512 MiB to compile.".to_string(),
            r#"{"errors":[{"file":"main.ts","at":0,"end":0,"message":"The script needs more than 512 MiB to compile."}]}"#
                .to_string()
        ),
        refused(c.compile(7, &files(), &api(), "main.ts").unwrap_err())
    );
    let c = compiler(&d, "kill -XCPU $$");
    assert_eq!(
        "The script takes more than 2 s to compile.",
        refused(c.recompile(&files(), &api(), "main.ts").unwrap_err()).2
    );
    let c = compiler(&d, "exec sleep 10");
    assert_eq!(
        "The script takes more than 2 s to compile.",
        refused(c.recompile(&files(), &api(), "main.ts").unwrap_err()).2
    );
}

#[test]
fn a_compiler_of_another_api_or_none_or_one_that_fails_is_unavailable() {
    let _alone = alone();
    let d = dir();
    let c = compiler(&d, r#"printf '{"api":8}'"#);
    let (status, error, message, _) = refused(c.compile(7, &files(), &api(), "main.ts").unwrap_err());
    assert_eq!(
        (503, "compiler_unavailable", format!("the compiler is of bot API version 8, the engine of {API}")),
        (status, error.as_str(), message.clone())
    );
    let c = compiler(&d, "exit 1");
    assert_eq!("the compiler failed (exit 1)", refused(c.compile(7, &files(), &api(), "main.ts").unwrap_err()).2);
    let none = BotCompiler::new(Hosted::NONE);
    assert_eq!(
        "this site compiles no bots: site.bot_compiler is not set",
        refused(none.compile(7, &files(), &api(), "main.ts").unwrap_err()).2
    );
}

#[test]
fn a_migration_gives_the_texts_it_changed_and_the_files_it_could_not() {
    let _alone = alone();
    let d = dir();
    let c =
        compiler(&d, &format!(r#"printf '{{"api":{API},"migrated":{{"a.ts":"A"}},"stuck":[["b.ts",0,1,2,"why"]]}}'"#));
    let m = c.migrate(&files(), &api()).expect("migrated");
    assert_eq!(vec![("a.ts".to_string(), "A".to_string())], m.migrated);
    assert_eq!(
        vec![Stuck { file: "b.ts".to_string(), version: 0, at: 1, end: 2, message: "why".to_string() }],
        m.stuck
    );
    assert_eq!(r#"{"files":{"main.ts":"x"},"api":{"main.ts":8}}"#, std::fs::read_to_string(d.join("request")).unwrap());
}

/// A script's IR past 4 MiB is refused as 413 `too_big`; one of 4 MiB is compiled.
#[test]
fn an_ir_past_its_bound_is_refused() {
    let _alone = alone();
    let d = dir();
    for (bytes, fits) in [(4 << 20, true), ((4 << 20) + 1, false)] {
        let c = compiler(
            &d,
            &format!(
                r#"printf '{{"api":{API},"ir":"'; head -c {bytes} /dev/zero | tr '\0' x; printf '","interests":0,"files":[],"migrated":{{}}}}'"#
            ),
        );
        let got = c.compile(7, &files(), &api(), "main.ts");
        if fits {
            assert_eq!(got.expect("compiled").ir.len(), bytes);
        } else {
            assert_eq!(
                (
                    413,
                    "too_big".to_string(),
                    "the script compiles to more than 4194304 bytes".to_string(),
                    "{}".to_string()
                ),
                refused(got.unwrap_err())
            );
        }
    }
}
