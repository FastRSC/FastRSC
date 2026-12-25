//! A forgotten password's questions and a recovery attempt, from a connection with no player (`Logins`'
//! `forgotPassword`, `recoveryAttempt`, `recover`, `authenticForgotPassword` and `authenticRecoveryAttempt`,
//! Logins.java:1701-1994): a custom client's and an authentic client's. With `account_recovery` off password recovery
//! is off, a deliberate deviation (design §2, D-no-recovery).

use super::authentic_recovery::AuthenticRecovery;
use super::generic_request::{GenericRequest, Kind as GenericKind};
use super::logins::{Cx, Logins};
use super::passwords;
use crate::fault::{Fault, Kind};
use crate::persist::character_store::SecurityChange;
use crate::protocol::custom::Parser;
use crate::rng::purpose;
use fastrsc_java::string as jstr;
use fastrsc_prelogin::login::{self, Buf};
use fastrsc_prelogin::usernames::{hash_to_username, sanitize, username_to_hash};

/// `BCRYPT_WORK_FACTOR` (Logins.java).
const BCRYPT_WORK_FACTOR: i32 = 10;

/// What a recovery attempt's connection was, as the request holds its session (`GenericRequest.RecoveryAttempt`):
/// its host and its port, which outlive the connection.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Peer {
    pub host: String,
    pub port: u16,
}

/// The `Throwable` an authentic recovery attempt's read threw, as `toString` names it: a read past the packet's end, an
/// empty block, or one that decrypts to fewer than four bytes.
pub(super) fn read_failure(e: String) -> Fault {
    if e == "BufferUnderflowException" {
        return Fault::new(Kind::Runtime, "java.nio.BufferUnderflowException", None);
    }
    if let Some(message) = e.strip_prefix("ArrayIndexOutOfBoundsException: ") {
        return Fault::index_out_of_bounds(message);
    }
    Fault::new(Kind::Runtime, "java.lang.NumberFormatException", Some(e))
}

/// Past one length-prefixed block of `b` at `at`, or -1 when it runs past the end (Logins.java:1987-1994).
fn block(b: &[u8], at: i64) -> i64 {
    if at < 0 || at >= b.len() as i64 {
        return -1;
    }
    let end = at + 1 + i64::from(b[at as usize]);
    if end <= b.len() as i64 { end } else { -1 }
}

/// The five questions, each a byte of its length (`with_newline`: and one more) and the question (with its newline).
fn questions(questions: &[String], with_newline: bool) -> Vec<u8> {
    let mut out = Vec::new();
    for q in questions {
        let length = jstr::length(q) + usize::from(with_newline);
        out.push(length as u8);
        out.extend_from_slice(q.as_bytes());
        if with_newline {
            out.push(10);
        }
    }
    out
}

impl Logins {
    /// One byte to a connection with no player, then its close, as the recovery's answers go (Logins.java:1701-1705).
    fn reply(cx: &mut Cx<'_>, session: u32, value: u8) {
        Self::write(cx, session, vec![value]);
        Self::close(cx, session);
    }

    /// The connection's host and port, as the session holds them; none for a session the pre-login pass has let
    /// go of.
    fn peer(cx: &mut Cx<'_>, session: u32) -> Option<Peer> {
        cx.pre.session(session).map(|s| Peer { host: s.connection.host_address(), port: s.connection.client_port() })
    }

    /// An inauthentic client's FORGOT_PASSWORD (LoginPacketHandler.java:801-856, Logins.java:1707-1746), between
    /// ticks: past the packet filter (else the connection closes), the account's recovery questions read; for an
    /// account with none, or no account, a 0 and the close (:818-822, :844-845), which the client shows as "Sorry, the
    /// recovery questions for this user have not been set" (Client_Base mudclient.java:12661-12669); else a 1, then the
    /// five questions, each a byte of its length and one more and the question with its newline (:846-848), and the
    /// close. A store failure is answered as the handler's catch answers it, a 0 and the close (:851-854). With
    /// `account_recovery` off password recovery is off, a deliberate deviation (design §2, D-no-recovery): no
    /// account is read and no questions are sent.
    pub(super) fn forgot_password(&mut self, cx: &mut Cx<'_>, session: u32, payload: &[u8]) -> Result<(), Fault> {
        let Some(peer) = Self::peer(cx, session) else { return Ok(()) };
        let host = peer.host;
        if !cx.pre.filter().should_allow_packet(&*cx.world, session, &host, true) {
            Self::close(cx, session);
            return Ok(());
        }
        let user = sanitize(&login::line(&mut Buf::new(payload)));
        if !self.account_recovery {
            cx.world.log_line(&format!("Forgot password attempt from: {host} for {user}: password recovery is off"));
            Self::reply(cx, session, 0);
            return Ok(());
        }
        cx.world.log_line(&format!("Forgot password attempt from: {host} for {user}"));
        let work = self.store.recovery(&user, false);
        self.then(cx, work, move |_, cx, read| {
            match read {
                Err(e) => {
                    cx.world.log_line(&format!("Exception during inauthentic client forgot password: {e}"));
                    Self::reply(cx, session, 0);
                }
                Ok(None) => Self::reply(cx, session, 0),
                Ok(Some(q)) => {
                    Self::write(cx, session, vec![1]);
                    Self::write(cx, session, questions(&q.questions, true));
                    Self::close(cx, session);
                }
            }
            Ok(())
        })
    }

