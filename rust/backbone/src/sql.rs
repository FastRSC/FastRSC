//! One connection to Postgres as the store's code uses a JDBC one: statements in the Java strings' own text, their
//! parameters bound with the types pgjdbc declares for each setter, a transaction opened by the first statement
//! after a commit, and batches.
//!
//! The connection is tokio-postgres's, driven by a current-thread runtime of its own on whichever thread calls it:
//! every call here blocks, as every JDBC call does.

use fastrsc_server::persist::StoreError;
use futures_util::future::try_join_all;
use std::collections::HashMap;
use std::error::Error;
use std::time::Duration;
use tokio_postgres::types::private::BytesMut;
use tokio_postgres::types::{FromSql, IsNull, ToSql, Type, to_sql_checked};
use tokio_postgres::{Client, NoTls, Row, Statement};

/// A `SQLException`: its SQL state, none when the connection itself failed, and its message. `pool_timeout` marks
/// `Database.PoolTimeout`: every pooled connection in use for the whole wait, the server answering.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SqlError {
    pub state: Option<String>,
    pub message: String,
    pub pool_timeout: bool,
}

impl SqlError {
    pub fn new(state: Option<&str>, message: impl Into<String>) -> SqlError {
        SqlError { state: state.map(str::to_string), message: message.into(), pool_timeout: false }
    }

    /// 40001 serialization failure, 40P01 deadlock detected.
    pub fn retryable(&self) -> bool {
        matches!(self.state.as_deref(), Some("40001" | "40P01"))
    }

    /// `Database.connectionLost`: the connection failing rather than the statement: SQL state class 08, or no
    /// state; never a pool timeout.
    pub fn connection_lost(&self) -> bool {
        !self.pool_timeout && self.state.as_deref().is_none_or(|s| s.starts_with("08"))
    }
}

impl From<tokio_postgres::Error> for SqlError {
    fn from(e: tokio_postgres::Error) -> SqlError {
        match e.as_db_error() {
            Some(db) => SqlError::new(Some(db.code().code()), format!("ERROR: {}", db.message())),
            None => SqlError::new(None, e.to_string()),
        }
    }
}

/// `Database.DatabaseException`: a database call that failed.
impl From<SqlError> for StoreError {
    fn from(e: SqlError) -> StoreError {
        StoreError::Sql { state: e.state, message: e.message }
    }
}

/// What work on a connection fails with: the driver's `SQLException`, which a transaction may run again after, or
/// anything else thrown, which it never does.
#[derive(Clone, Debug)]
pub enum Failure {
    Sql(SqlError),
    Thrown(StoreError),
}

impl From<SqlError> for Failure {
    fn from(e: SqlError) -> Failure {
        Failure::Sql(e)
    }
}

impl From<StoreError> for Failure {
    fn from(e: StoreError) -> Failure {
        Failure::Thrown(e)
    }
}

impl From<Failure> for StoreError {
    fn from(e: Failure) -> StoreError {
        match e {
            Failure::Sql(e) => e.into(),
            Failure::Thrown(e) => e,
        }
    }
}

/// A statement's parameter, as the JDBC setter that binds it: its variant is the type pgjdbc declares for it.
#[derive(Clone, Debug, PartialEq)]
pub enum P {
    Bool(bool),
    Short(i16),
    Int(i32),
    Long(i64),
    Double(f64),
    /// `setString`; none is `setNull` of a varchar.
    Str(Option<String>),
    /// `setBytes`.
    Bytes(Option<Vec<u8>>),
    /// `setNull(i, Types.INTEGER)`.
    NullInt,
    /// `setNull(i, Types.ARRAY)`, which declares no type: the statement's own cast or column gives it.
    NullArray,
    Shorts(Vec<i16>),
    Ints(Vec<i32>),
    Longs(Vec<i64>),
    Bools(Vec<bool>),
    Texts(Vec<String>),
    /// `createArrayOf("bigint", …)` and `("text", …)` of arrays that hold nulls.
    LongsOrNull(Vec<Option<i64>>),
    TextsOrNull(Vec<Option<String>>),
    /// `setNull(i, Types.BIGINT)`.
    NullLong,
    /// `setNull(i, Types.BOOLEAN)`.
    NullBool,
    /// `setNull(i, Types.SMALLINT)`.
    NullShort,
    /// `setTimestamp` of epoch milliseconds, which declares no type.
    TimestampMs(i64),
}

impl P {
    pub fn str(s: &str) -> P {
        P::Str(Some(s.to_string()))
    }

    pub fn int_or_null(v: Option<i32>) -> P {
        v.map_or(P::NullInt, P::Int)
    }

