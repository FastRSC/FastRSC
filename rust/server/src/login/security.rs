//! The security settings' requests that reach the account's rows (`fastrsc.server.login.Security`, as `Logins`
//! implements it, Logins.java:1667-2190, :2199-2340): a password change and a recovery questions change go to the
//! login executor as generic requests; the pending change's cancel and test, and the contact details' test and
//! change, reach the store where upstream reads it on the game thread. With `account_recovery` off the questions and
//! contact details are not kept, and each is answered as for an account that has never set them
//! (D-security-details-unkept).

use super::generic_request::{GenericRequest, Kind as GenericKind};
use super::logins::{Cx, Logins};
use super::passwords;
use crate::fault::Fault;
use crate::model::player::player::Force;
use crate::model::{GameWorld, PlayerId};
use crate::persist::character_store::{ContactDetails, Recovery, SecurityChange};
use crate::persist::login_history::End;
use crate::player::packets::Screen;
use crate::rng::purpose;
use std::cell::RefCell;
use std::rc::Rc;

/// `BCRYPT_WORK_FACTOR` (Logins.java).
const BCRYPT_WORK_FACTOR: i32 = 10;

/// `message(p, text)`: `new ServerMessage(0, 0, text)`.
fn message(world: &mut GameWorld, p: PlayerId, text: &str) -> Result<(), Fault> {
    crate::player::items::message(world, p, text)
}

/// The player's login IP as a line names it: "null" before the join.
fn ip_of(world: &GameWorld, p: PlayerId) -> String {
    world.player(p).login_ip.clone().unwrap_or_else(|| "null".to_string())
}

/// `packetFailed` (Logins.java:2001-2009): a security-settings packet whose store call failed, as upstream's query
/// throws its `GameDatabaseException` out of the handler (SecuritySettingsHandler.java:50, :55, :66, :76, :136,
/// :147, :165): the player asked to leave once any fight ends, "Malformed packet!" (Player.java:2515-2525).
fn packet_failed(world: &mut GameWorld, p: PlayerId) {
    world.player_mut(p).unregister_with(
        Force::WaitUntilCombatEnds,
        Some(End::Error),
        Some("malformed packet".to_string()),
    );
}

/// `DataConversions.maxLenString` (DataConversions.java:198-205), in UTF-16 units as Java's `substring`.
fn max_len(s: &str, len: usize, trim: bool) -> String {
    let res = if trim { fastrsc_java::string::trim(s) } else { s };
    if fastrsc_java::string::length(res) > len {
        String::from_utf16_lossy(&res.encode_utf16().take(len).collect::<Vec<u16>>())
    } else {
        res.to_string()
    }
}

/// `DataConversions.updateIfEmpty` (DataConversions.java:183-185).
fn update_if_empty(checked: &str, other: &str) -> String {
    if fastrsc_java::string::length(checked) < 2 { other.to_string() } else { checked.to_string() }
}

/// `email.matches(EMAIL)`, `DataConversions.isValidEmailAddress`'s stricter filter (DataConversions.java:173-181):
/// `[A-Z0-9a-z._%+-]+@[A-Za-z0-9.-]+\.[A-Za-z]{2,4}`, the whole text.
fn valid_email(email: &str) -> bool {
    let Some((local, domain)) = email.split_once('@') else { return false };
    let local_ok = !local.is_empty()
        && local.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '%' | '+' | '-'));
    if !local_ok || !domain.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-')) {
        return false;
    }
    // The domain's last dot before two to four letters, with something before it, as the pattern's backtracking
    // finds one.
    let d = domain.as_bytes();
    (2..=4)
        .any(|k| d.len() > k + 1 && d[d.len() - k - 1] == b'.' && d[d.len() - k..].iter().all(u8::is_ascii_alphabetic))
}

/// Every question and answer filled (RecoveryChangeRequest.java:79-87).
fn contains_all_info(questions: &[String], answers: &[String]) -> bool {
    questions.iter().chain(answers).all(|f| !fastrsc_java::string::trim(f).is_empty())
}

fn nth(v: &[String], i: usize) -> Result<&String, Fault> {
    v.get(i).ok_or_else(|| Fault::index_out_of_bounds(format!("Index {i} out of bounds for length {}", v.len())))
}

