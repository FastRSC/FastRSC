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
