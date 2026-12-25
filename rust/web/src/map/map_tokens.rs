//! `MapTokens`: mints map link tokens (docs/2026-11-24-world-map.md §7.2), signed by the deployment's key of the day
//! (`map_token_keys`), which it reads again each [`KEY_HELD_MS`]. Thread-safe.

use std::sync::{Mutex, PoisonError};

use fastrsc_backbone::deployment::MapTokenKey;
use fastrsc_map::map_token::{self, Audience, MapToken};
use fastrsc_server::persist::StoreError;
use fastrsc_server::social::map_session;

use crate::backend::CallError;
use crate::map::staff_auth::Session;
use crate::map::staff_logins::Reads;

/// How long a key read is used before the deployment is asked again, which makes a new one each day.
pub const KEY_HELD_MS: i64 = 60 * 60_000;

/// The key to sign with now, asked of the deployment; an error when it cannot be reached.
pub type Keys = dyn Fn() -> Result<MapTokenKey, CallError<StoreError>> + Send + Sync;

/// A token minted, and when it lapses, epoch seconds.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Minted {
    pub token: String,
    pub expires: i64,
}

pub struct MapTokens {
    keys: Box<Keys>,
    clock_ms: Box<dyn Fn() -> i64 + Send + Sync>,
    key: Mutex<Option<(MapTokenKey, i64)>>,
}

impl MapTokens {
    pub fn new(keys: Box<Keys>, clock_ms: Box<dyn Fn() -> i64 + Send + Sync>) -> MapTokens {
        MapTokens { keys, clock_ms, key: Mutex::new(None) }
    }

    /// A token of realm `realm` for `audience`, lapsing [`map_token::LIFETIME_S`] from now, or when the website
    /// session `session` it is minted for ends unless used again, whichever is sooner; that session named by its key
    /// ([`map_session::key`]) and as of its last answer, which the worlds hold its tokens to (§7.2). None for a token
    /// of no session. `control` names the characters its link may play (§7.8), none for a token of no session.
    #[allow(clippy::too_many_arguments)]
    pub fn mint(
        &self,
        realm: &str,
        audience: Audience,
        login: Option<&str>,
        characters: &[String],
        reads: Option<Reads>,
        group: i32,
        follows: &[String],
        control: &[String],
        session: Option<&Session>,
    ) -> Result<Minted, CallError<StoreError>> {
        let now = (self.clock_ms)();
        let r = reads.unwrap_or(Reads::NONE);
        let mut expires = now / 1000 + map_token::LIFETIME_S;
        if let Some(s) = session {
            expires = (now / 1000).max(expires.min(s.expires_ms() / 1000));
        }
        let t = MapToken {
            realm: realm.to_string(),
            audience,
            login: login.map(str::to_string),
            characters: characters.to_vec(),
            group,
            chat: r.chat,
            pms: r.pms,
            details: r.details,
            follows: follows.to_vec(),
            control: if session.is_none() { Vec::new() } else { control.to_vec() },
            session: session.map(|s| map_session::key(&s.login().session)),
            checked_ms: session.map_or(0, |s| s.checked_ms()),
            expires,
        };
        let k = self.key(now)?;
        Ok(Minted { token: t.sign(k.id, &k.secret), expires })
    }

    /// The website's own token for realm `realm`, held to no link cap (`site`).
    pub fn site(&self, realm: &str) -> Result<String, CallError<StoreError>> {
        Ok(self.mint(realm, Audience::Site, None, &[], None, -1, &[], &[], None)?.token)
    }

    fn key(&self, now: i64) -> Result<MapTokenKey, CallError<StoreError>> {
        let mut held = self.key.lock().unwrap_or_else(PoisonError::into_inner);
        match &*held {
            Some((key, read_ms)) if now - read_ms <= KEY_HELD_MS => Ok(key.clone()),
            _ => {
                let key = (self.keys)()?;
                *held = Some((key.clone(), now));
                Ok(key)
            }
        }
    }
}