    /// The type pgjdbc declares for the setter.
    fn declared(&self) -> Type {
        match self {
            P::Bool(_) | P::NullBool => Type::BOOL,
            P::Short(_) | P::NullShort => Type::INT2,
            P::Int(_) | P::NullInt => Type::INT4,
            P::Long(_) | P::NullLong => Type::INT8,
            P::Double(_) => Type::FLOAT8,
            P::Str(_) => Type::VARCHAR,
            P::Bytes(_) => Type::BYTEA,
            P::NullArray | P::TimestampMs(_) => Type::UNKNOWN,
            P::Shorts(_) => Type::INT2_ARRAY,
            P::Ints(_) => Type::INT4_ARRAY,
            P::Longs(_) | P::LongsOrNull(_) => Type::INT8_ARRAY,
            P::Bools(_) => Type::BOOL_ARRAY,
            P::Texts(_) | P::TextsOrNull(_) => Type::TEXT_ARRAY,
        }
    }
}

type Encoded = Result<IsNull, Box<dyn Error + Sync + Send>>;

fn integer(v: i64, ty: &Type, out: &mut BytesMut) -> Encoded {
    match *ty {
        Type::INT2 => i16::try_from(v)?.to_sql(ty, out),
        Type::INT4 => i32::try_from(v)?.to_sql(ty, out),
        Type::INT8 => v.to_sql(ty, out),
        _ => Err(format!("an integer bound to a parameter of type {ty}").into()),
    }
}

impl ToSql for P {
    fn to_sql(&self, ty: &Type, out: &mut BytesMut) -> Encoded {
        match self {
            P::Bool(b) => b.to_sql(ty, out),
            P::Short(v) => integer(i64::from(*v), ty, out),
            P::Int(v) => integer(i64::from(*v), ty, out),
            P::Long(v) => integer(*v, ty, out),
            P::Double(v) => v.to_sql(ty, out),
            P::Str(None) | P::Bytes(None) | P::NullInt | P::NullArray | P::NullLong | P::NullBool | P::NullShort => {
                Ok(IsNull::Yes)
            }
            P::LongsOrNull(v) => v.to_sql(ty, out),
            P::TextsOrNull(v) => v.to_sql(ty, out),
            P::Str(Some(s)) => s.as_str().to_sql(ty, out),
            P::Bytes(Some(b)) => b.as_slice().to_sql(ty, out),
            P::Shorts(v) => v.to_sql(ty, out),
            P::Ints(v) => v.to_sql(ty, out),
            P::Longs(v) => v.to_sql(ty, out),
            P::Bools(v) => v.to_sql(ty, out),
            P::Texts(v) => v.to_sql(ty, out),
            P::TimestampMs(ms) => {
                if *ty != Type::TIMESTAMPTZ {
                    return Err(format!("a timestamp bound to a parameter of type {ty}").into());
                }
                // Microseconds from 2000-01-01, the type's own epoch.
                ((ms - 946_684_800_000) * 1_000).to_sql(&Type::INT8, out)
            }
        }
    }

    fn accepts(_ty: &Type) -> bool {
        true
    }

    to_sql_checked!();
}

/// `sql` as pgjdbc sends it: each `?` outside a quoted literal numbered `$1`, `$2`, … in order.
pub fn native(sql: &str) -> String {
    let mut out = String::with_capacity(sql.len() + 16);
    let mut n = 0;
    let mut quote: Option<char> = None;
    for ch in sql.chars() {
        match quote {
            Some(q) => {
                if ch == q {
                    quote = None;
                }
                out.push(ch);
            }
            None if ch == '\'' || ch == '"' => {
                quote = Some(ch);
                out.push(ch);
            }
            None if ch == '?' => {
                n += 1;
                out.push('$');
                out.push_str(&n.to_string());
            }
            None => out.push(ch),
        }
    }
    out
}

/// Where a connection goes and how it behaves.
#[derive(Clone, Debug)]
pub struct Target {
    pub host: String,
    pub port: u16,
    pub database: String,
    pub user: String,
    pub password: Option<String>,
    pub application_name: String,
    pub connect_timeout: Duration,
    /// How long a statement's reply is waited for before the connection is given up; zero waits for ever.
    pub socket_timeout: Duration,
}

/// A `PGNotification`: the channel a `NOTIFY` rang and its payload.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Notification {
    pub channel: String,
    pub payload: String,
}

/// What the connection's task has heard and not yet handed on, and the wait for more.
#[derive(Default)]
struct Heard {
    got: Vec<Notification>,
    waiting: Option<std::task::Waker>,
    ended: bool,
}

