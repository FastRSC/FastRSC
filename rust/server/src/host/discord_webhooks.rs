//! `fastrsc.server.ops.DiscordWebhooks`: upstream's `DiscordService`'s webhooks (DiscordService.java) as an
//! [`EventSink`]: each event made into upstream's line or embed and queued while the conf wants its kind, and every
//! 50 ms a thread of its own posts the queues to their webhooks as JSON (:604-686, :706-748). A world has one only
//! when its conf wants a Discord webhook or the bot ([`wanted`]); the deployment's confs want none.
//!
//! Unsupported: the Discord bot (JDA, `want_discord_bot` with a `<server name>.tok`), refused as the sink is made, so
//! a line for its channel is logged as unsent, as upstream logs it with no bot running (:350-360); the event
//! handler's profile upstream adds to a late tick's monitoring line (:548-550), which goes without it; and the
//! auction, abuse report and downtime webhooks, which nothing here sends to and which a conf that wants them is told
//! of as the sink is made.
//!
//! The POST is HTTP/1.1 over a socket of its own, through rustls with the system's trusted certificates for an
//! `https` webhook, where Java's is `HttpURLConnection`'s; each connection is closed after its answer's status.

pub use crate::ops::ops_event::wanted;
use crate::ops::ops_event::{EventSink, OpsEvent};
use fastrsc_world::config::server_config::Discord;
use std::collections::VecDeque;
use std::io::{self, Read, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex, OnceLock, PoisonError};
use std::thread::JoinHandle;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

/// The embeds' colours (DiscordService.java:823, :828, :866, :929, :964, :997).
const FLAGGED: &str = "13851276";
const CENSORED: &str = "10949120";
const ALERT: &str = "16753433";
const GREEN: &str = "1087508";
const BABY: &str = "8942042";

/// How often the sender posts what is queued.
const PERIOD: Duration = Duration::from_millis(50);
/// How long a webhook has to take a connection, a request and to answer, where `HttpURLConnection` waits as long
/// as the system lets it.
const TIMEOUT: Duration = Duration::from_secs(30);
/// How long a close waits for the sender's run under way (DiscordWebhooks.java:340).
const CLOSE_WAIT: Duration = Duration::from_secs(60);

pub type Log = Arc<dyn Fn(&str) + Send + Sync>;

/// A message with one embed (DiscordEmbed.java:11-26), its fields JSON-quoted as made.
struct Embed {
    title: String,
    content: String,
    color: String,
    description: String,
}

impl Embed {
    fn new(title: &str, content: &str, color: &str, description: &str) -> Embed {
        Embed { title: quote(title), content: quote(content), color: quote(color), description: quote(description) }
    }
}

struct Shared {
    config: Discord,
    log: Log,
    staff_command_requests: Mutex<VecDeque<String>>,
    monitoring_requests: Mutex<VecDeque<String>>,
    naughty_words_requests: Mutex<VecDeque<Embed>>,
    general_logs: Mutex<VecDeque<String>>,
    monitoring_last_update: Mutex<i64>,
    /// The wall clock the monitoring limit reads (DiscordService.java:553), epoch ms.
    wall_clock: Box<dyn Fn() -> i64 + Send + Sync>,
    /// The zone the lines' stamps are in, the host's unless a test sets one.
    zone: crate::calendar::Zone,
}

struct Sender {
    stopped: Arc<(Mutex<bool>, Condvar)>,
    thread: JoinHandle<()>,
}

pub struct DiscordWebhooks {
    shared: Arc<Shared>,
    sender: Mutex<Option<Sender>>,
    closed: AtomicBool,
}

fn system_millis() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64)
}

impl DiscordWebhooks {
    /// DiscordService.java:69-99, :739-748: with the bot wanted, the token file looked for in the working directory,
    /// the data root here; then the sender started. The error is the refusal of a bot with its token file.
    pub fn new(config: &Discord, server_name: &str, data_root: &Path, log: Log) -> Result<DiscordWebhooks, String> {
        let zone = super::local_time::zone(None)?;
        DiscordWebhooks::with_clock(config, server_name, data_root, log, Box::new(system_millis), zone)
    }

