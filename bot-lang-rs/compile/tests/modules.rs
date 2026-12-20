//! Programs of several files (src/modules.rs): compiled, linked, loaded by the runtime and run on a host of the
//! test's own.

use bot_lang::api::{Command, CompareOp, Name};
use bot_lang::{Cx, Host, Machine, Made, Program, Value};
use bot_lang_compile::{CompileError, Files, LIBRARY, check, compile, compile_module, is_runnable};

fn files(fs: &[(&str, &str)]) -> Files {
    fs.iter().map(|(p, t)| ((*p).to_owned(), (*t).to_owned())).collect()
}

/// The program's IR, or a failure with its errors.
fn ir(fs: &[(&str, &str)], entry: &str) -> String {
    match compile(&files(fs), entry) {
        Ok(c) => c.ir_json(),
        Err(es) => panic!("{es:#?}"),
    }
}

/// The errors, each as its file, the code it points at, and its message.
fn refused(fs: &[(&str, &str)], entry: &str) -> Vec<(String, String, String)> {
    let files = files(fs);
    let errors = match compile(&files, entry) {
        Ok(_) => panic!("it compiles"),
        Err(es) => es,
    };
    errors.iter().map(|e| (e.file.clone(), at(&files, e), e.message.clone())).collect()
}

fn at(files: &Files, e: &CompileError) -> String {
    let src: Vec<u16> = files.get(&e.file).map_or(Vec::new(), |s| s.encode_utf16().collect());
    String::from_utf16_lossy(&src[e.at as usize..e.end as usize])
}

/// A host whose bot stands at `x`: `bot.x`, and walk and idle as packets, "walk x y" and "idle".
struct Test {
    x: f64,
}

impl Host for Test {
    type Packet = String;

    fn kind_name(&self, _: u8) -> &str {
        "thing"
    }

    fn bot(&mut self, _: &mut Cx<String>, name: Name, _: Option<&[Value<String>]>) -> Value<String> {
        match name {
            Name::X => Value::Num(self.x),
            _ => Value::Undef,
        }
    }

    fn member(&mut self, _: &mut Cx<String>, _: u8, _: u64, _: Name, _: Option<&[Value<String>]>) -> Value<String> {
        Value::Undef
    }

    fn command(&mut self, cx: &mut Cx<String>, cmd: Command, args: &[Value<String>]) -> Made<String> {
        let num = |v: &Value<String>| if let Value::Num(n) = v { *n } else { f64::NAN };
        match cmd {
            Command::Walk => {
                let (x, y) = (num(&args[0]), num(&args[1]));
                Made::Packet { packet: format!("walk {x} {y}"), why: cx.text("Walk"), idle: false }
            }
            _ => Made::Packet { packet: "idle".into(), why: cx.text(""), idle: true },
        }
    }

    fn compare(
        &mut self,
        _: &mut Cx<String>,
        _: Option<(u8, u64)>,
        _: Name,
        _: &[Value<String>],
        _: CompareOp,
        _: f64,
    ) -> Option<bool> {
        None
    }

    fn def(&mut self, _: &mut Cx<String>, _: u8, _: i32, _: Name) -> Value<String> {
        Value::Undef
    }

    fn lookup(
        &mut self,
        _: &mut Cx<String>,
        _: u8,
        _: bool,
        _: &Value<String>,
    ) -> Result<Value<String>, Value<String>> {
        Ok(Value::Undef)
    }

    fn lacks(&mut self, _: &mut Cx<String>, _: &Value<String>) -> Option<Value<String>> {
        None
    }
}

/// What the program sends on each of `ticks` ticks, the bot at `x`, and the files the first command came through.
fn run(fs: &[(&str, &str)], entry: &str, x: f64, ticks: usize) -> (Vec<String>, Vec<String>) {
    let p = Program::load(&ir(fs, entry)).expect("it loads");
    let mut m = Machine::new();
    let mut host = Test { x };
    let mut bot = m.start(&p, &mut host).expect("it starts");
    let mut sent = Vec::new();
    let mut through = Vec::new();
    for _ in 0..ticks {
        let o = m.tick(&p, &mut bot, &mut host, true);
        assert!(o.error().is_none(), "{:?}", o.error());
        sent.extend(o.sent().iter().map(|s| s.packet.clone()));
        through = o.chain().iter().map(|c| format!("{} in {}", o.name(c.fun), p.file(c.site.file))).collect();
    }
    (sent, through)
}

const MOVES: &str = "export function east(): Action {
    return bot.walk(bot.x + 1, 0);
}
";