/// One connection, auto-commit off unless set.
pub struct Conn {
    rt: tokio::runtime::Runtime,
    client: Client,
    heard: std::sync::Arc<std::sync::Mutex<Heard>>,
    statements: HashMap<(String, Vec<Type>), Statement>,
    auto_commit: bool,
    in_tx: bool,
    /// `setReadOnly`: each transaction opened read-only, as pgjdbc's `readOnlyMode=transaction` opens it.
    read_only: bool,
    socket_timeout: Duration,
    broken: bool,
}

/// A statement's rows read a fetch at a time (`setFetchSize`): its portal, open until its transaction ends, and
/// whether the server said it has no rows left.
pub struct Fetch {
    portal: tokio_postgres::Portal,
    done: bool,
}

impl Fetch {
    /// Whether the last fetch read the statement's last row: no further fetch is sent.
    pub fn done(&self) -> bool {
        self.done
    }
}

impl Conn {
    pub fn connect(target: &Target) -> Result<Conn, SqlError> {
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .map_err(|e| SqlError::new(None, format!("no runtime for a connection: {e}")))?;
        let mut config = tokio_postgres::Config::new();
        config
            .host(&target.host)
            .port(target.port)
            .dbname(&target.database)
            .user(&target.user)
            .application_name(&target.application_name)
            .connect_timeout(target.connect_timeout.max(Duration::from_secs(1)))
            .keepalives(true);
        if let Some(password) = &target.password {
            config.password(password);
        }
        let heard = std::sync::Arc::new(std::sync::Mutex::new(Heard::default()));
        let told = heard.clone();
        let client = rt.block_on(async {
            let (client, mut connection) = config.connect(NoTls).await?;
            tokio::spawn(async move {
                // A failure of the connection reaches the statement waiting on it.
                while let Some(Ok(m)) = std::future::poll_fn(|cx| connection.poll_message(cx)).await {
                    if let tokio_postgres::AsyncMessage::Notification(n) = m {
                        let mut h = told.lock().unwrap_or_else(|e| e.into_inner());
                        h.got.push(Notification { channel: n.channel().to_string(), payload: n.payload().to_string() });
                        if let Some(w) = h.waiting.take() {
                            w.wake();
                        }
                    }
                }
                let mut h = told.lock().unwrap_or_else(|e| e.into_inner());
                h.ended = true;
                if let Some(w) = h.waiting.take() {
                    w.wake();
                }
            });
            Ok::<Client, tokio_postgres::Error>(client)
        })?;
        Ok(Conn {
            rt,
            client,
            heard,
            statements: HashMap::new(),
            auto_commit: false,
            in_tx: false,
            read_only: false,
            socket_timeout: target.socket_timeout,
            broken: false,
        })
    }

    pub fn is_closed(&self) -> bool {
        self.broken || self.client.is_closed()
    }

    /// `Connection.isValid`: whether the server answers an empty query within `seconds`.
    pub fn is_valid(&mut self, seconds: u64) -> bool {
        let client = &self.client;
        let answered = self
            .rt
            .block_on(async { tokio::time::timeout(Duration::from_secs(seconds), client.simple_query("")).await });
        matches!(answered, Ok(Ok(_)))
    }

    /// The network timeout lifted (zero) or set, as `setNetworkTimeout`; what it was.
    pub fn set_socket_timeout(&mut self, timeout: Duration) -> Duration {
        std::mem::replace(&mut self.socket_timeout, timeout)
    }

    /// `PGConnection.getNotifications(timeout)`: the notifications of the channels this connection `LISTEN`s on
    /// heard since the last call, waiting up to `wait` for one where none was; none past it. Fails once the
    /// connection is lost.
    pub fn notifications(&mut self, wait: Duration) -> Result<Vec<Notification>, SqlError> {
        let heard = self.heard.clone();
        let lost = || SqlError::new(Some("08006"), "the connection is lost");
        let ready = std::future::poll_fn(|cx| {
            let mut h = heard.lock().unwrap_or_else(|e| e.into_inner());
            if !h.got.is_empty() || h.ended {
                return std::task::Poll::Ready(());
            }
            h.waiting = Some(cx.waker().clone());
            std::task::Poll::Pending
        });
        let _ = self.rt.block_on(async { tokio::time::timeout(wait, ready).await });
        let mut h = self.heard.lock().unwrap_or_else(|e| e.into_inner());
        if h.got.is_empty() && h.ended {
            return Err(lost());
        }
        Ok(std::mem::take(&mut h.got))
    }

    /// `setAutoCommit`: turned on inside a transaction, it commits it.
    pub fn set_auto_commit(&mut self, on: bool) -> Result<(), SqlError> {
        if on && self.in_tx {
            self.commit()?;
        }
        self.auto_commit = on;
        Ok(())
    }

