//! `Cursors`: a cursor sealed here opens to itself; none stays none; anything else is refused as not a cursor.

use fastrsc_admin::accounts::Refusal;
use fastrsc_web::cursors::{open, seal};

#[test]
fn a_cursor_sealed_here_opens_and_no_other_does() {
    let sealed = seal(Some("1700000000000:42")).expect("sealed");
    assert!(
        !sealed.contains("1700000000000") && !sealed.contains('=') && !sealed.contains('+') && !sealed.contains('/')
    );
    assert_eq!(Ok(Some("1700000000000:42".to_string())), open(Some(&format!(" {sealed} "))).map_err(|e| e.kind()));
    assert_ne!(sealed, seal(Some("1700000000000:42")).expect("sealed"), "a nonce of its own each time");
    assert_eq!(None, seal(None));
    assert_eq!(Ok(None), open(None).map_err(|e| e.kind()));
    assert_eq!(Ok(None), open(Some("  ")).map_err(|e| e.kind()));
    let mut forged = sealed.into_bytes();
    let last = forged.len() - 2;
    forged[last] = if forged[last] == b'A' { b'B' } else { b'A' };
    for bad in [String::from_utf8(forged).expect("text"), "abc".to_string(), "not base64!".to_string()] {
        let e = open(Some(&bad)).expect_err("refused");
        assert_eq!((Refusal::Rules, "not a cursor"), (e.kind(), e.message()), "{bad}");
    }
}