impl Logins {
    /// The days between wall time now and `date_set` seconds (reference DataConversions.getDaysSinceTime).
    fn days_since(world: &GameWorld, date_set: i64) -> i64 {
        (world.wall_time() / 1000 - date_set) / 86400
    }

    /// `shouldAllowLogin(ip, true)` with its answer unread, as the security settings' handler calls it.
    pub fn login_attempt(&mut self, cx: &mut Cx<'_>, ip: &str) {
        cx.pre.filter().should_allow_login(&*cx.world, ip, true);
    }

    /// CHANGE_PASS: a `PasswordChangeRequest` added to the executor; the request, which says when it has run.
    pub fn change_password(
        &mut self,
        world: &mut GameWorld,
        p: PlayerId,
        old: &str,
        new: &str,
    ) -> Rc<RefCell<GenericRequest>> {
        world.arrivals += 1;
        let arrival = world.arrivals;
        self.generic_asked(world, GenericRequest::password_change(p, old.to_string(), new.to_string(), arrival))
    }

    /// SET_RECOVERY: a `RecoveryChangeRequest` added to the executor; the request, which says when it has run.
    pub fn change_recovery(
        &mut self,
        world: &mut GameWorld,
        p: PlayerId,
        questions: &[String],
        answers: &[String],
    ) -> Rc<RefCell<GenericRequest>> {
        world.arrivals += 1;
        let arrival = world.arrivals;
        self.generic_asked(world, GenericRequest::recovery_change(p, questions.to_vec(), answers.to_vec(), arrival))
    }

    /// A security request for the next pass: its asker holds it, and it holds its player's object until it is
    /// processed, as the Java request keeps its player.
    fn generic_asked(&mut self, world: &mut GameWorld, r: GenericRequest) -> Rc<RefCell<GenericRequest>> {
        if let Some(p) = r.player {
            world.hold_player(p);
        }
        let asked = Rc::new(RefCell::new(r.clone()));
        self.security_asked.insert(r.arrival, asked.clone());
        self.generic.push(r);
        asked
    }

    /// `processed(r, done)` (Logins.java:2515-2518): the request has run, its asker sees it processed, its player let
    /// go, and the lane's next request starts.
    fn security_processed(&mut self, cx: &mut Cx<'_>, mut r: GenericRequest, writes: i64) -> Result<(), Fault> {
        r.mark_processed();
        if let Some(asked) = self.security_asked.remove(&r.arrival) {
            asked.borrow_mut().mark_processed();
        }
        if let Some(p) = r.player {
            cx.world.release_player(p);
        }
        self.done(cx, writes)
    }

    /// `securityChange(username, host, event, message)` (Logins.java:2178-2192): a `SecurityChangeLog`'s row from
    /// `host` at wall seconds now. Upstream queues it for its logger thread, apart from the change it records
    /// (MySqlGameLogger.java:93-120); so a row the store fails to keep is logged, and the change stands.
    pub(super) fn security_change(
        &mut self,
        cx: &mut Cx<'_>,
        username: &str,
        host: &str,
        event: &'static str,
        line: &str,
    ) -> Result<(), Fault> {
        let row = SecurityChange {
            event: event.to_string(),
            time_sec: cx.world.wall_time() / 1000,
            ip: self.recorded(host),
            message: line.to_string(),
        };
        let work = self.store.add_security_change(username, row);
        let username = username.to_string();
        self.then(cx, work, move |_, cx, kept| {
            if let Err(e) = kept {
                cx.world.log_line(&format!("could not keep {username}'s security change ({event}): {e}"));
            }
            Ok(())
        })
    }

    /// `securityChange(p, event, message)`: the player's, from its IP.
    fn player_security_change(
        &mut self,
        cx: &mut Cx<'_>,
        p: PlayerId,
        event: &'static str,
        line: &str,
    ) -> Result<(), Fault> {
        let player = cx.world.player(p);
        let (username, host) = (player.username.clone(), player.login_ip.clone().unwrap_or_default());
        self.security_change(cx, &username, &host, event, line)
    }

