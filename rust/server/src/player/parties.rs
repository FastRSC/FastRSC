//! The parties (`fastrsc.server.player.Parties`): the party options of 199 (`handleParty`,
//! InterfaceOptionHandler.java:507-735), the invites (`PartyInvite`), joining and leaving (`Party`) and the packets
//! that show them. A login's attach and a logout save's unattach (World.java:684, PlayerSaveRequest.java:82) find no
//! member of the name, as the logout has removed it (Player.java:2751-2753).

use super::items::{message, send};
use super::packets::Cx;
use super::trades::{by_index, is_iron};
use crate::event::WorldEvent;
use crate::fault::Fault;
use crate::model::player::party::{GENERAL, Invite, LEADER, MAX_SIZE, Member, MemberRef, NORMAL, Party, PartyRef};
use crate::model::{GameWorld, Player, PlayerId};
use crate::npc::npc_ai;
use crate::protocol::inbound;
use crate::protocol::names::username_to_hash;
use crate::protocol::outbound::{
    Box as MessageBox, ExpShared, PartyInfo, PartyInvitation, PartyLeave, PartyList, PartyListed, PartyRow,
    PartySettings, ServerMessageFrom,
};
use crate::view;
use fastrsc_java::string::{compare_to, equals_ignore_case};
use std::cell::RefCell;
use std::cmp::Ordering;
use std::rc::Rc;

/// `MessageType.CLAN_CHAT` (MessageType.java:13), which party chat is sent as (Party.java:161).
const CLAN_CHAT: i32 = 9;
/// `PartyOptions` (constants/custom/PartyOptions.java).
const INIT: i32 = 0;
const LEAVE: i32 = 1;
const CREATE_OR_INVITE: i32 = 2;
const ACCEPT_INVITE: i32 = 3;
const DECLINE_INVITE: i32 = 4;
const KICK_PLAYER: i32 = 5;
const RANK_PLAYER: i32 = 6;
const PARTY_SETTINGS: i32 = 7;
const SEND_PARTY_INFO: i32 = 8;
const INVITE_PLAYER_OR_MAKE: i32 = 9;
/// `PartyRank.values()`, indexed as `getRankFor` does (PartyRank.java:15-17).
const RANK_NAMES: [&str; 3] = ["normal", "leader", "general"];

const STAND_ALONE: &str = "You are an Ironman. You stand alone.";

/// The party's leader's name; a party without one is a null dereferenced.
fn leader_name(party: &PartyRef) -> Result<String, Fault> {
    party.borrow().leader.as_ref().map(|l| l.borrow().username.clone()).ok_or_else(Fault::null_pointer)
}

/// `handleParty` (InterfaceOptionHandler.java:507-735).
pub fn handle(world: &mut GameWorld, p: PlayerId, o: &inbound::Options, _cx: &mut Cx<'_>) -> Result<(), Fault> {
    let party = world.player(p).party.clone();
    match o.value {
        INIT => {
            if party.is_some() {
                return message_box(world, p, "Leave your current party before joining another", false);
            }
            if is_iron(world.player(p)) {
                return message(world, p, STAND_ALONE);
            }
            create(world, p, None, None)
        }
        LEAVE => match party {
            Some(party) => {
                let username = world.player(p).username.clone();
                remove_player(world, &party, Some(&username))
            }
            None => Ok(()),
        },
        CREATE_OR_INVITE => {
            let invited = by_index(world, o.id)?;
            if is_iron(world.player(p)) {
                return message(world, p, STAND_ALONE);
            }
            if party.is_none() {
                create(world, p, o.name.clone(), o.tag.clone())?;
            }
            if !may_invite(world, p)? {
                return Ok(());
            }
            match invited {
                Some(invited) => create_invite(world, p, invited),
                None => message_box(world, p, "Player is not online or could not be found!", false),
            }
        }
        ACCEPT_INVITE => match world.player(p).party_invite.clone() {
            Some(invite) => accept(world, &invite),
            None => Ok(()),
        },
        DECLINE_INVITE => match world.player(p).party_invite.clone() {
            Some(invite) => decline(world, &invite),
            None => Ok(()),
        },
        KICK_PLAYER => {
            let Some(party) = party else { return Ok(()) };
            if Some(&leader_name(&party)?) == o.player.as_ref() {
                return message(world, p, "You can't kick the leader of the party.");
            }
            remove_player(world, &party, o.player.as_deref())
        }
        RANK_PLAYER => {
            let Some(party) = party else { return Ok(()) };
            let rank = if o.value2 >= 3 { 0 } else { o.value2 };
            let leader = leader_name(&party)?;
            if leader != world.player(p).username.replace('_', " ") {
                return message(world, p, "You are not the leader of this party");
            }
            if Some(&leader) == o.player.as_ref() {
                return message(world, p, "You are already the leader of the party");
            }
            update_rank(world, &party, p, o.player.as_deref(), rank)
        }
        PARTY_SETTINGS => {
            let Some(party) = party else { return Ok(()) };
            let setting = o.value2;
            if setting > 3 {
                return Ok(());
            }
            let state = if o.value3 >= 3 { 0 } else { o.value3 };
            if leader_name(&party)? != world.player(p).username {
                return message(world, p, "You are not the leader of this party");
            }
            if (0..=2).contains(&setting) {
                let mut party = party.borrow_mut();
                if party.settings[setting as usize] == state {
                    return Ok(());
                }
                party.settings[setting as usize] = state;
            }
            message(world, p, "[PARTY]: You have updated party settings")?;
            update_settings(world, &party)
        }
        SEND_PARTY_INFO => send_parties(world, p),
        INVITE_PLAYER_OR_MAKE => invite_or_make(world, p, o),
        _ => Ok(()),
    }
}

