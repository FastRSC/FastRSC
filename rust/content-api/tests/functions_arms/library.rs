//! The library's objects as content prints and compares them, the dates, the custom events, the sleep words, the
//! bank's quick open, the spells' runes, the names and the reloads: FunctionVectors.java's `facade5` calls.

use super::{Args, Show, handler, show};
use fastrsc_content_api::api::constants::spells::Spells;
use fastrsc_content_api::api::event::custom::holiday_drop_event::HolidayDropEvent;
use fastrsc_content_api::api::event::custom::hourly_npc_loot_event::HourlyNpcLootEvent;
use fastrsc_content_api::api::event::custom::hourly_reset_event::HourlyResetEvent;
use fastrsc_content_api::api::event::custom::npc_loot_event::NpcLootEvent;
use fastrsc_content_api::api::model::entity::ground_item::GroundItem;
use fastrsc_content_api::api::model::global_message::GlobalMessage;
use fastrsc_content_api::api::model::point::Point;
use fastrsc_content_api::api::net::rsc::handlers::spell_handler;
use fastrsc_content_api::api::util::random_username;
use fastrsc_content_api::api::util::rsc::{appearance_retro_converter, captcha_generator};
use fastrsc_content_api::cx::Cx;
use fastrsc_content_api::eng::handles::of;
use fastrsc_content_api::ext::fastrsc::server::login::admin_only_names;
use fastrsc_content_api::ext::fastrsc::server::net::client_addresses;
use fastrsc_content_api::ext::java::io::file::File;
use fastrsc_content_api::ext::java::lang::object::Object;
use fastrsc_content_api::ext::java::text::date_format;
use fastrsc_content_api::ext::java::util::date::Date;
use fastrsc_content_api::fault::{Fault, Result};
use fastrsc_content_api::handle::{HandleType, Obj};
use fastrsc_content_api::lang::List;
use std::cell::RefCell;
use std::collections::HashMap;

thread_local! {
    /// The events the generator makes between its calls, by the calls that read them.
    static MADE: RefCell<HashMap<String, fastrsc_content_api::handle::Handle>> = RefCell::new(HashMap::new());
}

impl Show for Point {
    fn show(&self, cx: &Cx) -> String {
        format!("pt:{},{}", self.get_x(cx).expect("a point"), self.get_y(cx).expect("a point"))
    }
}

/// An `Object` argument: a player, a point or null.
fn object(a: &Args<'_>, i: usize) -> Obj {
    if a.t[i] == "-" {
        return Obj::Null;
    }
    if a.t[i].starts_with("pt:") {
        return Obj::Handle(a.point(i).expect("a point").handle());
    }
    Obj::Handle(a.player(i).expect("a player").handle())
}

fn items(cx: &Cx) -> List<i32> {
    let _ = cx;
    List::from_vec(vec![10, 11, 33])
}

/// The event `key` names, made by `make` at its first read.
fn made<T: HandleType>(key: &str, make: impl FnOnce() -> Result<T>) -> Result<T> {
    if let Some(h) = MADE.with(|m| m.borrow().get(key).copied()) {
        return Ok(T::of(h));
    }
    let made = make()?;
    MADE.with(|m| m.borrow_mut().insert(key.to_string(), made.handle()));
    Ok(made)
}

fn holiday(cx: &Cx) -> Result<HolidayDropEvent> {
    made("drop", || {
        // The minute of the hour it is, so the drop is due at once.
        let now = (of::world().wall_time(cx)? / 1000 % 3600 / 60) as i32;
        HolidayDropEvent::new(cx, of::world(), 1, now, items(cx))
    })
}

fn later(cx: &Cx, minute: i32) -> Result<HolidayDropEvent> {
    made(&format!("later{minute}"), || HolidayDropEvent::new(cx, of::world(), 3, minute, items(cx)))
}

fn hourly(cx: &Cx) -> Result<HourlyNpcLootEvent> {
    made("hourly", || {
        HourlyNpcLootEvent::new(cx, of::world(), 2, "Chickens!", Point::new(cx, 120, 648)?, 3, 5, 10, 100, 1)
    })
}