    /// `PasswordChangeRequest.processInternal` (PasswordChangeRequest.java:69-113, Logins.java:2194-2252): the
    /// current password as stored now checked first (a client from 93 on), then the new one's length (4 to 20);
    /// then the new one hashed with a salt drawn on (`bcrypt-salt`, the player's hash) off the game thread live, and
    /// written, the old one kept as the previous of the recovery questions, the previous as the earlier (:95-103),
    /// and its security change row written. A failure in the store sends nothing, as upstream's catch logs it. Both
    /// the check and the hash take the account's legacy salt (PasswordChangeRequest.java:75, :92). With
    /// `account_recovery` off no questions are kept, so neither are the passwords before, and no row is written: a
    /// deliberate deviation (design §2, D-security-details-unkept).
    pub(super) fn change_password_request(
        &mut self,
        cx: &mut Cx<'_>,
        r: GenericRequest,
        writes: i64,
    ) -> Result<(), Fault> {
        let p = r.player.ok_or_else(Fault::null_pointer)?;
        let ip = ip_of(cx.world, p);
        cx.world.log_line(&format!("Password change attempt from: {ip}"));
        let username = cx.world.player(p).username.clone();
        let work = self.store.login_data(&username);
        self.then(cx, work, move |logins, cx, stored| {
            let stored = match stored {
                Ok(Some(stored)) => stored,
                failed => {
                    let why = match failed {
                        Err(e) => e.to_string(),
                        _ => "no account".to_string(),
                    };
                    cx.world.log_line(&format!("could not read {username}'s password: {why}"));
                    return logins.security_processed(cx, r, writes);
                }
            };
            let GenericKind::PasswordChange { old_password, new_password } = r.kind.clone() else {
                return Err(Fault::illegal_state("not a password change"));
            };
            let (current, legacy) = (stored.password, stored.salt);
            let asks_old = cx.world.player(p).profile.old_password_on_change;
            let (check_current, check_legacy) = (current.clone(), legacy.clone());
            logins.hash(
                cx,
                move || {
                    if !asks_old {
                        return Ok(true);
                    }
                    passwords::check_password(Some(&old_password), Some(&check_legacy), Some(&check_current))
                },
                move |logins, cx, matches| match matches {
                    Err(e) => {
                        cx.world.log_line(&format!("could not check {username}'s password: {e}"));
                        logins.security_processed(cx, r, writes)
                    }
                    Ok(false) => {
                        cx.world.log_line(&format!(
                            "{ip} - Pass change failed: The current password did not match players record."
                        ));
                        message(cx.world, p, "No changes made, your current password did not match")?;
                        logins.security_processed(cx, r, writes)
                    }
                    Ok(true) => {
                        let length = fastrsc_java::string::length(&new_password);
                        if !(4..=20).contains(&length) {
                            cx.world.log_line(&format!(
                                "{ip} - Pass change failed: New password is either too long or too short."
                            ));
                            message(cx.world, p, "No changes made, your new password must be 4-20 characters.")?;
                            return logins.security_processed(cx, r, writes);
                        }
                        let hash = cx.world.player(p).username_hash;
                        let stream = cx.world.streams.stream(purpose::BCRYPT_SALT, hash);
                        let salt = super::bcrypt::gensalt(BCRYPT_WORK_FACTOR, &mut cx.world.streams, stream)?;
                        logins.hash(
                            cx,
                            move || passwords::hash_password(Some(&new_password), Some(&legacy), &salt),
                            move |logins, cx, hashed| {
                                let hashed = match hashed {
                                    Ok(Some(hashed)) => hashed,
                                    Ok(None) => return Err(Fault::null_pointer()),
                                    Err(e) => {
                                        cx.world.log_line(&format!("could not hash {username}'s password: {e}"));
                                        return logins.security_processed(cx, r, writes);
                                    }
                                };
                                let previous = logins.account_recovery.then(|| current.clone());
                                let work = logins.store.change_password(&username, &hashed, previous.as_deref());
                                logins.then(cx, work, move |logins, cx, changed| {
                                    match changed {
                                        Err(e) => {
                                            cx.world.log_line(&format!("could not change {username}'s password: {e}"))
                                        }
                                        Ok(()) => {
                                            // No login here keeps a verified password, so none is forgotten
                                            // (Logins.java:2238).
                                            if logins.account_recovery {
                                                // The row holds no hash: a deliberate deviation (design §2, U113).
                                                logins.player_security_change(
                                                    cx,
                                                    p,
                                                    SecurityChange::PASSWORD,
                                                    "Password changed",
                                                )?;
                                            }
                                            message(cx.world, p, "Your password was successfully changed!")?;
                                            cx.world.log_line(&format!("{ip} - Password change successful"));
                                        }
                                    }
                                    logins.security_processed(cx, r, writes)
                                })
                            },
                        )
                    }
                },
            )
        })
    }

