//! `SiteSettingsTest`, translated: none means no provider; Discord's endpoints and the identify scope known; the
//! secret from a file or the environment, never the properties, and never printed; the redirect URI from the public
//! URL; and what cannot be used refused by its key.

use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};

use fastrsc_java::properties::Properties;
use fastrsc_java::uri::Uri;
use fastrsc_web::site_settings::{MAX_INVITE, RealmLabel, SiteSettings};

fn of(kv: &[&str]) -> Properties {
    let mut p = Properties::new();
    for pair in kv.chunks(2) {
        p.put(pair[0].to_string(), pair[1].to_string());
    }
    p
}

fn dir(name: &str) -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("site-settings").join(name);
    if dir.exists() {
        std::fs::remove_dir_all(&dir).expect("the case's old directory");
    }
    std::fs::create_dir_all(&dir).expect("the case's directory");
    dir
}

fn read_in(dir: &std::path::Path, p: &Properties) -> Result<SiteSettings, String> {
    let env = |k: &str| (k == "DISCORD_SECRET").then(|| "from-env".to_string());
    SiteSettings::of(p, dir, &env).map_err(|e| e.0)
}

/// `p` read in a directory of its own: the cases run at once, each JUnit's `@TempDir` apart.
fn read(p: &Properties) -> Result<SiteSettings, String> {
    static READS: AtomicUsize = AtomicUsize::new(0);
    read_in(&dir(&format!("read-{}", READS.fetch_add(1, Ordering::Relaxed))), p)
}

#[test]
fn none_is_no_provider() {
    let s = read(&of(&[])).expect("settings");
    assert!(s.providers.is_empty());
    assert!(s.realm_labels.is_empty());
}

#[test]
fn invite_codes_are_a_list_and_never_shown() {
    assert!(!read(&of(&[])).expect("settings").invites.required(), "none: sign-up is open");
    assert!(!read(&of(&["site.invite_codes", " , "])).expect("settings").invites.required(), "empty: sign-up is open");
    let i = read(&of(&["site.invite_codes", " alpha-1, beta2 ,"])).expect("settings").invites;
    assert!(i.required());
    assert_eq!(vec!["alpha-1", "beta2"], i.codes);
    assert!(i.admit(Some("alpha-1")));
    assert!(i.admit(Some(" beta2 ")));
    assert!(!i.admit(Some("Alpha-1")), "a code's case is its own");
    assert!(!i.admit(Some("gamma")));
    assert!(!i.admit(Some("")));
    assert!(!i.admit(None));
    assert!(
        !(format!("{i:?}").contains("alpha")
            || format!("{:?}", read(&of(&["site.invite_codes", "alpha-1"])).expect("settings")).contains("alpha"))
    );
    assert!(read(&of(&["site.invite_codes", "two words"])).is_err());
    assert!(read(&of(&["site.invite_codes", &"x".repeat(MAX_INVITE + 1)])).is_err());
}

#[test]
fn a_realms_label_is_its_own_key() {
    let s = read(&of(&[
        "site.realm.radium.label",
        " Authentic ",
        "site.realm.kimchi.label",
        "Custom content",
        "site.realm.blank.label",
        " ",
    ]))
    .expect("settings");
    let want = [
        ("kimchi".to_string(), RealmLabel { text: "Custom content".to_string(), href: None }),
        ("radium".to_string(), RealmLabel { text: "Authentic".to_string(), href: None }),
    ];
    assert_eq!(want.into_iter().collect::<std::collections::BTreeMap<_, _>>(), s.realm_labels);
    assert!(read(&of(&["site.realm.a.b.label", "x"])).is_err());
}

