//! Source the parser refuses (src/syntax.rs), in time that grows with its length.

use std::time::{Duration, Instant};

use bot_lang_compile::{Files, compile};

/// The fuzzing's finding of 2026-12: each `a<[{[` doubled the time oxc 0.158 took to refuse the script, 0.7 s for 100
/// bytes, as it tried each `<` as type arguments and again as a comparison.
#[test]
fn nested_type_argument_guesses_are_refused_at_once() {
    let files: Files = [("main.ts".to_owned(), "a<[{[".repeat(24))].into();
    let started = Instant::now();
    let errors = compile(&files, "main.ts").err().expect("it does not compile");
    assert!(started.elapsed() < Duration::from_secs(2), "refused after {:?}", started.elapsed());
    assert_eq!(errors.len(), 1, "{errors:#?}");
}
