//! A custom client's registration (`fastrsc.server.login.RegisterRequest`).

use fastrsc_java::{regex, string as jstr};
use fastrsc_prelogin::login::{self, Buf};
use fastrsc_prelogin::usernames;

/// A custom client's registration (LoginPacketHandler.java:729-743, the inauthentic branch): the username, password
/// and email, each up to a newline; the username's characters outside the name set made spaces, then sanitized as
/// `CharacterCreateRequest`'s constructor does (CharacterCreateRequest.java:50-60).
///
/// `session` is the connection's ordinal. `arrival` is the order the pass handed it over in, behind the username in
/// the batch's sort.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RegisterRequest {
    pub session: u32,
    pub username: String,
    pub password: String,
    pub email: String,
    pub arrival: i64,
}

impl RegisterRequest {
    pub fn parse(session: u32, payload: &[u8], arrival: i64) -> RegisterRequest {
        let mut input = Buf::new(payload);
        let user = jstr::trim(&login::line(&mut input)).to_string();
        let password = jstr::trim(&login::line(&mut input)).to_string();
        let user = regex::replace_all(&user, r"[^=,\da-zA-Z\s]|(?<!,)\s", " ").expect("a line of the packet's bytes");
        let email = jstr::trim(&login::line(&mut input)).to_string();
        RegisterRequest { session, username: usernames::sanitize(&user), password, email, arrival }
    }

    /// The batch's sort key ahead of the arrival: the username.
    pub fn order_key(&self) -> &str {
        &self.username
    }
}

fn separator(b: u8) -> bool {
    b == b' ' || b == b'_' || b == b'-'
}

/// `isDisallowedUsername` (CharacterCreateRequest.java:317-394): a rot13 word anywhere in the name, 1 read as i and
/// 0 as o; a staff word as the whole name or set apart by a space, underscore or dash; "global"; the friends list's
/// reserved names.
pub fn disallowed(username: &str, can_contain_mod: bool, can_equal_global: bool) -> bool {
    let user = jstr::to_lower_case(username).replace('1', "i").replace('0', "o");
    if DISALLOWED.iter().any(|word| user.contains(&rot13(word))) {
        return true;
    }
    if !can_contain_mod {
        // The characters tested are ASCII, so the name's UTF-8 bytes answer as its UTF-16 units do.
        let bytes = user.as_bytes();
        for word in STAFF {
            let Some(index) = user.find(word) else { continue };
            if user == word {
                return true;
            }
            let end = index + word.len();
            if index == 0 {
                if separator(bytes[end]) {
                    return true;
                }
                continue;
            }
            let after = if bytes.len() == end { b' ' } else { bytes[end] };
            if separator(bytes[index - 1]) && separator(after) {
                return true;
            }
        }
    }
    if !can_equal_global && user == "global" {
        return true;
    }
    user == "invalid_name" || user == "invalid name"
}

/// `StringUtil.rot13`: letters turned by 13, case kept.
fn rot13(s: &str) -> String {
    s.chars()
        .map(|c| match c {
            'a'..='z' => (b'a' + (c as u8 - b'a' + 13) % 26) as char,
            'A'..='Z' => (b'A' + (c as u8 - b'A' + 13) % 26) as char,
            _ => c,
        })
        .collect()
}

const STAFF: [&str; 10] =
    ["m0d", "mod", "moderator", "mordorator", "admin", "administrator", "afman", "owner", "jagex", "java"];