    /// `RecoveryChangeRequest.processInternal` (RecoveryChangeRequest.java:69-158, Logins.java:2254-2309): with
    /// questions already set, a change only once no pending one younger than fourteen days stands ("You have pending
    /// recovery questions to get applied"); every field filled ("Could not set recovery questions, one or more fields
    /// empty"); each question cut to 50, each answer hashed as a password with the account's legacy salt, the five
    /// salts drawn in order on (`bcrypt-salt`, the player's hash), then the questions inserted, "Recovery questions
    /// set successfully!", or the change, "Your request to change recovery has been submitted", and the security
    /// change row. Upstream's insert of a change where an old one stands fails on its primary key, and its catch
    /// sends nothing: so here. Nothing ever applies a pending change, as upstream.
    ///
    /// With `account_recovery` off it is answered as for an account that has never set its questions: every field
    /// filled, then "Recovery questions set successfully!", the five salts drawn as a set that kept them draws them,
    /// so the stream moves as the recorded server's. Nothing is kept, so a second set is answered as the first, where
    /// upstream's submits a change of them or refuses one while a change is pending:
    /// a deliberate deviation (design §2, D-security-details-unkept).
    pub(super) fn change_recovery_request(
        &mut self,
        cx: &mut Cx<'_>,
        r: GenericRequest,
        writes: i64,
    ) -> Result<(), Fault> {
        let p = r.player.ok_or_else(Fault::null_pointer)?;
        let ip = ip_of(cx.world, p);
        cx.world.log_line(&format!("Recovery questions change from: {ip}"));
        let GenericKind::RecoveryChange { questions, answers } = &r.kind else {
            return Err(Fault::illegal_state("not a recovery change"));
        };
        let all = contains_all_info(questions, answers);
        if !self.account_recovery {
            if !all {
                message(cx.world, p, "Could not set recovery questions, one or more fields empty")?;
                cx.world.log_line(&format!("{ip} - Set recovery questions failed: One or more fields are empty."));
                return self.security_processed(cx, r, writes);
            }
            let hash = cx.world.player(p).username_hash;
            for _ in 0..5 {
                let stream = cx.world.streams.stream(purpose::BCRYPT_SALT, hash);
                super::bcrypt::gensalt(BCRYPT_WORK_FACTOR, &mut cx.world.streams, stream)?;
            }
            message(cx.world, p, "Recovery questions set successfully!")?;
            return self.security_processed(cx, r, writes);
        }
        let username = cx.world.player(p).username.clone();
        let work = self.store.recovery(&username, false);
        self.then(cx, work, move |logins, cx, set| match set {
            Err(e) => {
                cx.world.log_line(&format!("could not read {username}'s recovery questions: {e}"));
                logins.security_processed(cx, r, writes)
            }
            Ok(None) => logins.change_recovery_with(cx, r, false, all, writes),
            Ok(Some(_)) => {
                let work = logins.store.recovery(&username, true);
                logins.then(cx, work, move |logins, cx, pending| match pending {
                    Err(e) => {
                        cx.world.log_line(&format!("could not read {username}'s recovery questions: {e}"));
                        logins.security_processed(cx, r, writes)
                    }
                    Ok(pending) if pending.as_ref().is_none_or(|q| Self::days_since(cx.world, q.date_set) >= 14) => {
                        logins.change_recovery_with(cx, r, true, all, writes)
                    }
                    Ok(_) => {
                        message(cx.world, p, "You have pending recovery questions to get applied")?;
                        cx.world.log_line(&format!(
                            "{ip} - Set recovery questions failed: There is a pending request to be applied."
                        ));
                        logins.security_processed(cx, r, writes)
                    }
                })
            }
        })
    }

