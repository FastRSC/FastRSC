//! `Seed`: the bench's accounts, made before the servers boot, into the deployment's Postgres as the importer writes
//! them (PgCharacterStore's inserts): each account with its free session and its character in its realm, holding the
//! kit's rows, logged in once already (so no appearance screen and no tutorial), last seen from 127.0.0.1.

use crate::error::Res;
use fastrsc_backbone::database::{Config, Database};
use fastrsc_backbone::sql::{Conn, P, Target};
use fastrsc_backbone::store::CacheKeys;
use fastrsc_backbone::store::pg_character_store;
use fastrsc_server::persist::character_row::CharacterRow;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

/// One realm's accounts.
pub struct Accounts {
    pub realm: String,
    pub rows: Vec<CharacterRow>,
}

/// pgjdbc's default `ApplicationName` (`DriverInfo.DRIVER_NAME`), which every connection `DriverManager.getConnection`
/// makes carries: the persistence bench tells its own sessions from the server's by it.
pub const JDBC_APPLICATION_NAME: &str = "PostgreSQL JDBC Driver";

/// `DriverManager.getConnection(url, user)`: a connection of its own on a `jdbc:postgresql://host:port/db` URL, in
/// auto-commit, named as the driver names its own.
pub fn connect(url: &str, user: &str) -> Res<Conn> {
    let config = Config::of_url(url, user, None, "")?;
    let (host, port) = config.host.rsplit_once(':').unwrap_or((&config.host, "5432"));
    let target = Target {
        host: host.to_string(),
        port: port.parse()?,
        database: config.database.clone(),
        user: user.to_string(),
        password: None,
        application_name: JDBC_APPLICATION_NAME.to_string(),
        connect_timeout: Duration::from_secs(10),
        socket_timeout: Duration::ZERO,
    };
    let mut c = Conn::connect(&target)?;
    c.set_auto_commit(true)?;
    Ok(c)
}

pub fn postgres(url: &str, user: &str, realms: &[Accounts], threads: usize) -> Res<()> {
    let mut realm_ids: Vec<i16> = Vec::new();
    {
        let mut c = connect(url, user)?;
        for a in realms {
            c.update("INSERT INTO realms (name) VALUES (?) ON CONFLICT DO NOTHING", &[P::str(&a.realm)])?;
            realm_ids.push(pg_character_store::realm_id(&mut c, &a.realm)?);
        }
    }
    let mut jobs: Vec<(i16, &[CharacterRow])> = Vec::new();
    for (a, &realm) in realms.iter().zip(&realm_ids) {
        for chunk in a.rows.chunks(250) {
            jobs.push((realm, chunk));
        }
    }
    let db = Database::open(Config::of_url(url, user, None, "bench seed")?)?;
    let keys = CacheKeys::new(db.clone());
    let next = AtomicUsize::new(0);
    let failed: Mutex<Option<crate::error::Error>> = Mutex::new(None);
    std::thread::scope(|s| {
        for _ in 0..threads.max(1) {
            s.spawn(|| {
                loop {
                    let i = next.fetch_add(1, Ordering::SeqCst);
                    let Some(&(realm, rows)) = jobs.get(i) else {
                        return;
                    };
                    let done = (|| -> Res<()> {
                        let mut c = connect(url, user)?;
                        c.set_auto_commit(false)?;
                        for row in rows {
                            insert(&mut c, realm, row, &keys)?;
                        }
                        c.commit()?;
                        Ok(())
                    })();
                    if let Err(e) = done {
                        failed.lock().expect("failed").get_or_insert(e);
                        return;
                    }
                }
            });
        }
    });
    db.close();
    match failed.into_inner().expect("failed") {
        Some(e) => Err(e),
        None => Ok(()),
    }
}

fn insert(c: &mut Conn, realm: i16, row: &CharacterRow, keys: &CacheKeys) -> Res<()> {
    let hash = fastrsc_prelogin::usernames::username_to_hash(&row.username);
    let account =
        pg_character_store::insert_account(c, &row.username, hash, &row.password, row.group_id, 0, "127.0.0.1")?;
    pg_character_store::insert_character(c, account, realm, row, true, keys)?;
    Ok(())
}