#[test]
fn a_realms_label_links_to_a_site_path_or_an_https_url() {
    let s = read(&of(&[
        "site.realm.kimchi.label",
        "Custom content",
        "site.realm.kimchi.label_href",
        " /faq#what-custom-content-does-kimchi-have ",
        "site.realm.radium.label",
        "Authentic",
        "site.realm.radium.label_href",
        "https://rsc.vet/wiki/index.php/RSC_Cabbage#RSC_Coleslaw",
    ]))
    .expect("settings");
    assert_eq!(
        Some(&RealmLabel {
            text: "Custom content".to_string(),
            href: Some("/faq#what-custom-content-does-kimchi-have".to_string())
        }),
        s.realm_labels.get("kimchi")
    );
    assert_eq!(
        Some("https://rsc.vet/wiki/index.php/RSC_Cabbage#RSC_Coleslaw"),
        s.realm_labels["radium"].href.as_deref()
    );
    for bad in [
        "faq",
        "//evil.example/x",
        "/\\evil.example",
        "/a b",
        "http://example.com/",
        "javascript:alert(1)",
        "https:///nohost",
    ] {
        assert!(read(&of(&["site.realm.kimchi.label", "x", "site.realm.kimchi.label_href", bad])).is_err(), "{bad}");
    }
    assert!(read(&of(&["site.realm.kimchi.label_href", "/faq"])).is_err());
    assert!(read(&of(&["site.realm.a.b.label_href", "/faq"])).is_err());
}

#[test]
fn discord_is_known_and_its_secret_never_shown() {
    let dir = dir("discord");
    std::fs::write(dir.join("secret"), "from-file\n").expect("written");
    let s = read_in(
        &dir,
        &of(&[
            "site.public_url",
            "https://fastrsc.example/",
            "site.oauth.providers",
            "discord",
            "site.oauth.discord.client_id",
            "123",
            "site.oauth.discord.client_secret_file",
            "secret",
        ]),
    )
    .expect("settings");
    let p = &s.providers[0];
    assert_eq!("from-file", p.client_secret);
    assert_eq!("identify", p.scope);
    let uri = |s: &str| Uri::parse(s).expect("a URI");
    assert_eq!(uri("https://discord.com/oauth2/authorize"), p.authorize_url);
    assert_eq!(uri("https://discord.com/api/oauth2/token"), p.token_url);
    assert_eq!(uri("https://discord.com/api/users/@me"), p.user_url);
    assert_eq!("id global_name", format!("{} {}", p.subject_field, p.display_field));
    assert!(p.pkce);
    assert_eq!(uri("https://fastrsc.example/api/auth/oauth/discord/callback"), s.redirect_uri(p));
    assert!(!format!("{p:?}").contains("from-file"));
    let env = read(&of(&[
        "site.public_url",
        "https://fastrsc.example",
        "site.oauth.providers",
        "discord",
        "site.oauth.discord.client_id",
        "123",
        "site.oauth.discord.client_secret_env",
        "DISCORD_SECRET",
    ]))
    .expect("settings");
    assert_eq!("from-env", env.providers[0].client_secret);
}

#[test]
fn what_cannot_be_used_is_refused_by_its_key() {
    let e = read(&of(&[
        "site.oauth.providers",
        "discord",
        "site.oauth.discord.client_id",
        "123",
        "site.oauth.discord.client_secret_env",
        "DISCORD_SECRET",
    ]))
    .expect_err("refused");
    assert!(e.starts_with("site.public_url"), "{e}");
    let e = read(&of(&[
        "site.public_url",
        "https://x.example",
        "site.oauth.providers",
        "discord",
        "site.oauth.discord.client_id",
        "123",
    ]))
    .expect_err("refused");
    assert!(e.contains("client_secret"), "{e}");
    let e = read(&of(&[
        "site.public_url",
        "https://x.example",
        "site.oauth.providers",
        "discord",
        "site.oauth.discord.client_id",
        "123",
        "site.oauth.discord.client_secret_env",
        "UNSET",
    ]))
    .expect_err("refused");
    assert!(e.contains("empty"), "{e}");
    let e = read(&of(&[
        "site.public_url",
        "https://x.example",
        "site.oauth.providers",
        "gitlab",
        "site.oauth.gitlab.client_id",
        "1",
        "site.oauth.gitlab.client_secret_env",
        "DISCORD_SECRET",
    ]))
    .expect_err("refused");
    assert!(e.contains("authorize_url"), "another provider names its endpoints: {e}");
    assert!(read(&of(&["site.public_url", "javascript:alert(1)"])).is_err());
}