    fn prepared(&mut self, sql: &str, types: Vec<Type>) -> Result<Statement, SqlError> {
        let key = (sql.to_string(), types);
        if let Some(s) = self.statements.get(&key) {
            return Ok(s.clone());
        }
        let text = native(sql);
        let types = key.1.clone();
        let statement = block(&self.rt, self.socket_timeout, &mut self.broken, async {
            self.client.prepare_typed(&text, &types).await
        })?;
        self.statements.insert(key, statement.clone());
        Ok(statement)
    }

    /// `setReadOnly`: refused inside a transaction, as pgjdbc refuses it.
    pub fn set_read_only(&mut self, on: bool) -> Result<(), SqlError> {
        if self.in_tx {
            return Err(SqlError::new(
                Some("25001"),
                "Cannot change transaction read-only property in the middle of a transaction.",
            ));
        }
        self.read_only = on;
        Ok(())
    }

    /// Whether a transaction is open: a statement was sent since the last commit or rollback.
    pub fn in_transaction(&self) -> bool {
        self.in_tx
    }

    /// The transaction pgjdbc opens before the first statement since the last commit: `BEGIN READ ONLY` while the
    /// connection is read-only.
    fn begin(&mut self) -> Result<(), SqlError> {
        if !self.auto_commit && !self.in_tx {
            let begin = self.prepared(if self.read_only { "BEGIN READ ONLY" } else { "BEGIN" }, Vec::new())?;
            block(&self.rt, self.socket_timeout, &mut self.broken, async { self.client.execute(&begin, &[]).await })?;
            self.in_tx = true;
        }
        Ok(())
    }

    pub fn commit(&mut self) -> Result<(), SqlError> {
        if self.in_tx {
            self.in_tx = false;
            let commit = self.prepared("COMMIT", Vec::new())?;
            block(&self.rt, self.socket_timeout, &mut self.broken, async { self.client.execute(&commit, &[]).await })?;
        }
        Ok(())
    }

    pub fn rollback(&mut self) -> Result<(), SqlError> {
        if self.in_tx {
            self.in_tx = false;
            let rollback = self.prepared("ROLLBACK", Vec::new())?;
            block(&self.rt, self.socket_timeout, &mut self.broken, async {
                self.client.execute(&rollback, &[]).await
            })?;
        }
        Ok(())
    }

    /// `executeQuery`: the statement's rows.
    pub fn query(&mut self, sql: &str, params: &[P]) -> Result<Vec<Row>, SqlError> {
        self.begin()?;
        let statement = self.prepared(sql, params.iter().map(P::declared).collect())?;
        let refs: Vec<&(dyn ToSql + Sync)> = params.iter().map(|p| p as &(dyn ToSql + Sync)).collect();
        block(&self.rt, self.socket_timeout, &mut self.broken, async { self.client.query(&statement, &refs).await })
    }

    /// `executeQuery` with `setFetchSize(fetch)` inside a transaction: the statement bound as a portal and its first
    /// `fetch` rows read (`Execute` with that limit), the portal left open for [`Conn::fetch`].
    pub fn query_fetch(&mut self, sql: &str, params: &[P], fetch: i32) -> Result<(Fetch, Vec<Row>), SqlError> {
        if self.auto_commit {
            return Err(SqlError::new(None, "a fetch runs inside a transaction"));
        }
        self.begin()?;
        let statement = self.prepared(sql, params.iter().map(P::declared).collect())?;
        let refs: Vec<&(dyn ToSql + Sync)> = params.iter().map(|p| p as &(dyn ToSql + Sync)).collect();
        let portal = block(&self.rt, self.socket_timeout, &mut self.broken, async {
            self.client.bind_raw(&statement, refs.iter().copied()).await
        })?;
        let mut f = Fetch { portal, done: false };
        let rows = self.fetch(&mut f, fetch)?;
        Ok((f, rows))
    }

    /// The portal's next `fetch` rows, as the driver fetches them when its result set has read the last ones: none
    /// once it is done. A fetch of fewer rows than asked read the last.
    pub fn fetch(&mut self, f: &mut Fetch, fetch: i32) -> Result<Vec<Row>, SqlError> {
        if f.done {
            return Ok(Vec::new());
        }
        let portal = &f.portal;
        let rows = block(&self.rt, self.socket_timeout, &mut self.broken, async {
            self.client.query_portal(portal, fetch).await
        })?;
        f.done = fetch <= 0 || rows.len() < fetch as usize;
        Ok(rows)
    }