/// The invite setting's test (InterfaceOptionHandler.java:559-566, :640-647): the owner alone, or a general too.
fn may_invite(world: &mut GameWorld, p: PlayerId) -> Result<bool, Fault> {
    let player = world.player(p);
    let party = player.party.clone().ok_or_else(Fault::null_pointer)?;
    let invite = party.borrow().settings[1];
    if invite == 1 && !equals_ignore_case(&leader_name(&party)?, &player.username) {
        message(world, p, "Only the party owner can invite players to this party")?;
        return Ok(false);
    }
    if invite == 2 {
        let rank = party.borrow().member(&player.username).ok_or_else(Fault::null_pointer)?.borrow().rank;
        if rank != GENERAL && rank != LEADER {
            message(world, p, "Only the party owner can invite players to this party")?;
            return Ok(false);
        }
    }
    Ok(true)
}

/// `INVITE_PLAYER_OR_MAKE` (InterfaceOptionHandler.java:636-733): a party made when there is none and the name is
/// free.
fn invite_or_make(world: &mut GameWorld, p: PlayerId, o: &inbound::Options) -> Result<(), Fault> {
    let name = o.player.as_deref().ok_or_else(Fault::null_pointer)?;
    let invited = world.first_online_by_index(username_to_hash(name));
    if world.player(p).party.is_some() && !may_invite(world, p)? {
        return Ok(());
    }
    if is_iron(world.player(p)) {
        return message(world, p, STAND_ALONE);
    }
    let Some(invited) = invited else {
        return message_box(world, p, "@lre@Party: % %This player is not online or does not exist %", true);
    };
    if world.player(p).party.is_none() {
        if invited == p {
            return message_box(world, p, "@lre@Party: % %You cannot invite yourself %", true);
        }
        if world.player(invited).party.is_some() {
            let line = format!(
                "@yel@{}@whi@ tried to send you a party invite, but you are already in a party",
                world.player(p).username
            );
            message(world, invited, &line)?;
            let line = format!("@lre@Party: % %{} is already in a party %", world.player(invited).username);
            return message_box(world, p, &line, true);
        }
        create(world, p, o.name.clone(), o.tag.clone())?;
    }
    create_invite(world, p, invited)
}

/// A party made with this player its leader (InterfaceOptionHandler.java:522-531).
fn create(world: &mut GameWorld, p: PlayerId, name: Option<String>, tag: Option<String>) -> Result<(), Fault> {
    let party = Party::new();
    {
        let mut made = party.borrow_mut();
        made.name = name;
        made.tag = tag;
    }
    let m = add_player(world, &party, p)?.ok_or_else(Fault::null_pointer)?;
    m.borrow_mut().rank = LEADER;
    party.borrow_mut().leader = Some(m);
    world.parties.push(party);
    message(world, p, "You have created a party: ")
}

