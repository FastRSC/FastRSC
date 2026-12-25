//! The cards' angles take Java's `Math.sin` and `Math.cos` of `Math.toRadians`: each angle's, bit for bit, as the JDK
//! gives them.

use fastrsc_realm_http::card3d::card_angle::{self, ALL};

/// Degrees, then `Math.sin(Math.toRadians(d))` and `Math.cos(Math.toRadians(d))` as `Double.doubleToRawLongBits`.
const JAVA: [(i32, u64, u64); 9] = [
    (0, 0x0, 0x3ff0000000000000),
    (45, 0x3fe6a09e667f3bcc, 0x3fe6a09e667f3bcd),
    (55, 0x3fea367e59158747, 0x3fe25abcf87c4979),
    (90, 0x3ff0000000000000, 0x3c91a62633145c07),
    (135, 0x3fe6a09e667f3bcd, 0xbfe6a09e667f3bcc),
    (180, 0x3ca1a62633145c07, 0xbff0000000000000),
    (225, 0xbfe6a09e667f3bcc, 0xbfe6a09e667f3bce),
    (270, 0xbff0000000000000, 0xbcaa79394c9e8a0a),
    (315, 0xbfe6a09e667f3bce, 0x3fe6a09e667f3bcb),
];

#[test]
fn every_angles_sines_and_cosines_are_the_jdks() {
    for (d, sin, cos) in JAVA {
        let a = card_angle::of(d, d);
        assert_eq!(sin, a.sin_yaw().to_bits(), "sin {d}");
        assert_eq!(cos, a.cos_yaw().to_bits(), "cos {d}");
        assert_eq!(sin, a.sin_pitch().to_bits(), "sin {d}");
        assert_eq!(cos, a.cos_pitch().to_bits(), "cos {d}");
    }
    for a in ALL.iter() {
        assert!(JAVA.iter().any(|(d, _, _)| f64::from(*d) == a.yaw), "{}", a.id);
        assert!(JAVA.iter().any(|(d, _, _)| f64::from(*d) == a.pitch), "{}", a.id);
    }
}