    /// `executeUpdate`: how many rows the statement wrote.
    pub fn update(&mut self, sql: &str, params: &[P]) -> Result<u64, SqlError> {
        self.begin()?;
        let statement = self.prepared(sql, params.iter().map(P::declared).collect())?;
        let refs: Vec<&(dyn ToSql + Sync)> = params.iter().map(|p| p as &(dyn ToSql + Sync)).collect();
        block(&self.rt, self.socket_timeout, &mut self.broken, async { self.client.execute(&statement, &refs).await })
    }

    /// `Statement.execute` of a text with any number of statements and no parameters: a migration's script. pgjdbc
    /// splits the text and sends each statement by the extended protocol; here it goes whole, by the simple one,
    /// inside the same transaction.
    pub fn script(&mut self, sql: &str) -> Result<(), SqlError> {
        self.begin()?;
        block(&self.rt, self.socket_timeout, &mut self.broken, async { self.client.batch_execute(sql).await })
    }

    /// `addBatch` for each of `rows`, then `executeBatch`, of a statement pgjdbc does not rewrite: one execution a
    /// row, sent together and answered in order; each row's count. Inside a transaction only, where a row that
    /// fails fails the rest, as the driver's one batch does.
    pub fn batch(&mut self, sql: &str, rows: &[Vec<P>]) -> Result<Vec<u64>, SqlError> {
        if self.auto_commit {
            return Err(SqlError::new(None, "a batch runs inside a transaction"));
        }
        self.begin()?;
        let mut statements = Vec::with_capacity(rows.len());
        for row in rows {
            statements.push(self.prepared(sql, row.iter().map(P::declared).collect())?);
        }
        let refs: Vec<Vec<&(dyn ToSql + Sync)>> =
            rows.iter().map(|row| row.iter().map(|p| p as &(dyn ToSql + Sync)).collect()).collect();
        block(&self.rt, self.socket_timeout, &mut self.broken, async {
            try_join_all(statements.iter().zip(&refs).map(|(s, r)| self.client.execute(s, r))).await
        })
    }

    /// `addBatch` for each of `rows`, then `executeBatch`, of an `INSERT … VALUES (…)` the driver's
    /// `reWriteBatchedInserts` rewrites: the rows go as multi-row inserts, each of a power of two of them, the
    /// largest first, the row's `(…)` repeated with the parameters numbered on. An insert takes at most
    /// [`REWRITE_ROWS`] rows, and [`REWRITE_PARAMETERS`] parameters, as pgjdbc's does: one of more could not be sent.
    pub fn insert_batch(&mut self, sql: &str, rows: &[Vec<P>]) -> Result<(), SqlError> {
        if rows.is_empty() {
            return Ok(());
        }
        self.begin()?;
        let per_row = rows[0].len();
        let most = REWRITE_ROWS.min(REWRITE_PARAMETERS / per_row.max(1)).max(1);
        let mut done = 0;
        while done < rows.len() {
            let left = (rows.len() - done).min(most);
            let take = 1usize << (usize::BITS - 1 - left.leading_zeros());
            let chunk = &rows[done..done + take];
            done += take;
            let text = rewritten(sql, per_row, take)?;
            let params: Vec<&P> = chunk.iter().flatten().collect();
            let types: Vec<Type> = params.iter().map(|p| p.declared()).collect();
            let statement = {
                let key = (text.clone(), types.clone());
                match self.statements.get(&key) {
                    Some(s) => s.clone(),
                    None => {
                        let s = block(&self.rt, self.socket_timeout, &mut self.broken, async {
                            self.client.prepare_typed(&text, &types).await
                        })?;
                        self.statements.insert(key, s.clone());
                        s
                    }
                }
            };
            let refs: Vec<&(dyn ToSql + Sync)> = params.iter().map(|p| *p as &(dyn ToSql + Sync)).collect();
            block(&self.rt, self.socket_timeout, &mut self.broken, async {
                self.client.execute(&statement, &refs).await
            })?;
        }
        Ok(())
    }
}

/// Waits for `future` on the connection's runtime, no longer than the socket timeout when there is one.
fn block<T>(
    rt: &tokio::runtime::Runtime,
    timeout: Duration,
    broken: &mut bool,
    future: impl Future<Output = Result<T, tokio_postgres::Error>>,
) -> Result<T, SqlError> {
    let out = rt.block_on(async {
        if timeout.is_zero() { Ok(future.await) } else { tokio::time::timeout(timeout, future).await }
    });
    match out {
        Ok(r) => r.map_err(SqlError::from),
        Err(_) => {
            // The reply may still come: the connection's state is unknown from here on.
            *broken = true;
            Err(SqlError::new(Some("08006"), "the server did not answer within the socket timeout"))
        }
    }
}

