//! `MapBakeMain`'s arguments: what a bake is made from, as the command line names it.

use std::io;
use std::path::{Path, PathBuf};

use fastrsc_game_data::server_conf::ServerConf;
use fastrsc_game_data::world_profile::{WORLD_ENV, WorldProfile};

use crate::world_bake::Inputs;

pub const USAGE: &str = "usage: map-bake --out <bake dir> | --site <site dir> [--data-root <dir>] [--conf <file>] \
     [--client-cache <dir> | none] [--landscape <file.orsc>] [--npc-spawns <file.json>] [--key <key>] [--force]";

/// The command line, parsed.
#[derive(Debug, Default)]
pub struct Args {
    pub out: Option<PathBuf>,
    pub site: Option<PathBuf>,
    pub data_root: Option<PathBuf>,
    pub server_conf: Option<PathBuf>,
    pub conf: Option<String>,
    pub cache: Option<String>,
    pub landscape: Option<PathBuf>,
    pub npc_spawns: Option<PathBuf>,
    pub key: Option<String>,
    pub force: bool,
}

impl Args {
    /// Refused with the Java's message for an unknown argument, a missing value, or neither or both of `--out` and
    /// `--site`.
    pub fn parse(args: impl IntoIterator<Item = String>) -> Result<Args, String> {
        let mut a = Args::default();
        let mut rest = args.into_iter();
        while let Some(arg) = rest.next() {
            let mut value = || rest.next().ok_or_else(|| format!("{arg} takes a value"));
            match arg.as_str() {
                "--out" => a.out = Some(value()?.into()),
                "--site" => a.site = Some(value()?.into()),
                "--data-root" => a.data_root = Some(value()?.into()),
                "--server-conf" => a.server_conf = Some(value()?.into()),
                "--conf" => a.conf = Some(value()?),
                "--client-cache" => a.cache = Some(value()?),
                "--landscape" => a.landscape = Some(value()?.into()),
                "--npc-spawns" => a.npc_spawns = Some(value()?.into()),
                "--key" => a.key = Some(value()?),
                "--force" => a.force = true,
                _ => return Err(format!("unknown argument {arg}")),
            }
        }
        if a.out.is_none() == a.site.is_none() {
            return Err("name one of --out or --site".to_string());
        }
        Ok(a)
    }

    /// The bake's inputs: the conf tree `--server-conf` names, else the data root's `conf/server`, else the one found
    /// above the working directory; the world's conf `--conf` names (against the data root when relative), else
    /// `$OPENRSC_WORLD`'s, else none for the authentic world.
    pub fn inputs(&self) -> io::Result<Inputs> {
        if self.server_conf.is_some()
            && self.data_root.is_none()
            && self.conf.as_ref().is_some_and(|c| !Path::new(c).is_absolute())
        {
            return Err(invalid("--conf is absolute with --server-conf".to_string()));
        }
        let server = match (&self.server_conf, &self.data_root) {
            (Some(s), _) => ServerConf::at(s)?,
            (None, Some(root)) => ServerConf::at(&root.join("conf/server"))?,
            (None, None) => ServerConf::resolve()?,
        };
        let realm_conf = match &self.conf {
            Some(c) => {
                let c = Path::new(c);
                Some(match &self.data_root {
                    Some(root) if !c.is_absolute() => root.join(c),
                    _ => c.to_path_buf(),
                })
            }
            None => match fastrsc_game_data::landscape::setting(WORLD_ENV) {
                None => None,
                Some(world) => {
                    WorldProfile::from_conf(&server, &world)?;
                    Some(server.server_dir()?.join(format!("{world}.conf")))
                }
            },
        };
        if let Some(r) = &realm_conf
            && !r.is_file()
        {
            return Err(invalid(format!("no realm conf {}", r.display())));
        }
        if let Some(n) = &self.npc_spawns
            && !n.is_file()
        {
            return Err(invalid(format!("no NPC spawns file {}", n.display())));
        }
        let client_cache = match self.cache.as_deref() {
            Some("none") => None,
            Some(c) => Some(PathBuf::from(c)),
            None => Some(ServerConf::client_cache()?),
        };
        let name = match (&self.key, &realm_conf) {
            (Some(k), _) => k.clone(),
            (None, Some(r)) => {
                let file = r.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                file.strip_suffix(".conf").map(str::to_string).unwrap_or(file)
            }
            (None, None) => WorldProfile::authentic().name().to_string(),
        };
        let key = name
            .to_lowercase()
            .chars()
            .map(|c| if c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' { c } else { '-' })
            .collect();
        Ok(Inputs {
            key,
            conf: server,
            realm_conf,
            client_cache,
            landscape_file: self.landscape.clone(),
            npc_spawns: self.npc_spawns.clone(),
        })
    }
}

fn invalid(message: String) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidInput, message)
}