    fn change_recovery_with(
        &mut self,
        cx: &mut Cx<'_>,
        r: GenericRequest,
        recovery_set: bool,
        all: bool,
        writes: i64,
    ) -> Result<(), Fault> {
        let p = r.player.ok_or_else(Fault::null_pointer)?;
        if !all {
            let ip = ip_of(cx.world, p);
            message(cx.world, p, "Could not set recovery questions, one or more fields empty")?;
            cx.world.log_line(&format!("{ip} - Set recovery questions failed: One or more fields are empty."));
            return self.security_processed(cx, r, writes);
        }
        // The account's legacy salt, read as each answer is hashed with it (RecoveryChangeRequest.java:115-119).
        let username = cx.world.player(p).username.clone();
        let work = self.store.login_data(&username);
        self.then(cx, work, move |logins, cx, data| match data {
            Ok(Some(data)) => logins.hash_recovery(cx, r, recovery_set, data.salt, writes),
            failed => {
                let why = match failed {
                    Err(e) => e.to_string(),
                    _ => "no account".to_string(),
                };
                cx.world.log_line(&format!("could not read {username}'s password: {why}"));
                logins.security_processed(cx, r, writes)
            }
        })
    }

    fn hash_recovery(
        &mut self,
        cx: &mut Cx<'_>,
        r: GenericRequest,
        recovery_set: bool,
        legacy: String,
        writes: i64,
    ) -> Result<(), Fault> {
        let p = r.player.ok_or_else(Fault::null_pointer)?;
        let GenericKind::RecoveryChange { questions: asked, answers: given } = r.kind.clone() else {
            return Err(Fault::illegal_state("not a recovery change"));
        };
        let hash = cx.world.player(p).username_hash;
        let mut questions = Vec::with_capacity(5);
        let mut salts = Vec::with_capacity(5);
        for i in 0..5 {
            questions.push(max_len(nth(&asked, i)?, 50, true));
            let stream = cx.world.streams.stream(purpose::BCRYPT_SALT, hash);
            salts.push(super::bcrypt::gensalt(BCRYPT_WORK_FACTOR, &mut cx.world.streams, stream)?);
        }
        let answers: Vec<String> = (0..5).map(|i| nth(&given, i).cloned()).collect::<Result<_, _>>()?;
        let username = cx.world.player(p).username.clone();
        self.hash(
            cx,
            move || {
                let mut hashed = Vec::with_capacity(5);
                for (answer, salt) in answers.iter().zip(&salts) {
                    hashed.push(
                        passwords::hash_password(Some(answer), Some(&legacy), salt)?.ok_or_else(Fault::null_pointer)?,
                    );
                }
                Ok(hashed)
            },
            move |logins, cx, hashed| {
                let answers = match hashed {
                    Ok(answers) => answers,
                    Err(e) => {
                        cx.world.log_line(&format!("could not hash {username}'s recovery answers: {e}"));
                        return logins.security_processed(cx, r, writes);
                    }
                };
                let ip = cx.world.player(p).login_ip.clone().unwrap_or_default();
                let made = Recovery {
                    questions,
                    answers,
                    date_set: cx.world.wall_time() / 1000,
                    ip_set: logins.recorded(&ip),
                    previous: None,
                    earlier: None,
                };
                let work = logins.store.add_recovery(&username, made, recovery_set);
                logins.then(cx, work, move |logins, cx, kept| {
                    match kept {
                        Err(e) => cx.world.log_line(&format!("could not keep {username}'s recovery questions: {e}")),
                        Ok(()) => {
                            // RecoveryChangeRequest.java:147-148: the name in the braces, no question or answer.
                            let line = format!("Added questions/answers {{{username}}}");
                            logins.player_security_change(cx, p, SecurityChange::RECOVERY, &line)?;
                            message(
                                cx.world,
                                p,
                                if recovery_set {
                                    "Your request to change recovery has been submitted"
                                } else {
                                    "Recovery questions set successfully!"
                                },
                            )?;
                        }
                    }
                    logins.security_processed(cx, r, writes)
                })
            },
        )
    }