    /// An inauthentic client's RECOVERY_ATTEMPT (LoginPacketHandler.java:953-966, Logins.java:300-321): the account,
    /// both passwords, the client's uid, then five answers, each normalized to 50. It goes to the executor with no test
    /// first. A packet too short for the uid throws in the uid's read, and the channel's exception handler closes the
    /// connection unanswered (LoginPacketHandler.java:958, RSCConnectionHandler.java:154-173).
    pub(super) fn custom_recovery_attempt(
        &mut self,
        cx: &mut Cx<'_>,
        session: u32,
        payload: &[u8],
        arrival: i64,
    ) -> Result<(), Fault> {
        let mut b = Buf::new(payload);
        let user = sanitize(jstr::trim(&login::line(&mut b)));
        let old_password = jstr::trim(&login::line(&mut b)).to_string();
        let new_password = jstr::trim(&login::line(&mut b)).to_string();
        if b.remaining() < 8 {
            Self::close(cx, session);
            return Ok(());
        }
        b.bytes(8).expect("eight remain");
        let answers = (0..5).map(|_| Parser::normalize(jstr::trim(&login::line(&mut b)), 50)).collect();
        let Some(peer) = Self::peer(cx, session) else { return Ok(()) };
        self.attempted(
            GenericRequest::recovery_attempt(session, user, old_password, new_password, answers, arrival),
            peer,
        );
        Ok(())
    }

    /// A recovery attempt for the executor's next pass, its connection's host and port kept with it.
    fn attempted(&mut self, r: GenericRequest, peer: Peer) {
        self.recovery_peers.insert(r.arrival, peer);
        self.generic.push(r);
    }