    /// [`DiscordWebhooks::new`] with the wall clock the monitoring limit reads and the zone the stamps are in.
    pub fn with_clock(
        config: &Discord,
        server_name: &str,
        data_root: &Path,
        log: Log,
        wall_clock: Box<dyn Fn() -> i64 + Send + Sync>,
        zone: crate::calendar::Zone,
    ) -> Result<DiscordWebhooks, String> {
        if let Some(bot) = super::unsupported_settings::discord_bot(config, server_name, data_root) {
            return Err(bot);
        }
        if config.want_discord_bot {
            log(&format!("{server_name}.tok not found. Cannot start bot."));
            log("gitlab.pat not found. Cannot start gitlab API.");
        }
        if config.want_discord_auction_updates {
            log(
                "want_discord_auction_updates is unsupported: auction sales and cancellations are not posted to Discord",
            );
        }
        if config.want_discord_report_abuse_updates {
            log("want_discord_report_abuse_updates is unsupported: abuse reports are not posted to Discord; they are \
                 kept in abuse_reports");
        }
        if config.want_discord_downtime_reports {
            log(
                "want_discord_downtime_reports is unsupported: this server has no offline monitor to report a downtime",
            );
        }
        let shared = Arc::new(Shared {
            config: config.clone(),
            log,
            staff_command_requests: Mutex::default(),
            monitoring_requests: Mutex::default(),
            naughty_words_requests: Mutex::default(),
            general_logs: Mutex::default(),
            monitoring_last_update: Mutex::new(0),
            wall_clock,
            zone,
        });
        let stopped = Arc::new((Mutex::new(false), Condvar::new()));
        let (runs, stop) = (shared.clone(), stopped.clone());
        let thread = std::thread::Builder::new()
            .name(format!("{server_name} : DiscordServiceThread"))
            .spawn(move || {
                // At a fixed rate: each run 50 ms after the one before began, or at once after one that ran longer.
                let mut next = Instant::now();
                loop {
                    runs.run();
                    next += PERIOD;
                    let now = Instant::now();
                    if next < now {
                        next = now;
                    }
                    let (lock, wake) = &*stop;
                    let mut done = lock.lock().unwrap_or_else(PoisonError::into_inner);
                    while !*done {
                        let left = next.saturating_duration_since(Instant::now());
                        if left.is_zero() {
                            break;
                        }
                        done = wake.wait_timeout(done, left).unwrap_or_else(PoisonError::into_inner).0;
                    }
                    if *done {
                        return;
                    }
                }
            })
            .map_err(|e| format!("the Discord sender: {e}"))?;
        Ok(DiscordWebhooks {
            shared,
            sender: Mutex::new(Some(Sender { stopped, thread })),
            closed: AtomicBool::new(false),
        })
    }

    /// A sink that posts to the staff commands' webhook at `url` alone, as `server_name`: the website's.
    pub fn staff_commands(url: &str, server_name: &str, data_root: &Path, log: Log) -> Result<DiscordWebhooks, String> {
        DiscordWebhooks::new(&staff_commands_only(url), server_name, data_root, log)
    }

    /// What each queue holds: the staff commands', the monitoring's, the naughty words' and the general log's.
    pub fn queued(&self) -> [usize; 4] {
        let s = &self.shared;
        [
            lock(&s.staff_command_requests).len(),
            lock(&s.monitoring_requests).len(),
            lock(&s.naughty_words_requests).len(),
            lock(&s.general_logs).len(),
        ]
    }
}

/// The conf of [`DiscordWebhooks::staff_commands`]: the staff commands' webhook at `url`, and nothing else wanted.
pub fn staff_commands_only(url: &str) -> Discord {
    Discord {
        discord_staff_commands_webhook_url: url.to_string(),
        want_discord_staff_commands: true,
        ..Discord::default()
    }
}

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

impl EventSink for DiscordWebhooks {
    fn accept(&self, event: OpsEvent) {
        self.shared.accept(event);
    }

    /// DiscordService.java:750-766: the sender stopped, what is queued sent once more, then dropped.
    fn close(&self) {
        if self.closed.swap(true, Ordering::SeqCst) {
            return;
        }
        if let Some(sender) = lock(&self.sender).take() {
            let (stop, wake) = &*sender.stopped;
            *lock(stop) = true;
            wake.notify_all();
            let deadline = Instant::now() + CLOSE_WAIT;
            while !sender.thread.is_finished() && Instant::now() < deadline {
                std::thread::sleep(Duration::from_millis(10));
            }
            if sender.thread.is_finished() {
                let _ = sender.thread.join();
            }
        }
        let s = &self.shared;
        s.run();
        lock(&s.staff_command_requests).clear();
        lock(&s.monitoring_requests).clear();
        lock(&s.naughty_words_requests).clear();
        lock(&s.general_logs).clear();
    }
}

