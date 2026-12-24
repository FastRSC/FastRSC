//! `Party` (content/party/Party.java): a view of the engine's party, one per party, so content's comparisons by
//! identity hold (RegularPlayer.java:732).

use crate::api::content::party::party::Party;
use crate::api::content::party::party_player::PartyPlayer;
use crate::cx::Cx;
use crate::eng::engine;
use crate::fault::Result;
use crate::handle::{Handle, HandleType};
use crate::lang::List;
use fastrsc_server::model::player::party::PartyRef;
use fastrsc_server::player::parties;

/// The engine's party a view is of.
pub(crate) struct PartyObj {
    pub party: PartyRef,
}

/// `Party.of(world, party)`: the view of `party`, made on first use.
pub(crate) fn of(cx: &Cx, party: Option<PartyRef>) -> Option<Party> {
    let party = party?;
    if let Some(bits) = party.borrow().content {
        return Some(Party::of(Handle(bits)));
    }
    let view: Party = cx.content().heap.alloc(PartyObj { party: party.clone() });
    party.borrow_mut().content = Some(view.handle().0);
    Some(view)
}

fn party(cx: &Cx, this: Party) -> Result<PartyRef> {
    Ok(cx.content().heap.get::<PartyObj>(this.0)?.party.clone())
}

/// `Party.sendParty` (Party.java:175-182): the list to every member still attached.
pub fn party_send_party(cx: &Cx, this: Party) -> Result<()> {
    let party = party(cx, this)?;
    let members: Vec<_> = party.borrow().members.clone();
    for m in members {
        let attached = m.borrow().player;
        if let Some(p) = attached {
            engine(cx, |w| parties::send_party(w, p))?;
        }
    }
    Ok(())
}

/// `Party.removePlayer` (Party.java:55-86), the engine's.
pub fn party_remove_player(cx: &Cx, this: Party, username: &str) -> Result<()> {
    let party = party(cx, this)?;
    engine(cx, |w| parties::remove_player(w, &party, Some(username)))
}

/// `Party.getPlayer` (Party.java:140-147): the first member of the name, ignoring case.
pub fn party_get_player(cx: &Cx, this: Party, username: &str) -> Result<Option<PartyPlayer>> {
    let m = party(cx, this)?.borrow().member(username);
    Ok(m.map(|m| super::party_player::view(cx, m)))
}

/// `Party.getPlayers` (Party.java:149-151): the members in order.
pub fn party_get_players(cx: &Cx, this: Party) -> Result<List<PartyPlayer>> {
    let members: Vec<_> = party(cx, this)?.borrow().members.clone();
    let out = List::new();
    for m in members {
        out.add(super::party_player::view(cx, m));
    }
    Ok(out)
}
