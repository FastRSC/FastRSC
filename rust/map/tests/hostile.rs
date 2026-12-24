//! JSON a page sends, read in time linear in its length, however it is shaped.

use fastrsc_map::json::Node;
use std::time::{Duration, Instant};

/// An object of as many distinct keys as a page's largest frame holds, and the same with every key repeated.
#[test]
fn an_object_of_many_keys_is_read_in_linear_time() {
    for repeated in [false, true] {
        let mut text = String::from("{");
        let mut i: usize = 0;
        while text.len() < 64 * 1024 - 16 {
            if i > 0 {
                text.push(',');
            }
            let key = if repeated && i % 2 == 1 { i - 1 } else { i };
            text.push_str(&format!("\"{key:x}\":0"));
            i += 1;
        }
        text.push('}');
        let started = Instant::now();
        let node = Node::parse(&text).expect("an object");
        let took = started.elapsed();
        assert_eq!(node.size(), if repeated { i.div_ceil(2) } else { i }, "repeated {repeated}");
        assert!(took < Duration::from_millis(250), "{took:?} for {i} keys, repeated {repeated}");
    }
}