impl Shared {
    fn accept(&self, event: OpsEvent) {
        match event {
            OpsEvent::StaffCommand { at, world, group, player, x, y, command } => self.staff_command(format!(
                "{} [{world}] {} {player}: [X: {x}, Y: {y}] used command: {command}",
                self.stamp(at),
                group_name(group)
            )),
            OpsEvent::StaffAction { at, world, group, player, text } => {
                self.staff_action(&format!("{} [{world}] {} {player}: ", self.stamp(at), group_name(group)), &text);
            }
            OpsEvent::Failure { at, world, error, trace } => {
                let trace = units(&trace);
                let text = format!("```{error} {}```", java_text(&trace[..trace.len().min(1500)]));
                self.general_log(format!("{} [{world}] [ERROR]: {}", self.stamp(at), text.replace('"', "")));
            }
            OpsEvent::ServerBehind { world, line, .. } => self.monitoring(format!("**=== {world}===**\n{line}")),
            OpsEvent::Monitoring { text, .. } => self.monitoring(text),
            OpsEvent::CrossChat { .. } => (self.log)("Discord Bot could not send message to CROSS_CHAT_CHANNEL."),
            OpsEvent::FilteredMessage { world, player, x, y, context, typed, sent, problems, .. } => {
                self.filtered(&world, &player, x, y, &context, &typed, &sent, &problems);
            }
            OpsEvent::AlertWords { world, player, x, y, context, typed, words, .. } => {
                if self.naughty_words(&context) {
                    let mut main = said(&player, " sent the following message to **", &context, x, y, &typed);
                    main.push_str("\n\n```\n**Alertwords found:**\n```\n");
                    for word in &words {
                        main.push_str(word);
                        main.push('\n');
                    }
                    main.push_str("```");
                    lock(&self.naughty_words_requests).push_back(Embed::new(
                        &format!("**===  Message by {player} contained alertword on {world}  ===**"),
                        "",
                        ALERT,
                        &main,
                    ));
                }
            }
            OpsEvent::BabyModeFiltered { world, player, x, y, context, typed, .. } => {
                if self.naughty_words(&context) {
                    let mut main = said(&player, " sent the following message to **", &context, x, y, &typed);
                    main.push_str("```\n");
                    lock(&self.naughty_words_requests).push_back(Embed::new(
                        &format!("**===  Message by {player} was filtered on {world} due to **Baby Mode**  ===**"),
                        "",
                        BABY,
                        &main,
                    ));
                }
            }
            OpsEvent::FilterWordChanged { world, player, list, word, added, .. } => {
                if self.config.want_discord_naughty_words_updates {
                    let main = format!(
                        "**{player}** {} the word **{word}** {} **{list}s.txt**\n\nThis change was made on the \
                         **{world}** server, but will take effect on all servers with filtering enabled either when \
                         they reboot, or if the command **::syncgoodwordsbadwords** aka **::sgb** is run.",
                        if added { "added" } else { "removed" },
                        if added { "to" } else { "from" }
                    );
                    let title =
                        format!("**===  {list}{}{player}   ===**", if added { " added by " } else { " removed by " });
                    lock(&self.naughty_words_requests).push_back(Embed::new(&title, "", GREEN, &main));
                }
            }
            OpsEvent::SpaceFilteringChanged { world, player, on, .. } => {
                if self.config.want_discord_naughty_words_updates {
                    let main = format!(
                        "**{player}** {} **S P A C E   F I L T E R I N G** \n\nThis change was made on the **{world}** \
                         server.",
                        if on { "enabled" } else { "disabled" }
                    );
                    lock(&self.naughty_words_requests).push_back(Embed::new("", "", GREEN, &main));
                }
            }
            OpsEvent::BabyModeChanged { world, player, threshold, .. } => {
                if self.config.want_discord_naughty_words_updates {
                    let change = if threshold > 0 {
                        format!("** set Baby Mode level threshold to: **{threshold}**")
                    } else {
                        "** disabled Baby Mode.".to_string()
                    };
                    let main = format!("**{player}{change}\n\nThis change was made on the **{world}** server.");
                    lock(&self.naughty_words_requests).push_back(Embed::new("", "", GREEN, &main));
                }
            }
        }
    }

