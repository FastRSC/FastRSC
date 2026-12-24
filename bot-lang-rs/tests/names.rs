//! A fixed set's names (src/sets.rs): a string literal the compiler marks as one, and a host's answer of one, is the
//! string it names to the script, and its id to the host.

use bot_lang::api::{Command, CompareOp, Name};
use bot_lang::sets::Set;
use bot_lang::{Cx, Host, Machine, Made, Program, Value};

/// A host on Kimchi, in the Accurate style, whose `level` notes whether its skill came as a set's name.
#[derive(Default)]
struct Names {
    asked: Vec<bool>,
}

impl Host for Names {
    type Packet = u32;

    fn kind_name(&self, _: u8) -> &str {
        "thing"
    }

    fn thing_kind(&self, _: u8) -> Option<u16> {
        None
    }

    fn bot(&mut self, cx: &mut Cx<u32>, name: Name, args: Option<&[Value<u32>]>) -> Value<u32> {
        match name {
            Name::Realm => Value::Sym { set: Set::Realm, id: Set::Realm.id("kimchi").expect("kimchi") },
            Name::CombatStyle => Value::Sym { set: Set::CombatStyle, id: 2 },
            Name::Level => {
                let a = &args.expect("a skill")[0];
                self.asked.push(matches!(a, Value::Sym { set: Set::Skill, .. }));
                Value::Num(if cx.str(a) == Some("Hits") { 10.0 } else { 1.0 })
            }
            _ => Value::Num(5.0),
        }
    }

    fn member(&mut self, _: &mut Cx<u32>, _: u8, _: u64, _: Name, _: Option<&[Value<u32>]>) -> Value<u32> {
        Value::Undef
    }

    fn command(&mut self, cx: &mut Cx<u32>, cmd: Command, _: &[Value<u32>]) -> Made<u32> {
        Made::Packet { packet: cmd as u32, why: cx.text("go"), idle: cmd == Command::Idle }
    }

    fn compare(
        &mut self,
        _: &mut Cx<u32>,
        _: Option<(u8, u64)>,
        _: Name,
        _: &[Value<u32>],
        _: CompareOp,
        _: f64,
    ) -> Option<bool> {
        None
    }

    fn def(&mut self, cx: &mut Cx<u32>, _: u8, _: i32, _: Name) -> Value<u32> {
        cx.text("")
    }

    fn lookup(&mut self, _: &mut Cx<u32>, kind: u8, _: bool, _: &Value<u32>) -> Result<Value<u32>, Value<u32>> {
        Ok(Value::Def { kind, id: 1 })
    }

    fn lacks(&mut self, _: &mut Cx<u32>, _: &Value<u32>) -> Option<Value<u32>> {
        None
    }
}

const SCRIPT: &str = r#"let out = "";
let style: CombatStyle = "Accurate";
const kept = new Map<string, number>();

export function onTick(): Action {
    const kimchi = "kim" + "chi";
    const hits = "Hi" + "ts";
    kept.set(bot.realm, 1);
    kept.set(style, 2);
    out =
        `${bot.realm}|${bot.realm === "kimchi"}|${bot.realm === kimchi}|${bot.realm != "radium"}|${bot.combatStyle === style}|${kept.get(kimchi)}|` +
        `${kept.get("Accurate")}|${[bot.realm].includes(kimchi)}|${[kimchi].indexOf(bot.realm)}|${bot.realm.length}|${bot.realm + "!"}|${style}|${bot.level("Hits")}|${bot.level(hits)}`;
    return idle();
}
"#;

/// Where its place declares a set (an argument, a variable's type, a loadout's item), or it is compared with a fact
/// or a member the host answers with one, a string literal is marked as of the set; one the set has not, and one
/// whose place declares none, are not.
#[test]
fn a_literal_is_marked_as_of_the_set_its_place_declares() {
    let src = r#"export function onTick(): Action {
    const step = bot.route(1, 2);
    if (step?.kind === "walk") return idle();
    const free = "Hits";
    if (bot.level(free) > 0 && bot.realm == "radium") return bot.ensureLoadout({items: [{item: "Lobster", amount: 1}]});
    return done();
}
"#;
    let mut files = bot_lang_compile::Files::new();
    files.insert("main.ts".to_owned(), src.to_owned());
    let ir = bot_lang_compile::compile(&files, "main.ts").unwrap_or_else(|e| panic!("{e:?}")).ir_json();
    let marked = |v: &str| ir.matches(&format!("\"v\":\"{v}\",\"set\":")).count();
    assert_eq!([marked("walk"), marked("radium"), marked("Lobster"), marked("Hits")], [1, 1, 1, 0], "{ir}");
    for set in ["Kind", "Realm", "ItemName"] {
        assert!(ir.contains(&format!("\"set\":\"{set}\"")), "{set}: {ir}");
    }
}

#[test]
fn a_name_of_a_set_is_its_text_to_the_script_and_its_id_to_the_host() {
    let mut files = bot_lang_compile::Files::new();
    files.insert("main.ts".to_owned(), SCRIPT.to_owned());
    let c = bot_lang_compile::compile(&files, "main.ts").unwrap_or_else(|e| panic!("{e:?}"));
    let ir = c.ir_json();
    for set in ["Realm", "CombatStyle", "Skill"] {
        assert!(ir.contains(&format!("\"set\":\"{set}\"")), "a literal of {set} in {ir}");
    }
    let p = Program::load(&ir).expect("a program");
    let mut host = Names::default();
    let mut m = Machine::new();
    let mut bot = m.start(&p, &mut host).expect("a start");
    let o = m.tick(&p, &mut bot, &mut host, false);
    assert!(o.error().is_none(), "{:?}", o.error());
    let i = p.globals().position(|(n, _)| n == "out").expect("out");
    assert_eq!(
        m.literal(&p, &host, &bot.globals()[i]),
        "\"kimchi|true|true|true|true|1|2|true|0|6|kimchi!|Accurate|10|10\""
    );
    assert_eq!(host.asked, [true, false], "the literal's skill an id, the computed one a text");
}
