//! `URLEncoder.encode(s, StandardCharsets.UTF_8)`: the form encoding, `a`-`z`, `A`-`Z`, `0`-`9`, `.`, `-`, `*` and
//! `_` as they are, a space as `+`, every other character as its UTF-8 bytes, each `%` and two upper-case hex digits.

pub fn encode(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for &b in s.as_bytes() {
        match b {
            b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'.' | b'-' | b'*' | b'_' => out.push(b as char),
            b' ' => out.push('+'),
            _ => {
                const HEX: &[u8; 16] = b"0123456789ABCDEF";
                out.push('%');
                out.push(HEX[usize::from(b >> 4)] as char);
                out.push(HEX[usize::from(b & 15)] as char);
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    #[test]
    fn encodes_as_the_form_encoding() {
        assert_eq!("a+b*%7E.-_%2F%3A%3F%3D%26", super::encode("a b*~.-_/:?=&"));
        assert_eq!("%C3%A9%E2%82%AC%F0%9F%98%80", super::encode("é€😀"));
        assert_eq!("", super::encode(""));
    }
}