    /// `[yyyy-MM-dd HH:mm:ss]` in the host's zone.
    fn stamp(&self, at: i64) -> String {
        format!("[{}]", crate::ops::instant::seconds_stamp(at, &self.zone))
    }

    /// DiscordService.java:465-469.
    fn staff_command(&self, line: String) {
        if self.config.want_discord_staff_commands {
            lock(&self.staff_command_requests).push_back(line);
        }
    }

    /// DiscordService.java:471-501: split under Discord's 2,000 characters, at a ", " where it can.
    fn staff_action(&self, prefix: &str, text: &str) {
        let message = units(text);
        let chunk_len = 1900 - units(prefix).len() as i64;
        if chunk_len <= 0 || message.len() as i64 <= chunk_len {
            self.staff_command(format!("{prefix}{text}"));
            return;
        }
        let chunk_len = chunk_len as usize;
        let mut start = 0;
        while start < message.len() {
            let mut end = (start + chunk_len).min(message.len());
            if end < message.len()
                && let Some(boundary) = last_index_of(&message, &[u16::from(b','), u16::from(b' ')], end)
                && boundary > start
            {
                end = boundary + 2;
            }
            self.staff_command(format!("{prefix}{}", java_text(&message[start..end])));
            start = end;
        }
    }

    /// DiscordService.java:542-546.
    fn general_log(&self, line: String) {
        if self.config.want_discord_general_logging {
            lock(&self.general_logs).push_back(line);
        }
    }

    /// DiscordService.java:552-559: none within an hour of the last, on the wall clock. An hour is
    /// a deliberate deviation (design §2, U94).
    fn monitoring(&self, message: String) {
        let mut last = lock(&self.monitoring_last_update);
        let now = (self.wall_clock)();
        if self.config.want_discord_monitoring_updates && now >= *last + 3600 * 1000 {
            lock(&self.monitoring_requests).push_back(message);
            *last = now;
        }
    }

    /// DiscordService.java:770-775, :793-797: never a private message's.
    fn naughty_words(&self, context: &str) -> bool {
        self.config.want_discord_naughty_words_updates && !context.contains("private messages")
    }

    /// DiscordService.java:780-842.
    #[allow(clippy::too_many_arguments)]
    fn filtered(
        &self,
        world: &str,
        player: &str,
        x: i32,
        y: i32,
        context: &str,
        typed: &str,
        sent: &str,
        problems: &[String],
    ) {
        if !self.naughty_words(context) {
            return;
        }
        let mut main = said(player, " attempted to send the following message to **", context, x, y, typed);
        let (title, colour) = if typed == sent {
            main.push_str("\n\n```\n**Their message was sent unaltered.**\n");
            (format!("**===  Message by {player} was flagged on {world}  ===**"), FLAGGED)
        } else {
            main.push_str("\n\n```\n**This message was sent instead:**\n```\n");
            main.push_str(sent);
            main.push_str("\n\n```");
            (format!("**===  Message by {player} was censored on {world}  ===**"), CENSORED)
        };
        main.push_str("\n**Filtering rules triggered:**\n```\n");
        for problem in problems {
            main.push_str(problem);
            main.push('\n');
        }
        main.push_str("```");
        lock(&self.naughty_words_requests).push_back(Embed::new(&title, "", colour, &main));
    }

    /// DiscordService.java:706-737: each queue to its webhook in turn; a webhook that cannot be reached logged, one
    /// whose address cannot be used ending the run, the rest left for the next.
    fn run(&self) {
        let c = &self.config;
        let ran = (|| {
            while let Some(message) = lock(&self.staff_command_requests).pop_front() {
                // A staff line carries what staff typed; Discord pings no one for it, a deliberate deviation (design §2, D-staff-posts-ping-no-one).
                self.post(
                    &c.discord_staff_commands_webhook_url,
                    &format!("{{\"content\": \"{}\", \"allowed_mentions\": {{\"parse\": []}}}}", quote(&message)),
                )?;
            }
            while let Some(message) = lock(&self.monitoring_requests).pop_front() {
                self.post(&c.discord_monitoring_webhook_url, &content_body(&message))?;
            }
            while let Some(embed) = lock(&self.naughty_words_requests).pop_front() {
                self.post(&c.discord_naughty_words_webhook_url, &embed_body(&embed))?;
            }
            while let Some(message) = lock(&self.general_logs).pop_front() {
                self.post(&c.discord_general_webhook_url, &content_body(&message))?;
            }
            Ok::<(), String>(())
        })();
        if let Err(e) = ran {
            (self.log)(&format!("Discord: {e}"));
        }
    }