    /// CANCEL_RECOVERY_REQUEST (SecuritySettingsHandler.java:43-60, Logins.java:2011-2045): a pending change of the
    /// recovery questions younger than fourteen days removed, its security change row written, "You no longer have
    /// pending recovery question changes."; else logged and nothing sent. With `account_recovery` off no questions
    /// are kept, so none is ever pending: a deliberate deviation (design §2, D-security-details-unkept).
    pub fn cancel_recovery_change(&mut self, cx: &mut Cx<'_>, p: PlayerId) -> Result<(), Fault> {
        let ip = ip_of(cx.world, p);
        cx.world.log_line(&format!("Cancel recovery request from: {ip}"));
        if !self.account_recovery {
            cx.world
                .log_line(&format!("{ip} - Cancel recovery failed: Recovery questions not set or they are not recent"));
            return Ok(());
        }
        cx.world.hold_player(p);
        let username = cx.world.player(p).username.clone();
        let work = self.store.recovery(&username, true);
        self.then(cx, work, move |logins, cx, pending| {
            let out = match pending {
                Err(e) => {
                    cx.world.log_line(&format!("could not read {username}'s recovery questions: {e}"));
                    packet_failed(cx.world, p);
                    Ok(())
                }
                Ok(pending) if pending.as_ref().is_none_or(|q| Self::days_since(cx.world, q.date_set) >= 14) => {
                    cx.world.log_line(&format!(
                        "{ip} - Cancel recovery failed: Recovery questions not set or they are not recent"
                    ));
                    Ok(())
                }
                Ok(_) => {
                    cx.world.hold_player(p);
                    let work = logins.store.cancel_recovery_change(&username);
                    logins.then(cx, work, move |logins, cx, cancelled| {
                        let out = match cancelled {
                            Err(e) => {
                                cx.world.log_line(&format!("could not cancel {username}'s recovery change: {e}"));
                                packet_failed(cx.world, p);
                                Ok(())
                            }
                            Ok(()) => (|| {
                                // SecuritySettingsHandler.java:56.
                                logins.player_security_change(
                                    cx,
                                    p,
                                    SecurityChange::RECOVERY,
                                    "Player canceled pending request",
                                )?;
                                message(cx.world, p, "You no longer have pending recovery question changes.")?;
                                cx.world.log_line(&format!("{ip} - Cancel recovery request successful"));
                                Ok(())
                            })(),
                        };
                        cx.world.release_player(p);
                        out
                    })
                }
            };
            cx.world.release_player(p);
            out
        })
    }

    /// CHANGE_RECOVERY_REQUEST's test (SecuritySettingsHandler.java:66-72, Logins.java:2047-2069): with no pending
    /// change, or one fourteen days old, the screen; else "You have pending recovery questions to get applied". With
    /// `account_recovery` off no questions are kept, so none is ever pending:
    /// a deliberate deviation (design §2, D-security-details-unkept).
    pub fn recovery_screen(&mut self, cx: &mut Cx<'_>, p: PlayerId, screen: Screen) -> Result<(), Fault> {
        if !self.account_recovery {
            return screen(cx.world);
        }
        cx.world.hold_player(p);
        let username = cx.world.player(p).username.clone();
        let work = self.store.recovery(&username, true);
        self.then(cx, work, move |_, cx, pending| {
            let out = match pending {
                Err(e) => {
                    cx.world.log_line(&format!("could not read {username}'s recovery questions: {e}"));
                    packet_failed(cx.world, p);
                    Ok(())
                }
                Ok(pending) if pending.as_ref().is_none_or(|q| Self::days_since(cx.world, q.date_set) >= 14) => {
                    screen(cx.world)
                }
                Ok(_) => message(cx.world, p, "You have pending recovery questions to get applied"),
            };
            cx.world.release_player(p);
            out
        })
    }

    /// CHANGE_DETAILS_REQUEST's test (SecuritySettingsHandler.java:75-84, Logins.java:2071-2092): with no contact
    /// details, or details a day old, the screen; else "You have modified your details within 24 hours". With
    /// `account_recovery` off none are kept: a deliberate deviation (design §2, D-security-details-unkept).
    pub fn details_screen(&mut self, cx: &mut Cx<'_>, p: PlayerId, screen: Screen) -> Result<(), Fault> {
        if !self.account_recovery {
            return screen(cx.world);
        }
        cx.world.hold_player(p);
        let username = cx.world.player(p).username.clone();
        let work = self.store.contact_details(&username);
        self.then(cx, work, move |_, cx, details| {
            let out = match details {
                Err(e) => {
                    cx.world.log_line(&format!("could not read {username}'s contact details: {e}"));
                    packet_failed(cx.world, p);
                    Ok(())
                }
                Ok(details) if details.as_ref().is_none_or(|d| Self::days_since(cx.world, d.date_modified) >= 1) => {
                    screen(cx.world)
                }
                Ok(_) => message(cx.world, p, "You have modified your details within 24 hours"),
            };
            cx.world.release_player(p);
            out
        })
    }