/// The most rows, and parameters, one rewritten insert of [`Conn::insert_batch`] takes.
pub const REWRITE_ROWS: usize = 128;
pub const REWRITE_PARAMETERS: usize = 32_767;

/// An insert of one row of `per_row` parameters as pgjdbc rewrites a batch of `rows` of them: after the first
/// `VALUES (…)` each further row's `,(…)`, the row's own text with its parameters numbered on, then whatever
/// follows the values.
fn rewritten(sql: &str, per_row: usize, rows: usize) -> Result<String, SqlError> {
    let text = native(sql);
    if rows == 1 {
        return Ok(text);
    }
    let bad = || SqlError::new(None, format!("not an INSERT … VALUES (…) to rewrite: {sql}"));
    let values = text.find(" VALUES (").ok_or_else(bad)?;
    let open = values + " VALUES ".len();
    let mut depth = 0;
    let mut close = None;
    for (i, ch) in text[open..].char_indices() {
        match ch {
            '(' => depth += 1,
            ')' => {
                depth -= 1;
                if depth == 0 {
                    close = Some(open + i + 1);
                    break;
                }
            }
            _ => {}
        }
    }
    let close = close.ok_or_else(bad)?;
    let mut out = String::from(&text[..close]);
    // The row's text again for each further row, its parameters numbered on.
    let row = &text[open..close];
    for r in 1..rows {
        out.push(',');
        let mut rest = row;
        while let Some(at) = rest.find('$') {
            let digits = rest[at + 1..].bytes().take_while(u8::is_ascii_digit).count();
            out.push_str(&rest[..=at]);
            match rest[at + 1..at + 1 + digits].parse::<usize>() {
                Ok(k) => out.push_str(&(k + r * per_row).to_string()),
                Err(_) => out.push_str(&rest[at + 1..at + 1 + digits]),
            }
            rest = &rest[at + 1 + digits..];
        }
        out.push_str(rest);
    }
    out.push_str(&text[close..]);
    Ok(out)
}

/// A `numeric` read as a long, as `ResultSet.getLong` reads one: its integer part.
struct Numeric(i64);

impl<'a> FromSql<'a> for Numeric {
    fn from_sql(_ty: &Type, raw: &'a [u8]) -> Result<Numeric, Box<dyn Error + Sync + Send>> {
        if raw.len() < 8 {
            return Err("a numeric shorter than its header".into());
        }
        let short = |at: usize| i16::from_be_bytes([raw[at], raw[at + 1]]);
        let (digits, weight, sign) = (short(0), short(2), short(4));
        let mut value: i64 = 0;
        for place in 0..=weight.max(-1) {
            let digit = if place < digits { i64::from(short(8 + 2 * place as usize)) } else { 0 };
            value = value.checked_mul(10_000).and_then(|v| v.checked_add(digit)).ok_or("a numeric beyond a long")?;
        }
        Ok(Numeric(if sign == 0x4000 { -value } else { value }))
    }

    fn accepts(ty: &Type) -> bool {
        *ty == Type::NUMERIC
    }
}

/// A column of an enum type read as `getString` reads one: its label, which its binary form is.
struct Label(String);

impl<'a> FromSql<'a> for Label {
    fn from_sql(_ty: &Type, raw: &'a [u8]) -> Result<Label, Box<dyn Error + Sync + Send>> {
        Ok(Label(std::str::from_utf8(raw)?.to_string()))
    }

    fn accepts(ty: &Type) -> bool {
        matches!(ty.kind(), tokio_postgres::types::Kind::Enum(_)) || <&str as FromSql>::accepts(ty)
    }
}

/// A `uuid` read as `getString` reads one: lower case, hyphenated.
struct UuidText(String);

impl<'a> FromSql<'a> for UuidText {
    fn from_sql(_ty: &Type, raw: &'a [u8]) -> Result<UuidText, Box<dyn Error + Sync + Send>> {
        if raw.len() != 16 {
            return Err("a uuid of other than 16 bytes".into());
        }
        let hex: String = raw.iter().map(|b| format!("{b:02x}")).collect();
        Ok(UuidText(format!("{}-{}-{}-{}-{}", &hex[..8], &hex[8..12], &hex[12..16], &hex[16..20], &hex[20..])))
    }

    fn accepts(ty: &Type) -> bool {
        *ty == Type::UUID
    }
}

/// A `numeric` as a double (`getDouble`), its fraction kept.
struct NumericDouble(f64);