    /// The POST, its answer's status read and nothing more, a failure to connect or write logged
    /// (DiscordService.java:612-644); an address that is no URL to post to the error.
    fn post(&self, webhook_url: &str, body: &str) -> Result<(), String> {
        let target = Target::of(webhook_url)?;
        if let Err(e) = target.post(body.as_bytes()) {
            (self.log)(&format!("Discord: {e}"));
        }
        Ok(())
    }
}

/// `{"content": "…"}`.
fn content_body(message: &str) -> String {
    format!("{{\"content\": \"{}\"}}", quote(message))
}

fn embed_body(e: &Embed) -> String {
    format!(
        "{{ \"content\": \"{}\", \"embeds\": [ {{ \"title\": \"{}\", \"color\": {}, \"description\": \"{}\" }} ] }}",
        e.content, e.title, e.color, e.description
    )
}

/// Group.java:34-52.
pub fn group_name(group: i32) -> &'static str {
    match group {
        0 | 1 => "Admin",
        2 | 3 => "Mod",
        5 | 7 => "Event",
        8 => "Pmod",
        _ => "",
    }
}

/// DiscordService.java:799-816, :852-866: who said what, where.
fn said(player: &str, verb: &str, context: &str, x: i32, y: i32, typed: &str) -> String {
    let mut main = format!("**{player}**{verb}{context}");
    if context == "public chat" {
        main.push_str(&format!("** near ({x}, {y}):"));
    } else {
        main.push_str(":**");
    }
    main.push_str("\n```\n");
    main.push_str(typed);
    main
}

fn units(s: &str) -> Vec<u16> {
    s.encode_utf16().collect()
}

/// UTF-16 units as the JVM sends them in UTF-8: a lone surrogate, which a cut through a pair leaves, as `?`.
fn java_text(u: &[u16]) -> String {
    char::decode_utf16(u.iter().copied()).map(|c| c.unwrap_or('?')).collect()
}

/// `String.lastIndexOf(str, fromIndex)` over UTF-16 units.
fn last_index_of(s: &[u16], wanted: &[u16], from: usize) -> Option<usize> {
    if wanted.len() > s.len() {
        return None;
    }
    let mut i = from.min(s.len() - wanted.len());
    loop {
        if s[i..i + wanted.len()] == *wanted {
            return Some(i);
        }
        if i == 0 {
            return None;
        }
        i -= 1;
    }
}

/// log4j's `JsonUtils.quoteAsString` (org/apache/logging/log4j/core/util/JsonUtils.java), which upstream quotes
/// with: a quote and a backslash escaped, the control characters as `\b \t \n \f \r` or a six-character escape of
/// their code in upper-case hex.
pub fn quote(input: &str) -> String {
    let mut out = String::with_capacity(input.len() + 8);
    for c in input.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\u{8}' => out.push_str("\\b"),
            '\t' => out.push_str("\\t"),
            '\n' => out.push_str("\\n"),
            '\u{c}' => out.push_str("\\f"),
            '\r' => out.push_str("\\r"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04X}", c as u32)),
            c => out.push(c),
        }
    }
    out
}

/// A webhook's address, as far as a POST needs it.
struct Target {
    tls: bool,
    host: String,
    port: u16,
    /// The path and query.
    path: String,
}

