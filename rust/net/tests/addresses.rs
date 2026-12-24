//! Address literals and PROXY headers, read and written as Java reads and writes them (`addresses.txt`, `proxy.txt`).

mod common;

use common::{bytes, hex, hex_text, lines, text};
use fastrsc_net::proxy::{self, Header, Read, Refusal};
use fastrsc_net::trusted;

#[test]
fn address_literals_are_read_and_written_as_java_does() {
    let all = lines("addresses");
    assert!(all.len() > 90);
    for (at, f) in all.iter().enumerate() {
        let s = text(&f[1]).expect("a literal");
        let made = match trusted::literal(&s) {
            None => vec!["-".to_string()],
            Some(a) => vec![
                if a.is_ipv4() { "4" } else { "6" }.to_string(),
                trusted::host_address(a),
                trusted::host(a),
                trusted::host_address(trusted::counted(a)),
                trusted::host_address(trusted::prefix(a, 6)),
                trusted::is_loopback(a).to_string(),
            ],
        };
        assert_eq!(f[2..].to_vec(), made, "line {}: {:?}", at + 1, s);
    }
}

fn outcome(r: &Read, given: usize) -> Vec<String> {
    match r {
        Read::Incomplete => vec!["incomplete".to_string()],
        Read::Done { header, used } => {
            let (kind, detail) = match header {
                Header::Proxied(a) => ("proxied", trusted::host_address(*a)),
                Header::Local => ("local", "-".to_string()),
                Header::Absent(b) => ("absent", hex(b)),
            };
            vec![kind.to_string(), detail, (given - used).to_string()]
        }
        Read::Refused { refusal, used } => {
            let kind = match refusal {
                Refusal::Eof(_) => "eof",
                Refusal::Protocol(_) => "protocol",
            };
            vec![kind.to_string(), hex_text(Some(refusal.message())), (given - used).to_string()]
        }
    }
}

#[test]
fn proxy_headers_are_read_as_java_reads_them() {
    let all = lines("proxy");
    assert!(all.len() > 140);
    for (at, f) in all.iter().enumerate() {
        let b = bytes(&f[1]);
        let whole = proxy::read(&b, true);
        assert_eq!(f[2..].to_vec(), outcome(&whole, b.len()), "line {}", at + 1);
        // A stream that comes a byte at a time is read to the same end, and never past where the whole was read.
        let used = match &whole {
            Read::Done { used, .. } | Read::Refused { used, .. } => *used,
            Read::Incomplete => panic!("line {}: a stream that has ended is read to its end", at + 1),
        };
        for n in 0..b.len() {
            match proxy::read(&b[..n], false) {
                Read::Incomplete => assert!(n < used, "line {}: {} bytes do not tell, {} did", at + 1, n, used),
                Read::Done { header, used: u } => {
                    assert_eq!((&Read::Done { header, used: u }, u), (&whole, used), "line {} at {} bytes", at + 1, n);
                }
                Read::Refused { refusal: Refusal::Protocol(m), used: u } => {
                    let early = Read::Refused { refusal: Refusal::Protocol(m), used: u };
                    assert_eq!((&early, u), (&whole, used), "line {} at {} bytes", at + 1, n);
                }
                Read::Refused { refusal: Refusal::Eof(m), .. } => {
                    panic!("line {}: {} before the stream ended", at + 1, m)
                }
            }
        }
    }
}