/// `Party.addPlayer` (Party.java:27-53): under five members, the player joins, the first as leader with every
/// setting 1, and a player joining a party with a leader is announced to every member in party chat
/// (`messageChat`, Party.java:157-164), a deliberate deviation (design §2, U72).
fn add_player(world: &mut GameWorld, party: &PartyRef, p: PlayerId) -> Result<Option<MemberRef>, Fault> {
    if party.borrow().members.len() >= MAX_SIZE {
        return Ok(None);
    }
    // Player.setParty flags the appearance changed (Player.java:3622-3625).
    let player = world.player_mut(p);
    player.party = Some(party.clone());
    player.appearance_changed = true;
    let username = player.username.clone();
    let m = Member::new(username.clone());
    world.hold_player(p);
    {
        let mut member = m.borrow_mut();
        member.rank = NORMAL;
        member.player = Some(p);
    }
    let joining = {
        let mut party = party.borrow_mut();
        let joining = party.leader.is_some();
        if !joining {
            m.borrow_mut().rank = LEADER;
            party.leader = Some(m.clone());
            party.settings = [1; 3];
        }
        party.members.push(m.clone());
        joining
    };
    if joining {
        let icon = view::icon(world, world.player(p));
        for member in attached(party) {
            let joined = ServerMessageFrom {
                icon,
                r#type: CLAN_CHAT,
                message: format!("{username} has joined the party!"),
                sender: username.clone(),
            };
            send(world, member, joined)?;
        }
    }
    update_gui(world, party)?;
    send_setting(world, p)?;
    Ok(Some(m))
}

/// The players of the party's members still attached, in member order.
fn attached(party: &PartyRef) -> Vec<PlayerId> {
    party.borrow().members.iter().filter_map(|m| m.borrow().player).collect()
}

/// The players of the party's online members, in member order.
fn online(world: &GameWorld, party: &PartyRef) -> Vec<PlayerId> {
    attached(party).into_iter().filter(|&p| !world.player(p).unregistering).collect()
}

/// `Party.removePlayer` (Party.java:55-86): an online member told and let go; the rest told; a leader who left
/// followed by the first member; the party dropped once empty. No name finds no member.
pub fn remove_player(world: &mut GameWorld, party: &PartyRef, username: Option<&str>) -> Result<(), Fault> {
    let Some(username) = username else { return Ok(()) };
    let Some(m) = party.borrow().member(username) else { return Ok(()) };
    let player = m.borrow().player;
    if let Some(mp) = player.filter(|&mp| !world.player(mp).unregistering) {
        send(world, mp, PartyLeave {})?;
        let left = world.player_mut(mp);
        left.party = None;
        left.appearance_changed = true;
        message(world, mp, "You are no longer in a party")?;
        // Player.setExpShared sends it (Player.java:3136-3139), and Party.removePlayer sends it again
        // (Party.java:66).
        world.player_mut(mp).exp_shared = 0;
        send(world, mp, ExpShared { value: 0 })?;
        send(world, mp, ExpShared { value: 0 })?;
    }
    party.borrow_mut().members.retain(|other| !Rc::ptr_eq(other, &m));
    info(world, party, &format!("{username} has left the party"))?;
    let first = party.borrow().members.first().cloned();
    match first {
        Some(first) => {
            if equals_ignore_case(&leader_name(party)?, username) {
                first.borrow_mut().rank = LEADER;
                let name = first.borrow().username.clone();
                party.borrow_mut().leader = Some(first.clone());
                info(world, party, "@red@Your party leader has left the party!")?;
                info(world, party, &format!("@yel@{name} is the new party leader!"))?;
                let first = first.borrow().player.ok_or_else(Fault::null_pointer)?;
                send_party(world, first)?;
                let own = world.player(first).party.clone().ok_or_else(Fault::null_pointer)?;
                update_settings(world, &own)?;
            }
        }
        None => world.parties.retain(|other| !Rc::ptr_eq(other, party)),
    }
    let result = update_gui(world, party);
    if let Some(mp) = player {
        m.borrow_mut().player = None;
        world.release_player(mp);
    }
    result
}

