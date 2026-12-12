#![no_main]

libfuzzer_sys::fuzz_target!(|data: &[u8]| bot_lang_fuzz::targets::bot_compile(data));