    /// SET_DETAILS (SecuritySettingsHandler.java:111-172, Logins.java:2094-2156): the email cut to 255 and, unless
    /// blank, checked; then the row inserted (each field trimmed and cut, the email trimmed, wall seconds and the
    /// player's IP), "Your contact details were successfully set!", or, where one stands, each field shorter than
    /// two characters taken from it (`DataConversions.updateIfEmpty`) and the row updated, "Your contact details
    /// were successfully updated!"; then its security change row. A store failure fails the packet as upstream's
    /// exception does ([`packet_failed`]). The four lines are as the parser read them, none null. With
    /// `account_recovery` off nothing is kept, so a second set is answered as the first, where upstream's says
    /// "updated": a deliberate deviation (design §2, D-security-details-unkept).
    pub fn set_details(&mut self, cx: &mut Cx<'_>, p: PlayerId, details: &[String]) -> Result<(), Fault> {
        let full_name = nth(details, 0)?.clone();
        let zip_code = nth(details, 1)?.clone();
        let country = nth(details, 2)?.clone();
        let email = max_len(nth(details, 3)?, 255, false);
        let ip = ip_of(cx.world, p);
        let trimmed = fastrsc_java::string::trim(&email);
        if !trimmed.is_empty() && !valid_email(trimmed) {
            message(cx.world, p, "Could not set details, invalid email!")?;
            cx.world.log_line(&format!("{ip} - Set contact details failed: invalid email supplied."));
            return Ok(());
        }
        if !self.account_recovery {
            message(cx.world, p, "Your contact details were successfully set!")?;
            cx.world.log_line(&format!("{ip} - Contact details change successful"));
            return Ok(());
        }
        cx.world.hold_player(p);
        let username = cx.world.player(p).username.clone();
        let work = self.store.contact_details(&username);
        self.then(cx, work, move |logins, cx, stored| {
            let stored = match stored {
                Err(e) => {
                    cx.world.log_line(&format!("could not read {username}'s contact details: {e}"));
                    packet_failed(cx.world, p);
                    cx.world.release_player(p);
                    return Ok(());
                }
                Ok(stored) => stored,
            };
            let insert = stored.is_none();
            let (name, zip, land, mail) = match &stored {
                None => (full_name, zip_code, country, email),
                Some(s) => (
                    update_if_empty(&full_name, &s.full_name),
                    update_if_empty(&zip_code, &s.zip_code),
                    update_if_empty(&country, &s.country),
                    update_if_empty(&email, &s.email),
                ),
            };
            let login_ip = cx.world.player(p).login_ip.clone().unwrap_or_default();
            let made = ContactDetails {
                full_name: max_len(&name, 100, true),
                zip_code: max_len(&zip, 10, true),
                country: max_len(&land, 100, true),
                email: fastrsc_java::string::trim(&mail).to_string(),
                date_modified: cx.world.wall_time() / 1000,
                ip: logins.recorded(&login_ip),
            };
            let work = logins.store.put_contact_details(&username, made, insert);
            logins.then(cx, work, move |logins, cx, kept| {
                let out = match kept {
                    Err(e) => {
                        cx.world.log_line(&format!("could not keep {username}'s contact details: {e}"));
                        packet_failed(cx.world, p);
                        Ok(())
                    }
                    Ok(()) => (|| {
                        message(
                            cx.world,
                            p,
                            if insert {
                                "Your contact details were successfully set!"
                            } else {
                                "Your contact details were successfully updated!"
                            },
                        )?;
                        // SecuritySettingsHandler.java:169, whose message is empty.
                        logins.player_security_change(cx, p, SecurityChange::CONTACT, "")?;
                        cx.world.log_line(&format!("{ip} - Contact details change successful"));
                        Ok(())
                    })(),
                };
                cx.world.release_player(p);
                out
            })
        })
    }
}