/// `Party.updateRankPlayer` (Party.java:88-122): the leader alone may rank, a rank of 1 passing the lead.
fn update_rank(
    world: &mut GameWorld,
    party: &PartyRef,
    p: PlayerId,
    username: Option<&str>,
    new_rank: i32,
) -> Result<(), Fault> {
    let Some(m) = username.and_then(|username| party.borrow().member(username)) else { return Ok(()) };
    let rank_name = usize::try_from(new_rank).ok().and_then(|i| RANK_NAMES.get(i)).ok_or_else(|| {
        Fault::index_out_of_bounds(format!("Index {new_rank} out of bounds for length {}", RANK_NAMES.len()))
    })?;
    if m.borrow().rank == new_rank {
        return Ok(());
    }
    let own_name = world.player(p).username.clone();
    if !equals_ignore_case(&leader_name(party)?, &own_name) {
        return Ok(());
    }
    if new_rank == LEADER {
        let own = world.player(p).party.clone().ok_or_else(Fault::null_pointer)?;
        let me = own.borrow().member(&own_name).ok_or_else(Fault::null_pointer)?;
        me.borrow_mut().rank = NORMAL;
        m.borrow_mut().rank = LEADER;
        party.borrow_mut().leader = Some(m.clone());
        info(world, party, "@red@Your party leader has passed the leadership!")?;
        info(world, party, &format!("@yel@{} is the new party leader!", m.borrow().username))?;
        send_setting(world, p)?;
    } else {
        let name = m.borrow().username.clone();
        if new_rank == GENERAL {
            info(world, party, &format!("Congratulations! {name} has been promoted to {rank_name} rank."))?;
        } else {
            info(world, party, &format!("{name} has been put back to {rank_name} rank."))?;
        }
        m.borrow_mut().rank = new_rank;
    }
    update_gui(world, party)?;
    let ranked = m.borrow().player;
    if let Some(ranked) = ranked.filter(|&mp| !world.player(mp).unregistering) {
        send_setting(world, ranked)?;
    }
    Ok(())
}

/// `PartyInvite.createPartyInvite` (PartyInvite.java:19-144).
fn create_invite(world: &mut GameWorld, p: PlayerId, invited: PlayerId) -> Result<(), Fault> {
    let (me, them) = (world.player(p), world.player(invited));
    let their_name = them.username.clone();
    if is_iron(them) {
        let line = format!("{their_name} is an Ironman. {} stands alone.", if them.male { "He" } else { "She" });
        return message(world, p, &line);
    }
    if is_iron(me) {
        return message(world, p, STAND_ALONE);
    }
    let Some(party) = me.party.clone() else { return Ok(()) };
    if party.borrow().members.len() >= MAX_SIZE {
        return message(world, p, "Your party has reached the maximum party members limit");
    }
    if me.ignores.contains(them.username_hash) {
        let line = format!("@lre@Party: % % Remove {their_name} from your ignore list and try again. %");
        return message_box(world, p, &line, true);
    }
    // With no "party_block_invites" key getPartyInviteSetting is false (Player.java:3473-3480).
    if them.ignores.contains(me.username_hash)
        || them.cache.contains_key("party_block_invites") && them.cache.bool("party_block_invites", false)
    {
        let line = format!("@lre@Party: % %{their_name} is not accepting party invitations right now. %");
        return message_box(world, p, &line, true);
    }
    if them.party_invite.is_some() {
        let line = format!(
            "@lre@Party: % %{their_name} already has an active party invitation. Please wait 30 seconds and try again %"
        );
        return message_box(world, p, &line, true);
    }
    if them.party.as_ref().is_some_and(|theirs| Rc::ptr_eq(theirs, &party)) {
        return message_box(world, p, &format!("@lre@Party: % %{their_name} is already in your party %"), true);
    } else if them.party.is_some() {
        let line = format!("{} tried to send you a party invite, but you are already in a party", me.username);
        message_box(world, p, &format!("@lre@Party: % %{their_name} is already in a party %"), true)?;
        return message(world, invited, &line);
    }
    let invite = Rc::new(RefCell::new(Invite::new(p, invited)));
    world.hold_player(p);
    world.hold_player(invited);
    start_timeout(world, &invite);
    let line = format!("@lre@Party: % %You have successfully invited {their_name} to the Party %");
    message_box(world, p, &line, true)?;
    // The leader's loot and experience sharing (PartyInvite.java:121-131), which ::shareloot and ::shareexp switch.
    let (size, share_loot, share_exp) = {
        let party = party.borrow();
        let leader = party.leader.as_ref().ok_or_else(Fault::null_pointer)?.borrow();
        (party.members.len(), leader.share_loot, leader.share_exp)
    };
    let yes = |on: i32| if on > 0 { "@gre@YES" } else { "@red@NO" };
    let head = format!("@whi@[@gre@Party@whi@]@yel@{size} @whi@members.");
    message(world, invited, &format!("{head} (Loot Sharing) - {}", yes(share_loot)))?;
    message(world, invited, &format!("{head} (Exp Sharing) - {}", yes(share_exp)))?;
    for other in world.roster.by_index_now() {
        let o = world.player(other);
        if o.party.as_ref().is_some_and(|theirs| Rc::ptr_eq(theirs, &party)) {
            // Player.toString (Player.java:2991-2993).
            let line = format!("@gre@[Party]@whi@[Player:{}:{} @ ({}, {})]", o.index, o.username, o.mob.x, o.mob.y);
            message(world, invited, &line)?;
        }
    }
    world.player_mut(invited).party_invite = Some(invite);
    let them = world.player(invited);
    if npc_ai::in_wilderness(them.mob.x, them.mob.y) || them.mob.in_combat() {
        message(world, invited, "Type ::partyaccept to accept your invitation")
    } else {
        // A party made by INIT has no name: its invitation sends an empty
        // name, a deliberate deviation (design §2, U15).
        let invitation = PartyInvitation {
            inviter: world.player(p).username.clone(),
            party_name: party.borrow().name.clone().unwrap_or_default(),
        };
        send(world, invited, invitation)
    }
}