impl Target {
    /// The error as the JVM's `URI.toURL` prints its own.
    fn of(url: &str) -> Result<Target, String> {
        let Some((scheme, rest)) = url.split_once("://") else {
            return Err("java.lang.IllegalArgumentException: URI is not absolute".to_string());
        };
        let tls = match scheme.to_ascii_lowercase().as_str() {
            "https" => true,
            "http" => false,
            other => return Err(format!("java.net.MalformedURLException: unknown protocol: {other}")),
        };
        let rest = rest.split('#').next().unwrap_or_default();
        let (authority, path) = match rest.find(['/', '?']) {
            Some(at) if rest.as_bytes()[at] == b'?' => (&rest[..at], format!("/{}", &rest[at..])),
            Some(at) => (&rest[..at], rest[at..].to_string()),
            None => (rest, "/".to_string()),
        };
        let authority = authority.rsplit_once('@').map_or(authority, |(_, a)| a);
        let (host, port) = match authority.strip_prefix('[') {
            Some(v6) => match v6.split_once(']') {
                Some((host, after)) => (host, after.strip_prefix(':')),
                None => return Err(format!("java.net.URISyntaxException: Malformed IPv6 address: {url}")),
            },
            None => match authority.rsplit_once(':') {
                Some((host, port)) => (host, Some(port)),
                None => (authority, None),
            },
        };
        if host.is_empty() {
            return Err(format!("java.net.UnknownHostException: {url}"));
        }
        let port = match port {
            None | Some("") => {
                if tls {
                    443
                } else {
                    80
                }
            }
            Some(p) => p.parse::<u16>().map_err(|_| format!("java.net.MalformedURLException: invalid port: {p}"))?,
        };
        Ok(Target { tls, host: host.to_string(), port, path })
    }

    fn post(&self, body: &[u8]) -> io::Result<()> {
        let tcp = self.connect()?;
        tcp.set_read_timeout(Some(TIMEOUT))?;
        tcp.set_write_timeout(Some(TIMEOUT))?;
        let default = if self.tls { 443 } else { 80 };
        let host = if self.host.contains(':') { format!("[{}]", self.host) } else { self.host.clone() };
        let host = if self.port == default { host } else { format!("{host}:{}", self.port) };
        let mut request = format!(
            "POST {} HTTP/1.1\r\nHost: {host}\r\nUser-Agent: openrsc\r\nContent-Type: application/json; \
             charset=UTF-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
            self.path,
            body.len()
        )
        .into_bytes();
        request.extend_from_slice(body);
        if !self.tls {
            return exchange(tcp, &request);
        }
        let config = tls_config().map_err(io::Error::other)?;
        let name = rustls::pki_types::ServerName::try_from(self.host.clone()).map_err(io::Error::other)?;
        let connection = rustls::ClientConnection::new(config, name).map_err(io::Error::other)?;
        exchange(rustls::StreamOwned::new(connection, tcp), &request)
    }

    fn connect(&self) -> io::Result<TcpStream> {
        let mut last = io::Error::new(io::ErrorKind::NotFound, format!("java.net.UnknownHostException: {}", self.host));
        for at in (self.host.as_str(), self.port).to_socket_addrs()? {
            match TcpStream::connect_timeout(&at, TIMEOUT) {
                Ok(s) => return Ok(s),
                Err(e) => last = e,
            }
        }
        Err(last)
    }
}

/// The request written, and the answer's status line read (`getResponseCode`).
fn exchange(mut stream: impl Read + Write, request: &[u8]) -> io::Result<()> {
    stream.write_all(request)?;
    stream.flush()?;
    let mut line = Vec::new();
    let mut byte = [0u8; 1];
    while !line.ends_with(b"\r\n") && line.len() < 8192 {
        if stream.read(&mut byte)? == 0 {
            break;
        }
        line.push(byte[0]);
    }
    if !line.starts_with(b"HTTP/") {
        return Err(io::Error::new(io::ErrorKind::InvalidData, "Invalid Http response"));
    }
    Ok(())
}

/// The system's trusted certificates, read once; the website's outbound HTTPS shares them.
pub fn tls_config() -> Result<Arc<rustls::ClientConfig>, String> {
    static CONFIG: OnceLock<Result<Arc<rustls::ClientConfig>, String>> = OnceLock::new();
    CONFIG
        .get_or_init(|| {
            let found = rustls_native_certs::load_native_certs();
            let mut roots = rustls::RootCertStore::empty();
            let (added, _) = roots.add_parsable_certificates(found.certs);
            if added == 0 {
                let why: Vec<String> = found.errors.iter().map(ToString::to_string).collect();
                return Err(format!("no trusted certificates: {}", why.join("; ")));
            }
            // The ring provider fastrsc-net's TLS uses.
            #[allow(deprecated)]
            let provider = Arc::new(rustls::crypto::ring::default_provider());
            let config = rustls::ClientConfig::builder_with_provider(provider)
                .with_safe_default_protocol_versions()
                .map_err(|e| e.to_string())?
                .with_root_certificates(roots)
                .with_no_client_auth();
            Ok(Arc::new(config))
        })
        .clone()
}