impl<'a> FromSql<'a> for NumericDouble {
    fn from_sql(_ty: &Type, raw: &'a [u8]) -> Result<NumericDouble, Box<dyn Error + Sync + Send>> {
        if raw.len() < 8 {
            return Err("a numeric shorter than its header".into());
        }
        let short = |at: usize| i16::from_be_bytes([raw[at], raw[at + 1]]);
        let (digits, weight, sign) = (short(0), short(2), short(4));
        if sign == -16384 {
            return Ok(NumericDouble(f64::NAN));
        }
        // pgjdbc reads the numeric's text with Double.parseDouble: built the same way, its digits in base 10,000.
        let mut text = String::new();
        if sign == 0x4000 {
            text.push('-');
        }
        let mut whole = String::new();
        for place in 0..=weight.max(-1) {
            let digit = if place < digits { short(8 + 2 * place as usize) } else { 0 };
            whole.push_str(&format!("{digit:04}"));
        }
        let trimmed = whole.trim_start_matches('0');
        text.push_str(if trimmed.is_empty() { "0" } else { trimmed });
        text.push('.');
        let mut place = weight + 1;
        let mut fraction = String::new();
        while place < digits {
            if place >= 0 {
                fraction.push_str(&format!("{:04}", short(8 + 2 * place as usize)));
            } else {
                fraction.push_str("0000");
            }
            place += 1;
        }
        text.push_str(if fraction.is_empty() { "0" } else { &fraction });
        Ok(NumericDouble(text.parse()?))
    }

    fn accepts(ty: &Type) -> bool {
        *ty == Type::NUMERIC
    }
}

fn read<'a, T: FromSql<'a>>(row: &'a Row, column: usize) -> Result<T, SqlError> {
    row.try_get(column - 1).map_err(|e| SqlError::new(None, format!("column {column}: {e}")))
}

/// A result's columns read as `ResultSet`'s getters read them, by the column's 1-based number.
pub mod get {
    use super::{Label, Numeric, NumericDouble, SqlError, UuidText, read};
    use tokio_postgres::Row;
    use tokio_postgres::types::Type;

    /// `getLong`, and whether it was null (`wasNull`): none.
    pub fn opt_long(row: &Row, column: usize) -> Result<Option<i64>, SqlError> {
        let ty = row.columns()[column - 1].type_();
        Ok(match *ty {
            Type::INT2 => read::<Option<i16>>(row, column)?.map(i64::from),
            Type::INT4 => read::<Option<i32>>(row, column)?.map(i64::from),
            Type::INT8 => read::<Option<i64>>(row, column)?,
            Type::NUMERIC => read::<Option<Numeric>>(row, column)?.map(|n| n.0),
            Type::BOOL => read::<Option<bool>>(row, column)?.map(i64::from),
            _ => return Err(SqlError::new(None, format!("column {column} of type {ty} read as a number"))),
        })
    }

    /// `getTimestamp(…).toInstant().toEpochMilli()` of a `timestamptz`: none for a null.
    pub fn opt_timestamp_ms(row: &Row, column: usize) -> Result<Option<i64>, SqlError> {
        Ok(read::<Option<std::time::SystemTime>>(row, column)?.map(|t| match t.duration_since(std::time::UNIX_EPOCH) {
            Ok(d) => d.as_millis() as i64,
            Err(e) => -(e.duration().as_millis() as i64),
        }))
    }

    /// `getDouble`: 0 for a null.
    pub fn double(row: &Row, column: usize) -> Result<f64, SqlError> {
        let ty = row.columns()[column - 1].type_();
        Ok(match *ty {
            Type::FLOAT8 => read::<Option<f64>>(row, column)?,
            Type::FLOAT4 => read::<Option<f32>>(row, column)?.map(f64::from),
            Type::NUMERIC => read::<Option<NumericDouble>>(row, column)?.map(|n| n.0),
            _ => opt_long(row, column)?.map(|v| v as f64),
        }
        .unwrap_or(0.0))
    }

    /// `getLong`: 0 for a null.
    pub fn long(row: &Row, column: usize) -> Result<i64, SqlError> {
        Ok(opt_long(row, column)?.unwrap_or(0))
    }

    /// `getInt`: 0 for a null.
    pub fn int(row: &Row, column: usize) -> Result<i32, SqlError> {
        let v = long(row, column)?;
        i32::try_from(v).map_err(|_| SqlError::new(None, format!("column {column}: {v} is beyond an int")))
    }

    pub fn opt_int(row: &Row, column: usize) -> Result<Option<i32>, SqlError> {
        opt_long(row, column)?
            .map(|v| {
                i32::try_from(v).map_err(|_| SqlError::new(None, format!("column {column}: {v} is beyond an int")))
            })
            .transpose()
    }

