#![no_main]

libfuzzer_sys::fuzz_target!(init: fastrsc_world_fuzz::lives::init(), |data: &[u8]| fastrsc_world_fuzz::lives::world_lives(data));
