//! The machine's one sign-in, shared by the launcher and the bot engine (docs/self-hosted-bots.md §8.2): whichever
//! process holds `signin.lock` beside the store shows a device code, held from the code until the token is written or
//! the code given up, so two processes never show two codes; one that finds it held waits, then reads the store again.

use crate::site::{SiteApi, SiteError};
use crate::store::{Machine, MachineStore};
use std::time::{Duration, Instant};

/// The first wait after a sign-in that failed other than by its code lapsing or being refused; the longest.
pub const FIRST_WAIT_MS: u64 = 2_000;
pub const MAX_WAIT_MS: u64 = 60_000;

/// How often a process waiting for the lock tries it again.
const LOCK_WAIT: Duration = Duration::from_millis(200);

/// What a sign-in has to tell, as it goes.
pub enum SignInNews<'a> {
    /// A code to enter on the website's `/link` page.
    Code(&'a str),
    /// A try that failed other than by its code lapsing or being refused, and is tried again.
    Failed(&'a str),
    Approved,
}

enum SignInError {
    Lapsed,
    Denied,
    Failed(String),
}

/// Signed in to `api`'s site: the store's token, unless it is `refused` (one the website turned away), else, under
/// `signin.lock`, the token another process wrote while this one waited for the lock, else device codes one after
/// another until one is approved and written, each told by `news`, a lapsed or refused one replaced at once, a failure
/// told and tried again. `label` names a session this signs in.
pub async fn sign_in(
    api: &SiteApi,
    store: &MachineStore,
    label: &str,
    refused: Option<&str>,
    news: &(dyn Fn(SignInNews) + Send + Sync),
) -> Machine {
    let mut wait = FIRST_WAIT_MS;
    loop {
        let r = async {
            if let Some(m) = taken(api, store, refused)? {
                return Ok(m);
            }
            let _held = lock(store).await.map_err(|e| (SignInError::Failed(e), false))?;
            if let Some(m) = taken(api, store, refused)? {
                return Ok(m);
            }
            let mut shown = false;
            once(api, store, label, &mut shown, news).await.map_err(|e| (e, shown))
        };
        match r.await {
            Ok(m) => {
                news(SignInNews::Approved);
                return m;
            }
            Err((SignInError::Lapsed | SignInError::Denied, _)) => wait = FIRST_WAIT_MS,
            Err((SignInError::Failed(m), shown)) => {
                if shown {
                    wait = FIRST_WAIT_MS;
                }
                news(SignInNews::Failed(&m));
                tokio::time::sleep(Duration::from_millis(wait)).await;
                wait = std::cmp::min(MAX_WAIT_MS, wait * 2);
            }
        }
    }
}

/// The store's sign-in to the site, unless it is the refused one.
fn taken(api: &SiteApi, store: &MachineStore, refused: Option<&str>) -> Result<Option<Machine>, (SignInError, bool)> {
    let m = store.load(&api.site).map_err(|e| (SignInError::Failed(e), false))?;
    Ok(m.filter(|m| Some(m.token.as_str()) != refused))
}

/// `signin.lock`, held until dropped, waited for while another process holds it.
async fn lock(store: &MachineStore) -> Result<std::fs::File, String> {
    loop {
        if let Some(f) = store.try_lock_sign_in()? {
            return Ok(f);
        }
        tokio::time::sleep(LOCK_WAIT).await;
    }
}

async fn once(
    api: &SiteApi,
    store: &MachineStore,
    label: &str,
    shown: &mut bool,
    news: &(dyn Fn(SignInNews) + Send + Sync),
) -> Result<Machine, SignInError> {
    let d = api.device(label).await.map_err(|e| SignInError::Failed(e.to_string()))?;
    *shown = true;
    news(SignInNews::Code(&d.user_code));
    let deadline =
        Instant::now() + std::cmp::min(Duration::from_secs(600), Duration::from_secs(d.expires_in.max(0) as u64));
    let mut interval = std::cmp::max(1, d.interval) as u64 * 1000;
    loop {
        tokio::time::sleep(Duration::from_millis(interval)).await;
        match api.poll(&d.device_code).await {
            Ok(m) => {
                store.save(&m).map_err(SignInError::Failed)?;
                return Ok(m);
            }
            Err(SiteError::Failed { code, status, message }) => match code.as_str() {
                "authorization_pending" => {}
                "slow_down" => interval += 5000,
                "expired_token" => return Err(SignInError::Lapsed),
                "access_denied" => return Err(SignInError::Denied),
                _ => return Err(SignInError::Failed(SiteError::Failed { code, status, message }.to_string())),
            },
            Err(e) => return Err(SignInError::Failed(e.to_string())),
        }
        if Instant::now() > deadline {
            return Err(SignInError::Lapsed);
        }
    }
}