    /// `getShort`: 0 for a null.
    pub fn short(row: &Row, column: usize) -> Result<i16, SqlError> {
        let v = long(row, column)?;
        i16::try_from(v).map_err(|_| SqlError::new(None, format!("column {column}: {v} is beyond a short")))
    }

    pub fn opt_bool(row: &Row, column: usize) -> Result<Option<bool>, SqlError> {
        read(row, column)
    }

    /// `getBoolean`: false for a null.
    pub fn bool(row: &Row, column: usize) -> Result<bool, SqlError> {
        Ok(opt_bool(row, column)?.unwrap_or(false))
    }

    /// `getString`.
    pub fn opt_string(row: &Row, column: usize) -> Result<Option<String>, SqlError> {
        read(row, column)
    }

    /// `getString` of a `uuid` column.
    pub fn opt_uuid(row: &Row, column: usize) -> Result<Option<String>, SqlError> {
        Ok(read::<Option<UuidText>>(row, column)?.map(|u| u.0))
    }

    /// `getString` of a column of an enum type, or of text: its label.
    pub fn opt_label(row: &Row, column: usize) -> Result<Option<String>, SqlError> {
        Ok(read::<Option<Label>>(row, column)?.map(|l| l.0))
    }

    /// `getString` of a column the schema keeps from null.
    pub fn string(row: &Row, column: usize) -> Result<String, SqlError> {
        opt_string(row, column)?.ok_or_else(|| SqlError::new(None, format!("column {column} is null")))
    }

    /// `getBytes`.
    pub fn bytes(row: &Row, column: usize) -> Result<Option<Vec<u8>>, SqlError> {
        read(row, column)
    }

    /// Whether the column is null (`getObject(…) == null`).
    pub fn is_null(row: &Row, column: usize) -> Result<bool, SqlError> {
        let ty = row.columns()[column - 1].type_();
        Ok(match *ty {
            Type::INT2 | Type::INT4 | Type::INT8 | Type::NUMERIC | Type::BOOL => opt_long(row, column)?.is_none(),
            Type::INT2_ARRAY | Type::INT4_ARRAY | Type::INT8_ARRAY => longs_or_null(row, column)?.is_none(),
            Type::BOOL_ARRAY => bools_or_null(row, column)?.is_none(),
            Type::TEXT_ARRAY | Type::VARCHAR_ARRAY => read::<Option<Vec<String>>>(row, column)?.is_none(),
            _ => opt_string(row, column)?.is_none(),
        })
    }

    /// An integer array of any width as longs; none for a null array.
    pub fn longs_or_null(row: &Row, column: usize) -> Result<Option<Vec<i64>>, SqlError> {
        let ty = row.columns()[column - 1].type_();
        Ok(match *ty {
            Type::INT2_ARRAY => read::<Option<Vec<i16>>>(row, column)?.map(|v| v.into_iter().map(i64::from).collect()),
            Type::INT4_ARRAY => read::<Option<Vec<i32>>>(row, column)?.map(|v| v.into_iter().map(i64::from).collect()),
            Type::INT8_ARRAY => read::<Option<Vec<i64>>>(row, column)?,
            _ => return Err(SqlError::new(None, format!("column {column} of type {ty} read as an integer array"))),
        })
    }

    /// `CharacterRows.longs`: empty for a null array.
    pub fn longs(row: &Row, column: usize) -> Result<Vec<i64>, SqlError> {
        Ok(longs_or_null(row, column)?.unwrap_or_default())
    }

    /// `CharacterRows.ints`: each element's `intValue`.
    pub fn ints(row: &Row, column: usize) -> Result<Vec<i32>, SqlError> {
        Ok(longs(row, column)?.into_iter().map(|v| v as i32).collect())
    }

    /// `CharacterRows.shorts`: each element's `shortValue`.
    pub fn shorts(row: &Row, column: usize) -> Result<Vec<i16>, SqlError> {
        Ok(longs(row, column)?.into_iter().map(|v| v as i16).collect())
    }

    pub fn bools_or_null(row: &Row, column: usize) -> Result<Option<Vec<bool>>, SqlError> {
        read(row, column)
    }

    pub fn bools(row: &Row, column: usize) -> Result<Vec<bool>, SqlError> {
        Ok(bools_or_null(row, column)?.unwrap_or_default())
    }

    /// `CharacterRows.strings`: empty for a null array; an element may be null.
    pub fn strings(row: &Row, column: usize) -> Result<Vec<Option<String>>, SqlError> {
        Ok(read::<Option<Vec<Option<String>>>>(row, column)?.unwrap_or_default())
    }
}