    /// `RecoveryAttemptRequest.processInternal` (RecoveryAttemptRequest.java:90-174, Logins.java:1748-1848). Its IP
    /// is the channel's `remoteAddress().toString()`, "/host:port", whose login attempt is counted and tested
    /// (:91-97). Then, with `account_recovery` on, the account read: one online, or without recovery questions, is
    /// answered 0 and closed (:112-122); else the old password checked against the two before the current one, and
    /// the five answers against theirs, off the game thread (:127-133), the attempt kept (:135), and for four right of
    /// six a new password of 4 to 20 characters hashed with the account's legacy salt and a salt drawn on
    /// (`bcrypt-salt`, the account's hash), written, and answered 1 (:138-158); anything else is answered 0 (:139-143,
    /// :160-167). A store failure is answered as the catch answers it, a 0 and the close (:169-173).
    ///
    /// - An attempt for a name with no account is answered as one without questions:
    ///   a deliberate deviation (design §2, U151).
    /// - Online is the account's session held by a world that is up, or its player on this world:
    ///   a deliberate deviation (design §2, U153).
    /// - The guess is counted under the connection's host, and a host past `max_password_guesses_per_five_minutes`
    ///   is answered 0 and closed before anything is read, as its logins are refused:
    ///   a deliberate deviation (design §2, U252).
    /// - The server log holds no password hash: a deliberate deviation (design §2, U113).
    ///
    /// The client shows 0 as "Sorry, recovery failed. You may try again in 1 hour" and 1 as "Your pass has been reset"
    /// (Client_Base mudclient.java:12756-12785). With `account_recovery` off password recovery is off,
    /// a deliberate deviation (design §2, D-no-recovery): after the IP's counts, nothing is read, checked, kept or set.
    pub(super) fn recovery_attempt(&mut self, cx: &mut Cx<'_>, r: GenericRequest, writes: i64) -> Result<(), Fault> {
        let GenericKind::RecoveryAttempt { session, username, .. } = &r.kind else {
            return Err(Fault::illegal_state("not a recovery attempt"));
        };
        let (session, username) = (*session, username.clone());
        let Peer { host, port } = self.recovery_peers.remove(&r.arrival).ok_or_else(Fault::null_pointer)?;
        let ip = format!("/{host}:{port}");
        if !self.account_recovery {
            cx.pre.filter().add_password_attempt(&*cx.world, &ip);
            if cx.pre.filter().should_allow_login(&*cx.world, &ip, false) {
                cx.world.log_line(&format!("Recovery attempt for {username} aborted: password recovery is off"));
            }
            Self::reply(cx, session, 0);
            return self.recovery_processed(cx, r, writes);
        }
        if !cx.pre.filter().should_allow_login(&*cx.world, &ip, false) {
            Self::reply(cx, session, 0);
            return self.recovery_processed(cx, r, writes);
        }
        let admin = cx.pre.filter().is_host_admin(&host);
        if cx.pre.filter().guesses_exceeded(&*cx.world, &host, admin) {
            cx.world.log_line(&format!("Recovery attempt for {username} refused: {host} is past its password guesses"));
            Self::reply(cx, session, 0);
            return self.recovery_processed(cx, r, writes);
        }
        cx.pre.filter().add_password_attempt(&*cx.world, &host);
        let hash = username_to_hash(&sanitize(&username));
        let work = self.store.for_recovery(&username);
        self.then(cx, work, move |logins, cx, read| {
            let read = match read {
                Err(e) => {
                    cx.world.log_line(&format!("could not read {username} for a recovery attempt: {e}"));
                    Self::reply(cx, session, 0);
                    return logins.recovery_processed(cx, r, writes);
                }
                Ok(read) => read,
            };
            let held = read
                .as_ref()
                .is_some_and(|f| f.online || cx.world.online_player(hash).is_some() || logins.fence.holds(hash));
            let Some((data, Some(q))) = read.filter(|_| !held).map(|f| (f.data, f.recovery)) else {
                let why = if held { "player logged in." } else { "not having recovery." };
                cx.world.log_line(&format!("Recovery attempt for {username} aborted due to {why}"));
                Self::reply(cx, session, 0);
                return logins.recovery_processed(cx, r, writes);
            };
            let GenericKind::RecoveryAttempt { old_password, answers, .. } = r.kind.clone() else {
                return Err(Fault::illegal_state("not a recovery attempt"));
            };
            let salt = data.salt;
            let legacy = salt.clone();
            logins.hash(
                cx,
                move || {
                    let check =
                        |plain: &str, stored: Option<&str>| passwords::check_password(Some(plain), Some(&salt), stored);
                    let mut correct = i32::from(
                        check(&old_password, q.previous.as_deref())? || check(&old_password, q.earlier.as_deref())?,
                    );
                    for (j, answer) in answers.iter().enumerate().take(5) {
                        let stored = q.answers.get(j).ok_or_else(|| {
                            Fault::new(
                                Kind::Runtime,
                                "java.lang.IndexOutOfBoundsException",
                                Some(format!("Index {j} out of bounds for length {}", q.answers.len())),
                            )
                        })?;
                        correct += i32::from(check(answer, Some(stored))?);
                    }
                    Ok(correct)
                },
                move |logins, cx, correct| {
                    let correct = match correct {
                        Err(e) => {
                            cx.world.log_line(&format!("could not check {username}'s recovery answers: {e}"));
                            Self::reply(cx, session, 0);
                            return logins.recovery_processed(cx, r, writes);
                        }
                        Ok(correct) => correct,
                    };
                    let at = cx.world.wall_time() / 1000;
                    let work = logins.store.add_recovery_attempt(&username, at, &logins.recorded(&host));
                    logins.then(cx, work, move |logins, cx, kept| {
                        let GenericKind::RecoveryAttempt { new_password, .. } = &r.kind else {
                            return Err(Fault::illegal_state("not a recovery attempt"));
                        };
                        let length = jstr::length(new_password);
                        if let Err(e) = kept {
                            cx.world.log_line(&format!("could not keep {username}'s recovery attempt: {e}"));
                        } else if correct < 4 {
                            cx.world.log_line(&format!(
                                "Recovery attempt for {username} is NOT successful with {correct} correct guesses."
                            ));
                        } else if !(4..=20).contains(&length) {
                            cx.world.log_line(&format!(
                                "Recover attempt for {username} is not successful. Password is either too long or too \
                                 short"
                            ));
                        } else {
                            return logins.recover(cx, r, hash, host, legacy, correct, writes);
                        }
                        Self::reply(cx, session, 0);
                        logins.recovery_processed(cx, r, writes)
                    })
                },
            )
        })
    }