#[rustfmt::skip]
const DISALLOWED: [&str; 334] = [
    "13vgpu", "n d  c", "n d c", "nqz1a", "nqzva", "nqzvavfgengbe", "nszna", "nubyr", "nany", "naqerj gngr", "nahf",
    "nd c", "ndc", "nefr", "nff", "nffu01r", "nffubyr", "nheben", "o d  c", "o d c", "o0are", "onyf", "onfgneq",
    "oryyraq", "ovngpu", "ovpu", "ovqra", "ovrgpuf", "ovyy pyvagba", "ovbgpu", "ovgpu", "owgpu", "oybwbo",
    "oybbqent", "obyybpx", "obaqntr", "obare", "obbo", "obbgl", "oernfg", "ohxxnxr", "ohgg", "ohgg cyht",
    "ohggcyht", "p.h.z", "p0px", "pnpx", "puvatpubat", "puvax", "puvg", "pyvg", "pbpnvar", "pbpx", "pbx", "pbaqbz",
    "pbba", "penc", "pelcgb", "phpx", "phz", "phavyvat", "phag", "q33m", "qrrm", "qvpx", "qvwpx", "qvx", "qvyqb",
    "qwpx", "qbanyq gehzc", "rwnphyng", "rerpg", "rerpgvba", "rkperzrag", "rkpergr", "snpx", "snpxvat", "snrprf",
    "snt", "snttbg", "sntbg", "snx", "snaal", "snd", "sneg", "sng junyr", "spx", "sphx", "srpx", "srx", "sryng",
    "srghf", "stg", "suhpx", "sbp", "sbrx", "sbx", "sbbx", "sberfxva", "serr cnyrfgvar", "shpx", "shpxgneq",
    "shvpx", "shx", "shxp", "shd", "shk", "tnat onat", "tnatonat", "travgny", "tbg gur onyyf", "unznf", "uvgyre",
    "ubbxre", "ubeavr", "ubeal", "ulzra", "v jnf zhgrq", "vfvf", "wntrk", "wnin", "wvunq", "whatyrohaal", "xnznyn",
    "xarrtebj", "xd c", "xd crg", "xjrre", "ynql obl", "ynqlobl", "yrfob", "yvogneq", "yvpx", "ywpx", "z0q",
    "znfgreongvat", "znfgheongr", "zvqqtrg", "zvqtrg", "zbq", "zbqrengbe", "zbqehar", "zhfgreongr", "a1tn", "a1tt",
    "a1te", "anxrq", "anmv", "artre", "arteb", "atrtru", "avt obar", "avt obarf", "avtn", "avtne", "avtre", "avtt",
    "avttn", "avttnu", "avttrne", "avttrre", "avttre", "avtttre", "avttttre", "avttbe", "avtthu", "avtthe",
    "avtyrg", "avte", "avten", "avcyr", "avddre", "aytre", "aytt", "ayttre", "ahqr", "ahgf", "bcraefp", "c33a",
    "c33a0e", "cnrqb", "cnrqbcuvyr", "cnagl", "cnff", "cnfjbeq", "crqb", "crqbcuvyr", "crr crr", "crra0e", "crrabe",
    "crrcrr", "cravf", "cunt", "cuhpx", "cuhx", "cvzc", "cvarzryba", "cvff", "cvffubyr", "cbb", "cbb cbb", "cbbc",
    "cbbcbb", "cbepuzbaxrl", "cbea", "cbeauho", "cbjregevccvat", "cerfreingvba", "cevp", "cebfgvghg", "cebfgvghgr",
    "cebfgvghgvba", "chppl", "chu frr", "chup", "chufrr", "chfv", "chff", "chffrr", "chffvrf", "chffl", "chfl",
    "chgva", "cjbeq", "dhrre", "enturnq", "enc1fg", "encr", "encre", "encvat", "encvfg", "erpghz", "erttva",
    "ergneq", "ergneqrq", "ergneg", "euncr", "efp qnja", "efp qlanfgl", "efp rzh", "efp eri", "efp eribyhgvba",
    "efp ina", "efp inavyyn", "efpq", "efpqnja", "efpqlanfgl", "efprzh", "efprzhyngvba", "efpe", "efperi", "efpi",
    "efpina", "efpinavyyn", "efcvfg", "fnaqavttre", "fpuvg", "fperj", "fpebghz", "frzra", "frk", "frk7", "fu1g",
    "fung", "fur znyr", "furznyr", "furg", "fuvg", "fuwg", "fuybat", "fug", "fugv", "fvrnt urvy", "fvrt urvy",
    "fvug", "fynt", "fyncre", "fyvg", "fybcrurnq", "fyhg", "fzrt", "favttre", "fbsggg", "fcnax", "fcnfgvp",
    "fcrnepuhpxre", "fcrez", "fcvp", "fchax", "fgnyva", "fgnyx", "fhpx", "fhvpvqny", "fhvpvqr", "gnvag", "gnzcba",
    "grfgvpyr", "guebo", "gvg", "gvgf", "gwgf", "gbzjnat", "genavr", "genaavr", "genaavrf", "genaal", "genaftraqre",
    "genafftraqre", "genafirfgvgr", "genal", "gehzc", "gheq", "gjng", "haqerff", "he fb fnq", "hevangr", "hevar",
    "inqtr", "inttvan", "intvan", "intbb", "ivoengbe", "ivetva", "jnat", "jnax", "jnaxvat", "jrrq", "jryphz",
    "junyr phz", "junyrphz", "juber", "jvyyl", "jbc", "mvccreurnq",
];