fn spell(cx: &Cx, name: &str) -> Result<Option<fastrsc_content_api::api::external::spell_def::SpellDef>> {
    let spell = match name {
        "WIND_STRIKE" => Spells::WIND_STRIKE,
        "LOW_LEVEL_ALCHEMY" => Spells::LOW_LEVEL_ALCHEMY,
        "ENCHANT_LVL1_AMULET" => Spells::ENCHANT_LVL1_AMULET,
        other => panic!("no such spell: {other}"),
    };
    super::defs(cx)?.get_spell_def(cx, spell)
}

pub(super) async fn call(cx: &Cx, a: &Args<'_>) -> Option<Result<String>> {
    let w = of::world();
    let player = |i: usize| a.player(i).ok_or_else(Fault::null);
    let date_format = |o: Obj| date_format::get_instance(cx).and_then(|f| f.format(cx, o));
    Some(match a.t[0].as_str() {
        "ClientLimitations.toString" => show(cx, player(1).and_then(|q| q.get_client_limitations(cx)?.to_string(cx))),
        "Object.toString" => show(
            cx,
            Object::of(match object(a, 1) {
                Obj::Handle(h) => h,
                _ => unreachable!("a value to print"),
            })
            .to_string(cx),
        ),
        "Object.equals" => show(
            cx,
            match object(a, 1) {
                Obj::Handle(h) => Object::of(h).equals(cx, object(a, 2)),
                _ => unreachable!("a receiver"),
            },
        ),
        "Region.toString" => show(
            cx,
            player(1).and_then(|q| q.get_region(cx)?.to_string(cx, a.flag(2), a.flag(3), a.flag(4), a.flag(5))),
        ),
        "GroundItem.toString" => show(
            cx,
            GroundItem::new(cx, w, 10, a.int(1), a.int(2), 5, None).and_then(|g| Object::of(g.handle()).to_string(cx)),
        ),
        "Date.toString" => show(cx, Date::new(cx, a.long(1)).and_then(|d| d.to_string(cx))),
        "Object.toString.Date" => show(cx, Date::new(cx, a.long(1)).and_then(|d| Object::of(d.handle()).to_string(cx))),
        "DateFormat.format" => show(cx, date_format(Obj::Long(a.long(1)))),
        "DateFormat.format.Date" => {
            show(cx, Date::new(cx, a.long(1)).and_then(|d| date_format(Obj::Handle(d.handle()))))
        }
        "DateFormat.format.int" => show(cx, date_format(Obj::Int(a.int(1)))),
        "DateFormat.format.double" => show(cx, date_format(Obj::Double(a.double(1)))),
        "DateFormat.format.string" => show(cx, date_format(Obj::Str(a.text(1).to_string()))),
        "DateFormat.format.null" => show(cx, date_format(Obj::Null)),
        "AppearanceRetroConverter.convert" => show(cx, appearance_retro_converter::convert(cx, a.int(1))),
        "AdminOnlyNames.holds" => show(cx, admin_only_names::holds(cx, a.text(1))),
        "ClientAddresses.sameHold" => {
            let text = |i: usize| if a.t[i] == "-" { None } else { Some(a.text(i)) };
            show(cx, client_addresses::same_hold(cx, text(1), text(2)))
        }
        "RandomUsername.getRandomUnusedUsername" => {
            show(cx, w.get_server(cx).and_then(|s| random_username::get_random_unused_username(cx, s)))
        }
        "CaptchaGenerator.usingPrerenderedSleepwords" => show(cx, captcha_generator::using_prerendered_sleepwords(cx)),
        "CaptchaGenerator.usingPrerenderedSleepwordsSpecial" => {
            show(cx, captcha_generator::using_prerendered_sleepwords_special(cx))
        }
        "CaptchaGenerator.prerenderedSleepwordsSpecialSize" => {
            show(cx, captcha_generator::prerendered_sleepwords_special_size(cx))
        }
        "Player.queuedSleepword" => show(cx, player(1).and_then(|q| Ok(q.queued_sleepword(cx)?.is_none()))),
        "Player.queuedSleepwordSender" => show(cx, player(1).and_then(|q| q.queued_sleepword_sender(cx))),
        "Player.setQueuedSleepwordSender" => {
            show(cx, player(1).and_then(|q| q.set_queued_sleepword_sender(cx, a.player(2))))
        }
        "World.addGlobalMessage" => show(
            cx,
            player(1).and_then(|q| GlobalMessage::new(cx, q, a.text(2))).and_then(|m| w.add_global_message(cx, m)),
        ),
        "Market.addPlayerCollectItemsTask" => show(
            cx,
            w.get_market(cx).and_then(|m| m.ok_or_else(Fault::null)?.add_player_collect_items_task(cx, player(1)?)),
        ),
        "Bank.quickFeature" => {
            let quick = async {
                let q = player(1)?;
                q.get_bank(cx)?.ok_or_else(Fault::null)?.quick_feature(cx, None, q, a.flag(2)).await
            };
            show(cx, quick.await)
        }
        "SpellHandler.checkAndRemoveRunes" => {
            show(cx, spell(cx, a.text(2)).and_then(|s| spell_handler::check_and_remove_runes(cx, player(1)?, s)))
        }
        "SpellHandler.finalizeSpell" => show(
            cx,
            spell(cx, a.text(2)).and_then(|s| spell_handler::finalize_spell(cx, player(1)?, s, "The spell works")),
        ),
        "File.exists" => show(cx, File::new(cx, a.text(1)).and_then(|f| f.exists(cx))),
        "Server.refreshWebsocketSSLContext" => {
            show(cx, w.get_server(cx).and_then(|s| s.refresh_websocket_ssl_context(cx, player(1)?)))
        }
        "HolidayDropEvent.getMinute" if a.t.len() == 1 => show(cx, holiday(cx).and_then(|e| e.get_minute(cx))),
        "HolidayDropEvent.getLifeTime" => show(cx, holiday(cx).and_then(|e| e.get_life_time(cx))),
        "HolidayDropEvent.getElapsedHours" if a.t.len() == 1 => {
            show(cx, holiday(cx).and_then(|e| e.get_elapsed_hours(cx)))
        }
        "HolidayDropEvent.getElapsedHours" => show(cx, later(cx, a.int(1)).and_then(|e| e.get_elapsed_hours(cx))),
        "HolidayDropEvent.getLifeTimeLeft" if a.t.len() == 1 => {
            show(cx, holiday(cx).and_then(|e| e.get_life_time_left(cx)))
        }
        "HolidayDropEvent.getLifeTimeLeft" => show(cx, later(cx, a.int(1)).and_then(|e| e.get_life_time_left(cx))),
        "HolidayDropEvent.getItems" => show(cx, holiday(cx).and_then(|e| e.get_items(cx))),
        "GameEventHandler.add.HolidayDropEvent" => {
            show(cx, holiday(cx).and_then(|e| handler(cx)?.add(cx, Some(e.into()))))
        }
        "HourlyNpcLootEvent.getLocation" => show(cx, hourly(cx).and_then(|e| e.get_location(cx))),
        "HourlyNpcLootEvent.getNpcId" => show(cx, hourly(cx).and_then(|e| e.get_npc_id(cx))),
        "HourlyNpcLootEvent.getNpcAmount" => show(cx, hourly(cx).and_then(|e| e.get_npc_amount(cx))),
        "HourlyNpcLootEvent.getNpcLifetime" => show(cx, hourly(cx).and_then(|e| e.get_npc_lifetime(cx))),
        "HourlyNpcLootEvent.getLifeTime" => show(cx, hourly(cx).and_then(|e| e.get_life_time(cx))),
        "HourlyNpcLootEvent.getElapsedHours" => show(cx, hourly(cx).and_then(|e| e.get_elapsed_hours(cx))),
        "HourlyNpcLootEvent.getLifeTimeLeft" => show(cx, hourly(cx).and_then(|e| e.get_life_time_left(cx))),
        "HourlyResetEvent.HourlyResetEvent" => show(cx, HourlyResetEvent::new(cx, w, 1, 5).map(|_| ())),
        "GameEventHandler.add.NpcLootEvent" => show(
            cx,
            Point::new(cx, 124, 652)
                .and_then(|at| NpcLootEvent::new(cx, w, Some(at), 3, 6, 10, 100, 1))
                .and_then(|e| handler(cx)?.add(cx, Some(e.into()))),
        ),
        "World.getWorldLoader.loadWorld" => {
            show(cx, w.get_world_loader(cx).and_then(|l| l.ok_or_else(Fault::null)?.load_world(cx)))
        }
        _ => return None,
    })
}