    /// A recovery's new password hashed and written (RecoveryAttemptRequest.java:145-158, Logins.java:1850-1875), its
    /// row with no hash (U113). No login here keeps a verified password, so none is forgotten (Logins.java:1867).
    #[allow(clippy::too_many_arguments)]
    fn recover(
        &mut self,
        cx: &mut Cx<'_>,
        r: GenericRequest,
        hash: i64,
        host: String,
        legacy: String,
        correct: i32,
        writes: i64,
    ) -> Result<(), Fault> {
        let GenericKind::RecoveryAttempt { session, username, new_password, .. } = r.kind.clone() else {
            return Err(Fault::illegal_state("not a recovery attempt"));
        };
        let stream = cx.world.streams.stream(purpose::BCRYPT_SALT, hash);
        let salt = super::bcrypt::gensalt(BCRYPT_WORK_FACTOR, &mut cx.world.streams, stream)?;
        self.hash(
            cx,
            move || passwords::hash_password(Some(&new_password), Some(&legacy), &salt),
            move |logins, cx, hashed| {
                let hashed = match hashed {
                    Ok(Some(hashed)) => hashed,
                    Ok(None) => return Err(Fault::null_pointer()),
                    Err(e) => {
                        cx.world.log_line(&format!("could not hash {username}'s recovered password: {e}"));
                        Self::reply(cx, session, 0);
                        return logins.recovery_processed(cx, r, writes);
                    }
                };
                let work = logins.store.change_password(&username, &hashed, None);
                logins.then(cx, work, move |logins, cx, changed| {
                    match changed {
                        Err(e) => {
                            cx.world.log_line(&format!("could not recover {username}'s password: {e}"));
                            Self::reply(cx, session, 0);
                        }
                        Ok(()) => {
                            logins.security_change(
                                cx,
                                &username,
                                &host,
                                SecurityChange::PASSWORD,
                                "(@Recovery) Password changed",
                            )?;
                            cx.world.log_line(&format!(
                                "Recovery attempt for {username} is successful with {correct} correct guesses"
                            ));
                            Self::reply(cx, session, 1);
                        }
                    }
                    logins.recovery_processed(cx, r, writes)
                })
            },
        )
    }

    /// `processed(r, done)` (Logins.java:2515-2518): the request has run, and the lane's next request starts.
    fn recovery_processed(&mut self, cx: &mut Cx<'_>, mut r: GenericRequest, writes: i64) -> Result<(), Fault> {
        r.mark_processed();
        self.done(cx, writes)
    }

    /// An authentic client's FORGOT_PASSWORD (LoginPacketHandler.java:749-800, Logins.java:1877-1926), the branch
    /// every connection not marked custom takes (:83-91): the name's hash read (a packet too short for it throws, and
    /// the connection's exception handler closes it unanswered, RSCConnectionHandler.java:154-173), a short 0 (:776),
    /// the IP's login counted (:778); then, with the login rate allowing it and recovery questions kept for the
    /// account, the successful 1 (ForgotPasswordResponse.java:3), the five questions each a byte of its length and its
    /// bytes, and the close (:779-796); else the unsuccessful 0 (ForgotPasswordResponse.java:4) and the close
    /// (:797-799), a store failure as well (:758-772). The account is read only once the rate allows, where upstream
    /// reads it first: the answer is the same. The 177 client reads the short, then shows the 0 as "Sorry, the
    /// recovery questions for this user have not been set" (mudclient177-deob mudclient.java:2510-2519). With
    /// `account_recovery` off password recovery is off, a deliberate deviation (design §2, D-no-recovery): every one
    /// is answered 0.
    pub(super) fn authentic_forgot_password(
        &mut self,
        cx: &mut Cx<'_>,
        session: u32,
        payload: &[u8],
    ) -> Result<(), Fault> {
        if payload.len() < 8 {
            Self::close(cx, session);
            return Ok(());
        }
        let Some(Peer { host: ip, .. }) = Self::peer(cx, session) else { return Ok(()) };
        if !self.account_recovery {
            cx.world.log_line(&format!("Forgot password attempt from: {ip}: password recovery is off"));
            Self::write(cx, session, vec![0, 0]);
            cx.pre.filter().should_allow_login(&*cx.world, &ip, true);
            Self::reply(cx, session, 0);
            return Ok(());
        }
        cx.world.log_line(&format!("Forgot password attempt from: {ip}"));
        let hash = i64::from_be_bytes(payload[..8].try_into().expect("eight bytes"));
        let username = sanitize(&hash_to_username(hash));
        Self::write(cx, session, vec![0, 0]);
        if !cx.pre.filter().should_allow_login(&*cx.world, &ip, true) {
            Self::reply(cx, session, 0);
            return Ok(());
        }
        let work = self.store.recovery(&username, false);
        self.then(cx, work, move |_, cx, read| {
            match read {
                Err(e) => {
                    cx.world.log_line(&format!("error - trying to recover {username}: {e}"));
                    Self::reply(cx, session, 0);
                }
                Ok(None) => Self::reply(cx, session, 0),
                Ok(Some(q)) => {
                    Self::write(cx, session, vec![1]);
                    Self::write(cx, session, questions(&q.questions, false));
                    Self::close(cx, session);
                }
            }
            Ok(())
        })
    }

