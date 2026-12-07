#![no_main]

libfuzzer_sys::fuzz_target!(|data: &[u8]| fastrsc_fuzz::targets::channel_frames(data));
