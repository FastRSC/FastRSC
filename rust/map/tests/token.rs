//! Map tokens against Java's: `vectors/token-vectors.txt`, written by `vectors/TokenVectors.java` against the server's
//! jar. Each token Java signed is signed alike here, and each token Java read, of every shape, is taken or refused
//! alike, with the same reason.

use fastrsc_map::map_token::{Audience, MapToken, TokenError};

const NOW: i64 = 1_000_000;

fn k9() -> Vec<u8> {
    (0..32u32).map(|i| (i * 37 + 1) as u8).collect()
}

fn key(id: i64) -> Option<Vec<u8>> {
    match id {
        7 => Some(vec![b'k'; 32]),
        9 => Some(k9()),
        _ => None,
    }
}

fn opt(s: &str) -> Option<String> {
    (s != "null").then(|| s.to_string())
}

fn list(s: &str) -> Vec<String> {
    if s.is_empty() { Vec::new() } else { s.split(',').map(str::to_string).collect() }
}

fn token(f: &[&str]) -> MapToken {
    MapToken {
        realm: f[0].to_string(),
        audience: match f[1] {
            "public" => Audience::Public,
            "owner" => Audience::Owner,
            "staff" => Audience::Staff,
            "site" => Audience::Site,
            other => panic!("an audience {other}"),
        },
        login: opt(f[2]),
        characters: list(f[3]),
        group: f[4].parse().expect("a group"),
        chat: f[5] == "true",
        pms: f[6] == "true",
        details: f[7] == "true",
        follows: list(f[8]),
        control: list(f[9]),
        session: opt(f[10]),
        checked_ms: f[11].parse().expect("ms"),
        expires: f[12].parse().expect("s"),
    }
}

fn fields(t: &MapToken) -> String {
    [
        t.realm.clone(),
        t.audience.wire().to_string(),
        t.login.clone().unwrap_or_else(|| "null".into()),
        t.characters.join(","),
        t.group.to_string(),
        t.chat.to_string(),
        t.pms.to_string(),
        t.details.to_string(),
        t.follows.join(","),
        t.control.join(","),
        t.session.clone().unwrap_or_else(|| "null".into()),
        t.checked_ms.to_string(),
        t.expires.to_string(),
    ]
    .join("|")
}

#[test]
fn signs_and_reads_as_java_does() {
    let text = include_str!("vectors/token-vectors.txt");
    let (mut signs, mut verifies) = (0, 0);
    let mut pending: Option<(i64, MapToken)> = None;
    for line in text.lines() {
        let f: Vec<&str> = line.split('\t').collect();
        match f[0] {
            "fields" => {
                let parts: Vec<&str> = f[2].split('|').collect();
                pending = Some((f[1].parse().expect("an id"), token(&parts)));
            }
            "sign" => {
                let (id, t) = pending.take().expect("fields first");
                assert_eq!(t.sign(id, &key(id).expect("a key")), f[1], "{t:?} signed by {id}");
                signs += 1;
            }
            "verify" => {
                let got = MapToken::verify(f[1], "r", NOW, &key);
                match (f[2], got) {
                    ("ok", Ok(t)) => assert_eq!(fields(&t), f[3], "{}", f[1]),
                    ("refused", Err(TokenError::Refused(m))) => assert_eq!(m, f[3], "{}", f[1]),
                    ("failed", Err(TokenError::Failed(_))) => {}
                    (want, got) => panic!("{}: Java {want} {}, here {got:?}", f[1], f.get(3).unwrap_or(&"")),
                }
                verifies += 1;
            }
            other => panic!("a line {other}"),
        }
    }
    assert!(signs == 22 && verifies > 60, "{signs} signed, {verifies} read");
}

#[test]
fn a_token_says_what_it_may_follow_and_control() {
    let t = MapToken {
        realm: "r".into(),
        audience: Audience::Staff,
        login: Some("mod".into()),
        characters: Vec::new(),
        group: 1,
        chat: false,
        pms: false,
        details: false,
        follows: vec!["Zed".into()],
        control: vec!["Mod_Al".into()],
        session: Some("s".into()),
        checked_ms: 0,
        expires: NOW,
    };
    assert!(t.may_follow("zed") && t.may_follow(" ZED ") && !t.may_follow("Zedd"));
    assert!(t.may_control("mod al") && !t.may_control("modal"));
    let owner = MapToken { audience: Audience::Owner, follows: vec!["*".into()], ..t };
    assert!(!owner.may_follow("anyone"));
}