/// `startTimeoutCounter` (PartyInvite.java:146-157): a SingleEvent of 60 s with no owner.
fn start_timeout(world: &mut GameWorld, invite: &Rc<RefCell<Invite>>) {
    let ticks = (world.scaled_game_ms(60000) as f64 / f64::from(world.game_tick)).ceil() as i64;
    let timed = invite.clone();
    let event = WorldEvent::of("Party Invite", ticks, move |world: &mut GameWorld| {
        let (inviter, invited) = (timed.borrow().inviter, timed.borrow().invited);
        let name = world.player(invited).username.clone();
        message(world, inviter, &format!("{name} did not respond to your invitation"))?;
        world.player_mut(invited).party_invite = None;
        message(world, invited, "You did not respond to your Party invite in time")?;
        message(world, inviter, &format!("{name}'s Party invitation is no longer active"))?;
        ended(world, &timed);
        Ok(())
    });
    let id = world.events.make(event);
    invite.borrow_mut().timeout = Some(id);
    world.add_made_event(id);
}

/// The invite is over: its timeout and its players let go.
fn ended(world: &mut GameWorld, invite: &Rc<RefCell<Invite>>) {
    let (inviter, invited, timeout) = {
        let mut invite = invite.borrow_mut();
        (invite.inviter, invite.invited, invite.timeout.take())
    };
    if let Some(timeout) = timeout {
        world.stop_event(timeout);
        world.events.release(timeout);
        world.release_player(inviter);
        world.release_player(invited);
    }
}

/// `PartyInvite.accept` (PartyInvite.java:159-168): one already in a party keeps the invite.
pub fn accept(world: &mut GameWorld, invite: &Rc<RefCell<Invite>>) -> Result<(), Fault> {
    let (inviter, invited) = (invite.borrow().inviter, invite.borrow().invited);
    if let Some(party) = world.player(inviter).party.clone() {
        if world.player(invited).party.is_some() {
            return Ok(());
        }
        add_player(world, &party, invited)?;
    }
    world.player_mut(invited).party_invite = None;
    ended(world, invite);
    Ok(())
}

/// `PartyInvite.decline` (PartyInvite.java:170-176).
fn decline(world: &mut GameWorld, invite: &Rc<RefCell<Invite>>) -> Result<(), Fault> {
    let (inviter, invited) = (invite.borrow().inviter, invite.borrow().invited);
    let line = format!("{} has declined your party invitation", world.player(invited).username);
    message(world, inviter, &line)?;
    world.player_mut(invited).party_invite = None;
    ended(world, invite);
    Ok(())
}