    /// An authentic client's RECOVERY_ATTEMPT (LoginPacketHandler.java:863-951, Logins.java:1928-1985): the name's
    /// hash, the random.dat int, six password blocks and five answers, each a length byte and that many RSA blocks of
    /// seven characters, each block a length byte and its bytes; a read past the packet's end throws, and the
    /// connection closes unanswered (RSCConnectionHandler.java:154-173). Then the 0 written after the read (:940) and
    /// the IP's login counted (:942). With `account_recovery` on, the blocks are decrypted off the game thread as a
    /// login's are ([`AuthenticRecovery`]), and the attempt queued as a custom client's ([`Logins::recovery_attempt`])
    /// unless the login rate refuses it or a block failed, which is answered with the unsuccessful 0
    /// (RecoverResponse.java:4) and the close (:946-947). The 177 client reads the first byte, then shows the 0 as
    /// "Sorry, recovery failed. You may try again in 1 hour" (mudclient177-deob mudclient.java:2594-2623). With
    /// `account_recovery` off password recovery is off, a deliberate deviation (design §2, D-no-recovery): no block is
    /// decrypted, and every one is answered as a failed attempt, the 0 then 0.
    pub(super) fn authentic_recovery_attempt(
        &mut self,
        cx: &mut Cx<'_>,
        session: u32,
        payload: Vec<u8>,
        arrival: i64,
    ) -> Result<(), Fault> {
        let Some(peer) = Self::peer(cx, session) else { return Ok(()) };
        let ip = peer.host.clone();
        if self.account_recovery {
            let session_id = cx.pre.session(session).map_or(-1, |s| s.session_id);
            let keys = self.keys.clone();
            return self.compute(
                cx,
                move || AuthenticRecovery::read(&payload, &|b| keys.decrypt(b), session_id).map_err(read_failure),
                move |logins, cx, read| {
                    let read = match read {
                        Ok(Some(read)) => read,
                        failed => {
                            let why = match failed {
                                Err(e) => e.to_string(),
                                _ => "an answer longer than a client sends".to_string(),
                            };
                            cx.world.log_line(&format!(
                                "could not read a recovery attempt from {ip}: {why}: closing the connection"
                            ));
                            Self::close(cx, session);
                            return Ok(());
                        }
                    };
                    cx.world.log_line(&format!("Recovery attempt from: {ip}"));
                    Self::write(cx, session, vec![0]);
                    if cx.pre.filter().should_allow_login(&*cx.world, &ip, true) && !read.errored {
                        let AuthenticRecovery { username, old_password, new_password, answers, .. } = read;
                        let r = GenericRequest::recovery_attempt(
                            session,
                            username,
                            old_password,
                            new_password,
                            answers.to_vec(),
                            arrival,
                        );
                        logins.attempted(r, peer);
                    } else {
                        Self::reply(cx, session, 0);
                    }
                    Ok(())
                },
            );
        }
        let mut at = 12;
        for _ in 0..6 {
            if at < 0 {
                break;
            }
            at = block(&payload, at);
        }
        for _ in 0..5 {
            if at < 0 {
                break;
            }
            if at >= payload.len() as i64 {
                at = -1;
                break;
            }
            let blocks = usize::from(payload[at as usize]).div_ceil(7);
            at += 1;
            for _ in 0..blocks {
                if at < 0 {
                    break;
                }
                at = block(&payload, at);
            }
        }
        if at < 0 {
            Self::close(cx, session);
            return Ok(());
        }
        cx.world.log_line(&format!("Recovery attempt from: {ip}: password recovery is off"));
        Self::write(cx, session, vec![0]);
        cx.pre.filter().should_allow_login(&*cx.world, &ip, true);
        Self::reply(cx, session, 0);
        Ok(())
    }
}
