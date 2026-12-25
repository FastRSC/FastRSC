#![no_main]

libfuzzer_sys::fuzz_target!(init: fastrsc_world_fuzz::init(), |data: &[u8]| fastrsc_world_fuzz::world_packets(data));
