//! `ClientAddressesTest.an_ipv6_hold_is_keyed_by_its_56`: an IPv6 hold's key is its /56, every /64 of which it
//! holds. A deliberate deviation (design §2, D-ipv6-sanction-prefix).

use fastrsc_addresses::client_addresses::{held, same_hold, sanction_key};

#[test]
fn an_ipv6_hold_is_keyed_by_its_56() {
    assert_eq!(Some("5.6.7.8".to_string()), sanction_key("5.6.7.8:1"));
    assert_eq!(Some("2a01:4f8:1:200:0:0:0:0".to_string()), sanction_key("2a01:4f8:1:2ff:1:2:3:4"));
    assert_eq!(None, sanction_key("junk"));
    let held_56 = held("2a01:4f8:1:2a17::");
    assert_eq!(256, held_56.len());
    assert_eq!("2a01:4f8:1:2a00:0:0:0:0", held_56[0]);
    assert_eq!("2a01:4f8:1:2aff:0:0:0:0", held_56[255]);
    assert_eq!(vec!["5.6.7.8".to_string()], held("5.6.7.8"));
    assert!(same_hold("2a01:4f8:1:2a17::", "2a01:4f8:1:2a00:0:0:0:0"));
    assert!(!same_hold("2a01:4f8:1:2a17::", "2a01:4f8:1:2b00:0:0:0:0"));
    assert!(!same_hold("5.6.7.8", "5.6.7.9"));
}
