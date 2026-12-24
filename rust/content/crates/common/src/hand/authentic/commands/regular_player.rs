//! RegularPlayer.java's `queryUniqueOnlinePlayerCount` and the `uniqueIps` it calls, by hand
//! (`rust/content/hand-ported.tsv`).

use crate::plugins::authentic::commands::regular_player::{RegularPlayer, RegularPlayerStatics};
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::prelude::*;

/// `::uniqueonline`: how many addresses the players that are no staff come from.
pub fn query_unique_online_player_count(_this: &RegularPlayer, cx: &Cx, player: Player) -> Result<()> {
    let unique: i32 = unique_ips(
        cx,
        player.get_world(cx)?.get_players(cx)?.to_vec(),
        |cx, p| p.get_current_ip(cx),
        |cx, p| p.has_elevated_priveledges(cx),
    )?;
    player.message(
        cx,
        Some(&format!(
            "{}There are {} unique players online",
            jstr(&cx.statics::<RegularPlayerStatics>()?.message_prefix.get()),
            unique
        )),
    )?;
    Ok(())
}

/// The IPs of the players not elevated, each once, gathered in a set. An address that is null is one more, as a
/// `HashSet` holds null.
fn unique_ips<P: Copy>(
    cx: &Cx,
    players: Vec<P>,
    ip: impl Fn(&Cx, P) -> Result<Option<String>>,
    elevated: impl Fn(&Cx, P) -> Result<bool>,
) -> Result<i32> {
    let ip_addresses: Set<String> = Set::hash();
    let mut null = 0;
    for target_player in players {
        if !elevated(cx, target_player)? {
            match ip(cx, target_player)? {
                Some(address) => {
                    ip_addresses.add(address);
                }
                None => null = 1,
            }
        }
    }
    Ok(ip_addresses.size() + null)
}