#[test]
fn a_script_runs_a_library_file_of_its_own() {
    let fs = [
        (
            "scripts/miner.ts",
            "import {east} from \"../lib/moves\";
export const scriptConfig = {lab: {start: {x: 1, y: 2}}};
export function onTick(): Action {
    return east();
}
",
        ),
        ("lib/moves.ts", MOVES),
    ];
    let (sent, through) = run(&fs, "scripts/miner.ts", 10.0, 1);
    assert_eq!(sent, ["walk 11 0"]);
    assert_eq!(through, ["east in scripts/miner.ts", "walk in lib/moves.ts"]);
    let c = compile(&files(&fs), "scripts/miner.ts").expect("it compiles");
    assert!(c.ir_json().starts_with(r#"{"files":["scripts/miner.ts","lib/moves.ts"],"#), "{}", c.ir_json());
    assert!(c.ir_json().ends_with(r#","config":"{\"lab\":{\"start\":{\"x\":1,\"y\":2}}}"}"#), "{}", c.ir_json());
}

#[test]
fn an_import_names_its_file_with_or_without_ts() {
    for spec in ["./moves", "./moves.ts", "../lib/moves", "./../lib/./moves.ts"] {
        let main =
            format!("import {{east}} from \"{spec}\";\nexport function onTick(): Action {{\n    return east();\n}}\n");
        assert_eq!(run(&[("lib/main.ts", &main), ("lib/moves.ts", MOVES)], "lib/main.ts", 0.0, 1).0, ["walk 1 0"]);
    }
}

#[test]
fn a_script_imports_another_and_its_config() {
    let a = "export const scriptConfig = {lab: {start: {x: 1, y: 2}, stats: {Mining: 40}}};
export function onTick(): Action {
    return bot.walk(7, 7);
}
";
    let same = "import {onTick as aTick, scriptConfig as aConfig} from \"./a\";
export const scriptConfig = aConfig;
export function onTick(): Action {
    return aTick();
}
";
    let fs = [("scripts/a.ts", a), ("scripts/b.ts", same)];
    assert_eq!(run(&fs, "scripts/b.ts", 0.0, 1).0, ["walk 7 7"]);
    assert!(
        ir(&fs, "scripts/b.ts")
            .ends_with(r#","config":"{\"lab\":{\"start\":{\"x\":1,\"y\":2},\"stats\":{\"Mining\":40}}}"}"#)
    );
    let elsewhere = "import {onTick as aTick, scriptConfig as aConfig} from \"./a\";
export const scriptConfig = {lab: {...aConfig.lab, start: {x: 5, y: 6}, inventory: [...aConfig.lab.inventory]}};
export function onTick(): Action {
    return aTick();
}
";
    let a2 = a.replace("stats: {Mining: 40}", "stats: {Mining: 40}, inventory: [{item: ItemId.COINS, amount: 1}]");
    let fs = [("scripts/a.ts", a2.as_str()), ("scripts/b.ts", elsewhere)];
    assert!(ir(&fs, "scripts/b.ts").ends_with(
        r#","config":"{\"lab\":{\"start\":{\"x\":5,\"y\":6},\"stats\":{\"Mining\":40},\"inventory\":[{\"item\":{\"def\":\"item\",\"id\":10},\"amount\":1}]}}"}"#
    ));
    // Another file's scriptConfig is no value the code reads.
    let reads = "import {scriptConfig as aConfig} from \"./a\";
export function onTick(): Action {
    return aConfig ? idle() : idle();
}
";
    assert_eq!(
        refused(&[("scripts/a.ts", a), ("scripts/c.ts", reads)], "scripts/c.ts"),
        [(
            "scripts/c.ts".into(),
            "aConfig".into(),
            "`aConfig` is a scriptConfig: only a scriptConfig reads it.".into()
        )]
    );
}

#[test]
fn a_library_file_keeps_its_own_state_per_bot() {
    let count = "let n = 0;
export function next(): number {
    n += 1;
    return n;
}
";
    let main = "import {next} from \"../lib/count\";
import {twice} from \"./other\";
let seen = 0;
export function onTick(): Action {
    seen = next();
    return bot.walk(seen, twice());
}
";
    let other = "import {next} from \"../lib/count\";
export function twice(): number {
    return next() * 2;
}
";
    let fs = [("scripts/main.ts", main), ("scripts/other.ts", other), ("lib/count.ts", count)];
    // One count, shared by both files that import it: 1 then 2, 3 then 4.
    assert_eq!(run(&fs, "scripts/main.ts", 0.0, 2).0, ["walk 1 4", "walk 3 8"]);

    // Each bot its own.
    let p = Program::load(&ir(&fs, "scripts/main.ts")).expect("it loads");
    let names: Vec<String> = p.globals().map(|(n, g)| format!("{}#{n}", p.file(g.file))).collect();
    assert_eq!(names, ["lib/count.ts#n", "scripts/main.ts#seen"], "imports first");
    let mut m = Machine::new();
    let mut host = Test { x: 0.0 };
    let mut one = m.start(&p, &mut host).expect("it starts");
    let mut two = m.start(&p, &mut host).expect("it starts");
    m.tick(&p, &mut one, &mut host, false);
    m.tick(&p, &mut one, &mut host, false);
    let o = m.tick(&p, &mut two, &mut host, false);
    assert_eq!(o.sent()[0].packet, "walk 1 4");
}

#[test]
fn another_files_variable_is_read_never_set() {
    let lib = "export let level = 3;
export const ores = [ItemId.IRON_ORE];
export function up(): Action {
    level += 1;
    return bot.walk(level, ores.length);
}
";
    let reads = "import {level, ores, up} from \"./lib\";
export function onTick(): Action {
    return level > 4 ? bot.walk(0, ores.length) : up();
}
";
    let fs = [("main.ts", reads), ("lib.ts", lib)];
    assert_eq!(run(&fs, "main.ts", 0.0, 3).0, ["walk 4 1", "walk 5 1", "walk 0 1"]);
    let sets = "import {level} from \"./lib\";
export function onTick(): Action {
    level = 1;
    return idle();
}
";
    assert_eq!(
        refused(&[("main.ts", sets), ("lib.ts", lib)], "main.ts"),
        [("main.ts".into(), "level".into(), "`level` is lib.ts's: only its own file sets it.".into())]
    );
}

#[test]
fn types_are_imported_as_names_or_as_types() {
    let lib = "export type Plan = {x: number};
export interface Spot {
    x: number;
}
export function at(): number {
    return 1;
}
";
    let main = "import {at, Plan} from \"./lib\";
import type {Spot} from \"./lib\";
import {type Spot as Place} from \"./lib\";
export function onTick(): Action {
    const p: Plan = {x: 1} as Plan;
    return bot.walk(at(), 0);
}
";
    let fs = [("main.ts", main), ("lib.ts", lib)];
    let r = compile(&files(&fs), "main.ts");
    // An object is no value of the language; the import itself is fine.
    let es = r.err().expect("refused");
    assert!(es.iter().all(|e| !e.message.contains("exports no")), "{es:?}");
    let main = "import type {Nope} from \"./lib\";
export function onTick(): Action {
    return idle();
}
";
    assert_eq!(
        refused(&[("main.ts", main), ("lib.ts", lib)], "main.ts"),
        [("main.ts".into(), "Nope".into(), "lib.ts exports no `Nope`.".into())]
    );
}

#[test]
fn functions_may_call_each_other_across_a_cycle() {
    let even = "import {isOdd} from \"./odd\";
export const zero = 0;
export function isEven(n: number): boolean {
    return n == zero ? true : isOdd(n - 1);
}
";
    let odd = "import {isEven, zero} from \"./even\";
export function isOdd(n: number): boolean {
    return n == zero ? false : isEven(n - 1);
}
";
    let main = "import {isEven} from \"./even\";
export function onTick(): Action {
    return isEven(bot.x) ? bot.walk(1, 1) : bot.walk(2, 2);
}
";
    let fs = [("main.ts", main), ("even.ts", even), ("odd.ts", odd)];
    assert_eq!(run(&fs, "main.ts", 4.0, 1).0, ["walk 1 1"]);
    assert_eq!(run(&fs, "main.ts", 7.0, 1).0, ["walk 2 2"]);
    // A file of the cycle may call its functions as it starts, when they read no variable of another of its files.
    let calls = even.replace("export const zero = 0;", "export const zero = 0;\nconst one = isOdd(1) ? 1 : 0;");
    let odd_plain = odd.replace("n == zero", "n == 0");
    let fs = [("main.ts", main), ("even.ts", calls.as_str()), ("odd.ts", odd_plain.as_str())];
    assert_eq!(run(&fs, "main.ts", 2.0, 1).0, ["walk 1 1"]);
}

#[test]
fn a_cycle_that_reads_its_variables_as_it_starts_is_refused() {
    let a = "import {B} from \"./b\";
export const A = B + 1;
";
    let b = "import {A} from \"./a\";
export const B = 2;
export function both(): number {
    return A + B;
}
";
    let main = "import {both} from \"./b\";
export function onTick(): Action {
    return bot.walk(both(), 0);
}
";
    let cycle = "This reads `B` of b.ts as the files start, but a.ts and b.ts import each other (a.ts → b.ts → a.ts): \
                 as they start, the files of a cycle do not read each other's variables. Read it in a function the bot \
                 runs.";
    // Whichever file is the entry.
    for entry in ["main.ts", "a.ts"] {
        let main = if entry == "a.ts" {
            format!("{a}export function onTick(): Action {{\n    return idle();\n}}\n")
        } else {
            main.to_owned()
        };
        let fs = [("main.ts", main.as_str()), ("a.ts", if entry == "a.ts" { main.as_str() } else { a }), ("b.ts", b)];
        assert_eq!(refused(&fs, entry), [("a.ts".into(), "B".into(), cycle.into())], "from {entry}");
    }
    // Through a function.
    let a = "import {getB} from \"./b\";
export const A = getB();
";
    let b = "import {A} from \"./a\";
const B = 2;
export function getB(): number {
    return B;
}
export function both(): number {
    return A + B;
}
";
    let errors = refused(&[("main.ts", main), ("a.ts", a), ("b.ts", b)], "main.ts");
    assert_eq!(errors.len(), 1, "{errors:?}");
    assert_eq!((errors[0].0.as_str(), errors[0].1.as_str()), ("a.ts", "getB()"));
    assert!(errors[0].2.starts_with("This reads `B` of b.ts as the files start, but a.ts and b.ts import each other"));
    // scriptConfigs that read each other.
    let a = "import {scriptConfig as other} from \"./b\";
export const scriptConfig = other;
export function onTick(): Action {
    return idle();
}
";
    let b = "import {scriptConfig as other} from \"./a\";
export const scriptConfig = other;
";
    let errors = refused(&[("a.ts", a), ("b.ts", b)], "a.ts");
    assert_eq!(errors.len(), 1, "{errors:?}");
    assert_eq!(
        errors[0].2,
        "a.ts's scriptConfig is read as the files start, but b.ts and a.ts import each other (b.ts → a.ts → b.ts): it \
         is not settled yet."
    );
}

#[test]
fn a_missing_file_or_name_is_an_error_where_it_is_imported() {
    let main = "import {east} from \"./nope\";
import {west} from \"./moves\";
import {walkTo, nope} from \"@fastrsc/library\";
import {x} from \"lodash\";
export function onTick(): Action {
    return idle();
}
";
    assert_eq!(
        refused(&[("scripts/main.ts", main), ("scripts/moves.ts", MOVES)], "scripts/main.ts"),
        [
            ("scripts/main.ts".into(), "\"./nope\"".into(), "There is no file scripts/nope.ts.".into()),
            (
                "scripts/main.ts".into(),
                "\"lodash\"".into(),
                "Import from a file of yours, \"./name\", or from \"@fastrsc/library\".".into()
            ),
            ("scripts/main.ts".into(), "west".into(), "scripts/moves.ts exports no `west`.".into()),
            ("scripts/main.ts".into(), "nope".into(), "@fastrsc/library has no `nope`.".into()),
        ]
    );
    let up = "import {x} from \"../../x\";\nexport function onTick(): Action {\n    return idle();\n}\n";
    assert_eq!(
        refused(&[("scripts/main.ts", up)], "scripts/main.ts"),
        [("scripts/main.ts".into(), "\"../../x\"".into(), "\"../../x\" is outside your files.".into())]
    );
    let missing = compile(&Files::new(), "scripts/none.ts").err().expect("refused");
    assert_eq!(missing[0].message, "There is no file scripts/none.ts.");
}

#[test]
fn an_imported_files_errors_are_in_it() {
    let main = "import {east} from \"./moves\";
export function onTick(): Action {
    return east();
}
";
    let broken = "export function east(): Action {\n    return bot.walk(;\n}\n";
    let errors = refused(&[("main.ts", main), ("moves.ts", broken)], "main.ts");
    assert_eq!(errors[0], ("main.ts".into(), "east".into(), "`east` is moves.ts's, which has errors.".into()));
    assert!(errors[1..].iter().all(|e| e.0 == "moves.ts"), "{errors:?}");
}

#[test]
fn only_exports_by_name_are_taken() {
    let lib = "export function east(): Action {\n    return idle();\n}\n";
    let cases = [
        (
            "import east from \"./lib\";",
            "east",
            "A file has no default export. Import by name: import {a} from \"./lib\".",
        ),
        ("import * as lib from \"./lib\";", "* as lib", "Import each name. Import by name: import {a} from \"./lib\"."),
        (
            "export {east} from \"./lib\";",
            "export {east} from \"./lib\";",
            "Export where it is declared: export function f(…) or export const x = ….",
        ),
        (
            "export default function f(): Action {\n    return idle();\n}",
            "export default function f(): Action {\n    return idle();\n}",
            "Export by name: export function f(…), not export default.",
        ),
    ];
    for (line, code, message) in cases {
        let main = format!("{line}\nexport function onTick(): Action {{\n    return idle();\n}}\n");
        let fs = [("main.ts", main.as_str()), ("lib.ts", lib)];
        assert_eq!(refused(&fs, "main.ts"), [("main.ts".into(), code.into(), message.into())], "{line}");
    }
}

#[test]
fn an_action_imported_does_nothing_unless_returned() {
    let main = "import {east as go} from \"./moves\";
export function onTick(): Action {
    go();
    return idle();
}
";
    assert_eq!(
        refused(&[("main.ts", main), ("moves.ts", MOVES)], "main.ts"),
        [("main.ts".into(), "go()".into(), "east(…) does nothing unless returned: return it.".into())]
    );
}

#[test]
fn the_built_in_library_is_a_file_of_the_program() {
    let main = "import {walkTo} from \"@fastrsc/library\";
export function onTick(): Action {
    return walkTo(1, 2);
}
";
    let c = compile(&files(&[("main.ts", main)]), "main.ts").expect("it compiles");
    assert!(c.ir_json().starts_with(&format!("{{\"files\":[\"main.ts\",\"{LIBRARY}\"],")));
    let alone = "export function onTick(): Action {\n    return idle();\n}\n";
    let c = compile(&files(&[("main.ts", alone)]), "main.ts").expect("it compiles");
    assert!(c.ir_json().starts_with("{\"files\":[\"main.ts\"],"), "the library only when imported");
}

#[test]
fn only_a_run_needs_on_tick() {
    let fs = files(&[("lib/moves.ts", MOVES)]);
    assert!(check(&fs, "lib/moves.ts").is_empty());
    assert!(compile_module(&fs, "lib/moves.ts").is_ok());
    let errors = compile(&fs, "lib/moves.ts").err().expect("refused");
    assert_eq!(errors[0].message, "A bot needs `export function onTick(): Action`.");
    let hidden = "function onTick(): Action {\n    return idle();\n}\n";
    assert_eq!(
        refused(&[("a.ts", hidden)], "a.ts"),
        [("a.ts".into(), "onTick".into(), "onTick must be exported.".into())]
    );
}

#[test]
fn compiling_twice_gives_the_same_program() {
    let fs = [
        (
            "scripts/main.ts",
            "import {east} from \"../lib/moves\";\nimport {isEven} from \"../lib/even\";\nexport function onTick(): Action {\n    return isEven(2) ? east() : idle();\n}\n",
        ),
        ("lib/moves.ts", MOVES),
        (
            "lib/even.ts",
            "import {isOdd} from \"./odd\";\nexport function isEven(n: number): boolean {\n    return n == 0 ? true : isOdd(n - 1);\n}\n",
        ),
        (
            "lib/odd.ts",
            "import {isEven} from \"./even\";\nlet calls = 0;\nexport function isOdd(n: number): boolean {\n    calls += 1;\n    return n == 0 ? false : isEven(n - 1);\n}\n",
        ),
    ];
    let first = ir(&fs, "scripts/main.ts");
    for _ in 0..20 {
        assert_eq!(ir(&fs, "scripts/main.ts"), first);
    }
}

#[test]
fn a_script_is_a_file_with_a_script_config() {
    assert!(is_runnable("export const scriptConfig = {lab: {}};"));
    assert!(is_runnable(
        "import {a} from \"./a\";\n\nexport  const\n  scriptConfig: ScriptConfig = {lab: {}};\nlet x = {"
    ));
    assert!(!is_runnable("// export const scriptConfig = {};\nexport function f() {}"));
    assert!(!is_runnable("/* export const scriptConfig */ const s = \"export const scriptConfig\";"));
    assert!(!is_runnable("function f() {\n    export const scriptConfig = 1;\n}"));
    assert!(!is_runnable("const t = `${`export const scriptConfig`}`;"));
    assert!(!is_runnable("export let scriptConfig = {};"));
    assert!(!is_runnable("export const scriptConfigs = {};"));
}
