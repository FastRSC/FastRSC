#![no_main]

libfuzzer_sys::fuzz_target!(|data: &[u8]| fastrsc_server_fuzz::targets::server_internal(data));
