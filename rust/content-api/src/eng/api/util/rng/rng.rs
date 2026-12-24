use crate::api::model::entity::mob::Mob;
use crate::api::util::rng::purpose::Purpose;
use crate::api::util::rng::scope::Scope;
use crate::cx::Cx;
use crate::eng::handles::{self, Tag};
use crate::eng::world;
use crate::fault::{Fault, Result};
use fastrsc_server::model::MobRef;

/// Rng.java: the player's stream of that purpose becomes the one content draws on; the scope keeps the one
/// it replaced.
pub fn scope(cx: &Cx, purpose: Purpose, owner: Option<Mob>) -> Result<Scope> {
    let name = crate::eng::api::util::rng::streams::name(purpose)?;
    let p = match owner.map(handles::mob_ref).transpose()? {
        Some(MobRef::Player(p)) => p,
        _ => return Err(Fault::not_built("a scope owned by no player (unreachable upstream, Rng.scope)")),
    };
    let s = world(cx, |w| {
        let hash = w.player(p).username_hash;
        w.streams.stream(name, hash)
    });
    let outer = cx.content().scoped.replace(Some(s));
    Ok(Scope(match outer {
        Some(outer) => handles::stream(Tag::Scope, outer),
        None => handles::make(Tag::Scope, 0),
    }))
}
