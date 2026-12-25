//! `ServerConf`: an OpenRSC server's `conf/server` tree, where every definition, locs file and landscape this crate
//! loads is read from. A tree is accepted only if it has `defs/ItemDefs.json`.

use std::env;
use std::io;
use std::path::{Path, PathBuf};

use crate::error;

/// Where an ancestor of the working directory holds an OpenRSC checkout: beside it, or the bot's in the monorepo.
const CHECKOUTS: [&str; 2] = ["openrsc", "hbj/openrsc"];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ServerConf {
    root: PathBuf,
}

impl ServerConf {
    /// The tree at `root`, checked as a found one is.
    pub fn at(root: &Path) -> io::Result<ServerConf> {
        validated(root, "explicit path")
    }

    /// Finds the tree: `$OPENRSC_SERVER_CONF`, else the first `<ancestor>/openrsc/server/conf/server` above the
    /// working directory, or the bot's `<ancestor>/hbj/openrsc/server/conf/server`. Java's `-Dopenrsc.serverConfDir`
    /// is the environment variable here.
    pub fn resolve() -> io::Result<ServerConf> {
        if let Some(env) = setting("OPENRSC_SERVER_CONF") {
            return validated(Path::new(&env), "$OPENRSC_SERVER_CONF");
        }
        let dir = env::current_dir()?;
        for p in dir.ancestors() {
            for checkout in CHECKOUTS {
                let candidate = p.join(checkout).join("server/conf/server");
                if is_conf_root(&candidate) {
                    return Ok(ServerConf { root: normalize(&candidate) });
                }
            }
        }
        Err(error(format!(
            "Could not locate the OpenRSC server conf tree (looked for <ancestor>/openrsc/server/conf/server above {}). \
             Pass -Dopenrsc.serverConfDir=/path/to/openrsc/server/conf/server or set OPENRSC_SERVER_CONF.",
            dir.display()
        )))
    }

    /// Finds the client's `Client_Base/Cache` as [`resolve`](Self::resolve) finds the tree: `$OPENRSC_CLIENT_CACHE`,
    /// else the first `<ancestor>/openrsc/Client_Base/Cache` or `<ancestor>/hbj/openrsc/Client_Base/Cache`. Accepted
    /// only if it has `video/library.orsc`.
    pub fn client_cache() -> io::Result<PathBuf> {
        if let Some(env) = setting("OPENRSC_CLIENT_CACHE") {
            return validated_cache(Path::new(&env), "$OPENRSC_CLIENT_CACHE");
        }
        let dir = env::current_dir()?;
        for p in dir.ancestors() {
            for checkout in CHECKOUTS {
                let candidate = p.join(checkout).join("Client_Base/Cache");
                if is_client_cache(&candidate) {
                    return Ok(normalize(&candidate));
                }
            }
        }
        Err(error(format!(
            "Could not locate the OpenRSC client cache (looked for <ancestor>/openrsc/Client_Base/Cache above {}). \
             Pass -Dopenrsc.clientCacheDir=/path/to/Client_Base/Cache or set OPENRSC_CLIENT_CACHE.",
            dir.display()
        )))
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn defs(&self) -> PathBuf {
        self.root.join("defs")
    }

    pub fn locs(&self) -> PathBuf {
        self.root.join("defs/locs")
    }

    pub fn extras(&self) -> PathBuf {
        self.root.join("defs/extras")
    }

    pub fn data(&self) -> PathBuf {
        self.root.join("data")
    }

    /// The server directory this tree is `conf/server` of, which holds the worlds' `.conf` files.
    pub fn server_dir(&self) -> io::Result<PathBuf> {
        self.root
            .parent()
            .and_then(Path::parent)
            .map(Path::to_path_buf)
            .ok_or_else(|| error(format!("conf tree {} is not <server>/conf/server", self.root.display())))
    }
}

fn setting(name: &str) -> Option<String> {
    env::var(name).ok().filter(|v| !fastrsc_java::string::is_blank(v))
}

fn validated(p: &Path, source: &str) -> io::Result<ServerConf> {
    if !is_conf_root(p) {
        return Err(error(format!(
            "Server conf dir from {source} ({}) does not look like openrsc/server/conf/server — defs/ItemDefs.json not \
             found under it.",
            p.display()
        )));
    }
    Ok(ServerConf { root: normalize(&absolute(p)?) })
}

fn is_conf_root(p: &Path) -> bool {
    p.join("defs/ItemDefs.json").exists()
}

fn validated_cache(p: &Path, source: &str) -> io::Result<PathBuf> {
    if !is_client_cache(p) {
        return Err(error(format!(
            "Client cache from {source} ({}) does not look like Client_Base/Cache — video/library.orsc not found \
             under it.",
            p.display()
        )));
    }
    Ok(normalize(&absolute(p)?))
}

fn is_client_cache(p: &Path) -> bool {
    p.join("video/library.orsc").exists()
}

/// `Path.toAbsolutePath`: against the working directory, links kept.
pub fn absolute(p: &Path) -> io::Result<PathBuf> {
    if p.is_absolute() { Ok(p.to_path_buf()) } else { Ok(env::current_dir()?.join(p)) }
}

/// `Path.normalize`: `.` dropped, a name and the `..` after it dropped, by the names alone.
pub fn normalize(p: &Path) -> PathBuf {
    use std::path::Component;
    let mut out: Vec<Component> = Vec::new();
    for c in p.components() {
        match c {
            Component::CurDir => {}
            Component::ParentDir => match out.last() {
                Some(Component::Normal(_)) => {
                    out.pop();
                }
                Some(Component::RootDir) => {}
                _ => out.push(c),
            },
            _ => out.push(c),
        }
    }
    out.iter().collect()
}
