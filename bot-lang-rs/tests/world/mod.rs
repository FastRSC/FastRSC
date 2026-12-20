//! A host for the tests of objects (sets.rs, objects.rs): `bot.x` an input, `bot.npcs()` as many things seen as asked,
//! and how a test compiles, starts and ticks a script on it.

#![allow(dead_code)]

use bot_lang::api::{Command, CompareOp, Name};
use bot_lang::mem::{BotImage, MemStore, MemoryStore, Shared};
use bot_lang::{Bot, Cx, Host, Inputs, Machine, Made, Program, Value};
use std::cell::RefCell;
use std::rc::Rc;

/// A host whose `bot.x` is `x`, an input by its name, its version `x`.
pub struct World {
    pub x: f64,
    pub read: Vec<(u64, u64)>,
    /// How many NPCs `bot.npcs()` answers, each a handle of its own.
    pub npcs: u64,
    /// The memory its bots share, where they have one.
    pub store: Option<Rc<RefCell<MemStore>>>,
}

impl Inputs for World {
    fn depended(&mut self, out: &mut Vec<(u64, u64)>) {
        out.append(&mut self.read);
    }

    fn version(&mut self, _: u64) -> u64 {
        self.x as u64
    }
}

impl Host for World {
    type Packet = u32;

    fn kind_name(&self, _: u8) -> &str {
        "npc"
    }

    fn bot(&mut self, cx: &mut Cx<u32>, name: Name, _: Option<&[Value<u32>]>) -> Value<u32> {
        self.read.push((name as u64, self.x as u64));
        if name == Name::Npcs {
            let start = cx.list_start();
            for k in 0..self.npcs {
                let h = cx.handle(0, k);
                cx.push_item(h);
            }
            return cx.list_from(start);
        }
        match name {
            Name::Now => Value::Tick(0.0, 0),
            Name::X => Value::Num(self.x),
            _ => Value::Num(0.0),
        }
    }

    fn member(&mut self, _: &mut Cx<u32>, _: u8, _: u64, _: Name, _: Option<&[Value<u32>]>) -> Value<u32> {
        Value::Num(0.0)
    }

    fn command(&mut self, cx: &mut Cx<u32>, cmd: Command, args: &[Value<u32>]) -> Made<u32> {
        let n = match args.first() {
            Some(Value::Num(n)) => *n as u32,
            _ => 0,
        };
        Made::Packet { packet: n, why: cx.text("go"), idle: cmd == Command::Idle }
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
        cx.text("Logs")
    }

    fn lookup(&mut self, _: &mut Cx<u32>, kind: u8, _: bool, _: &Value<u32>) -> Result<Value<u32>, Value<u32>> {
        Ok(Value::Def { kind, id: 1 })
    }

    fn lacks(&mut self, _: &mut Cx<u32>, _: &Value<u32>) -> Option<Value<u32>> {
        None
    }

    fn shared(&mut self) -> Shared {
        self.store.as_ref().map_or_else(Shared::default, |s| s.borrow().shared())
    }

    fn peer_memory(&mut self, name: &str) -> Option<Rc<BotImage>> {
        self.store.as_ref()?.borrow().peer(name)
    }
}

pub fn compile(src: &str) -> Program {
    let mut files = bot_lang_compile::Files::new();
    files.insert("main.ts".to_owned(), src.to_owned());
    let c = bot_lang_compile::compile(&files, "main.ts")
        .unwrap_or_else(|e| panic!("{}", e.iter().map(|e| e.message.as_str()).collect::<Vec<_>>().join("; ")));
    Program::load(&c.ir_json()).expect("a program")
}

pub fn refused(src: &str) -> String {
    let mut files = bot_lang_compile::Files::new();
    files.insert("main.ts".to_owned(), src.to_owned());
    match bot_lang_compile::compile(&files, "main.ts") {
        Ok(_) => panic!("compiled: {src}"),
        Err(e) => e.iter().map(|e| e.message.as_str()).collect::<Vec<_>>().join("; "),
    }
}

/// A started bot of `src`, and its machine.
pub fn started(src: &str) -> (Program, Machine<u32>, Bot<u32>, World) {
    let p = compile(src);
    let mut m = Machine::new();
    let mut host = World { x: 3.0, read: Vec::new(), npcs: 0, store: None };
    let bot = m.start(&p, &mut host).expect("a start");
    (p, m, bot, host)
}

/// A top-level variable, as a template shows it.
pub fn shown(p: &Program, m: &Machine<u32>, bot: &Bot<u32>, host: &World, name: &str) -> String {
    let i = p.globals().position(|(n, _)| n == name).expect("the variable");
    m.show(p, host, &bot.globals()[i])
}

/// The tick's fault, or none.
pub fn tick(p: &Program, m: &mut Machine<u32>, bot: &mut Bot<u32>, host: &mut World) -> Option<String> {
    let o = m.tick(p, bot, host, false);
    o.error().map(|e| e.message.clone())
}