/// `ActionSender.sendParties` (ActionSender.java:2387-2408): the world's parties sorted in place, by points then
/// name, an unnamed party first, a deliberate deviation (design §2, U15).
fn send_parties(world: &mut GameWorld, p: PlayerId) -> Result<(), Fault> {
    world.parties.sort_by(|a, b| {
        let (a, b) = (a.borrow(), b.borrow());
        if a.points == b.points {
            match (&a.name, &b.name) {
                (None, None) => Ordering::Equal,
                (None, Some(_)) => Ordering::Less,
                (Some(_), None) => Ordering::Greater,
                (Some(a), Some(b)) => compare_to(a, b).cmp(&0),
            }
        } else if a.points > b.points {
            Ordering::Less
        } else {
            Ordering::Greater
        }
    });
    let parties = world
        .parties
        .iter()
        .map(|party| {
            let party = party.borrow();
            PartyListed {
                id: party.id,
                size: party.members.len() as i32,
                allow_search_join: party.settings[2],
                points: party.points,
            }
        })
        .collect();
    send(world, p, PartyList { parties })
}

fn message_box(world: &mut GameWorld, p: PlayerId, text: &str, big: bool) -> Result<(), Fault> {
    send(world, p, MessageBox { big, message: text.to_string() })
}

/// `messagePartyInfo` (Party.java:166-173): to every member still attached.
fn info(world: &mut GameWorld, party: &PartyRef, text: &str) -> Result<(), Fault> {
    for member in attached(party) {
        message(world, member, text)?;
    }
    Ok(())
}

/// `Parties.update`, `Party.sendParty` (Party.java:175-182), for a player in a party: the list to every member
/// still attached.
pub fn update(world: &mut GameWorld, p: PlayerId) -> Result<(), Fault> {
    let Some(party) = world.player(p).party.clone() else { return Ok(()) };
    for member in attached(&party) {
        send_party(world, member)?;
    }
    Ok(())
}

/// `updatePartyGUI` (Party.java:124-130): the list to every online member.
fn update_gui(world: &mut GameWorld, party: &PartyRef) -> Result<(), Fault> {
    for member in online(world, party) {
        send_party(world, member)?;
    }
    Ok(())
}

/// `updatePartySettings` (Party.java:132-138).
fn update_settings(world: &mut GameWorld, party: &PartyRef) -> Result<(), Fault> {
    for member in online(world, party) {
        send_setting(world, member)?;
    }
    Ok(())
}

/// `ActionSender.sendParty` (ActionSender.java:2322-2361): each member's row read off its player.
pub fn send_party(world: &mut GameWorld, p: PlayerId) -> Result<(), Fault> {
    let info = party_info(world, world.player(p))?;
    send(world, p, info)
}

/// The party packet [`send_party`] sends `p`, in a party.
pub fn party_info(world: &GameWorld, p: &Player) -> Result<PartyInfo, Fault> {
    let party = p.party.as_ref().ok_or_else(Fault::null_pointer)?.borrow();
    let mut rows = Vec::with_capacity(party.members.len());
    for m in &party.members {
        let m = m.borrow();
        let mp = world.player(m.player.ok_or_else(Fault::null_pointer)?);
        let hits = mp.level[3];
        rows.push(PartyRow {
            username: m.username.clone(),
            rank: m.rank,
            online: m.online(Some(mp)),
            hits,
            max_hits: mp.max_level[3],
            combat_level: view::combat_level(world, &mp.max_level)?,
            skull: i32::from(mp.skulled()),
            dead: i32::from(hits < 1),
            share_loot: m.share_loot,
            members: mp.party.as_ref().ok_or_else(Fault::null_pointer)?.borrow().members.len() as i32,
            in_combat: i32::from(mp.mob.in_combat()),
            share_exp: m.share_exp,
            exp_shared: i64::from(mp.exp_shared),
        });
    }
    let leader = party.leader.as_ref().ok_or_else(Fault::null_pointer)?.borrow().username.clone();
    let is_leader = equals_ignore_case(&leader, &p.username);
    Ok(PartyInfo { leader, is_leader, rows })
}

/// `ActionSender.sendPartySetting` (ActionSender.java:2448-2457).
fn send_setting(world: &mut GameWorld, p: PlayerId) -> Result<(), Fault> {
    let player = world.player(p);
    let settings = {
        let party = player.party.as_ref().ok_or_else(Fault::null_pointer)?.borrow();
        PartySettings {
            kick: party.settings[0],
            invite: party.settings[1],
            search_join: party.settings[2],
            allowed0: party.allowed(0, player).ok_or_else(Fault::null_pointer)?,
            allowed1: party.allowed(1, player).ok_or_else(Fault::null_pointer)?,
        }
    };
    send(world, p, settings)
}
