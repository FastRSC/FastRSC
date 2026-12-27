//! An artifact of the release installed (docs/launcher.md §6.6): downloaded to a temporary
//! file, its size and SHA-256 checked against the signed manifest, then unpacked (a zip) or kept (any other
//! file) into its folder, which a marker holding the SHA-256 closes. An install whose marker matches is used as it is; a
//! half-made one is made again. A client goes to `clients/<id>/<version>/`, a runtime to `runtimes/<id>-<the SHA-256's
//! first 12 hex digits>/`.

use super::old_installs::{self, Running};
use super::resolve;
use fastrsc_cli::files;
use fastrsc_cli::zip::Zip;
use fastrsc_cli::release::{Artifact, Client, Runtime};
use fastrsc_cli::site::SiteApi;
use fastrsc_cli::sync::Locked;
use sha2::{Digest, Sha256};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

pub const MARKER: &str = ".installed";

/// The download's share of an install, then the SHA-256 check's; unpacking takes the rest.
pub const DOWNLOAD: f64 = 0.9;
pub const CHECK: f64 = 0.02;

/// How far an install is: the fraction (0 to 1) of the artifact's download, check and unpacking together.
pub type Progress<'a> = &'a dyn Fn(&Artifact, f64);

/// The installs of `planned` as one measure, each its size's share of the whole, told to `fraction`; an artifact not
/// planned is not counted.
pub fn across(planned: Vec<Artifact>, fraction: impl Fn(f64)) -> impl Fn(&Artifact, f64) {
    let total: f64 = planned.iter().map(|a| a.size.max(1) as f64).sum();
    let at: Mutex<Vec<(Artifact, f64)>> = Mutex::new(Vec::new());
    move |artifact, f| {
        if !planned.contains(artifact) {
            return;
        }
        let done = {
            let mut at = at.locked();
            match at.iter_mut().find(|(a, _)| a == artifact) {
                Some(e) => e.1 = f,
                None => at.push((artifact.clone(), f)),
            }
            at.iter().map(|(a, f)| a.size.max(1) as f64 * f).sum::<f64>()
        };
        fraction(done / total);
    }
}

pub struct Installer<'a> {
    site: &'a SiteApi,
    clients: PathBuf,
    progress: Progress<'a>,
}

fn io(e: std::io::Error, p: &Path) -> String {
    files::message(&e, p)
}

impl<'a> Installer<'a> {
    pub fn new(site: &'a SiteApi, clients: &Path, progress: Progress<'a>) -> Installer<'a> {
        Installer { site, clients: clients.to_path_buf(), progress }
    }

    /// Where `client`'s `artifact` is installed, installed first if it is not; the client's other versions removed.
    pub fn install(&self, client: &Client, artifact: &Artifact) -> Result<PathBuf, String> {
        let dir = self.install_into(&self.client_dir(client), Some(&client.main), artifact)?;
        remove_others(&dir, &|_| true);
        Ok(dir)
    }

    /// Whether `client`'s `artifact` is installed: `install` downloads nothing.
    pub fn installed(&self, client: &Client, artifact: &Artifact) -> bool {
        installed(&self.client_dir(client), artifact)
    }

    fn client_dir(&self, client: &Client) -> PathBuf {
        self.clients.join(&client.id).join(&client.version)
    }

    /// `runtime` installed under `runtimes` (once per content, by its SHA-256), its programs made executable; its
    /// `java`. The runtime's other builds there are removed.
    pub fn install_runtime(&self, runtime: &Runtime, runtimes: &Path) -> Result<PathBuf, String> {
        let dir = self.install_into(&runtime_dir(runtime, runtimes), None, &runtime.artifact)?;
        let prefix = format!("{}-", runtime.id);
        remove_others(&dir, &|n| {
            n.strip_prefix(&prefix)
                .is_some_and(|h| h.len() == 12 && h.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b)))
        });
        #[cfg(unix)]
        for sub in ["bin", "lib"] {
            let d = dir.join(sub);
            let Ok(list) = std::fs::read_dir(&d) else { continue };
            for f in list.flatten() {
                let p = f.path();
                let n = f.file_name();
                if p.is_file() && (sub == "bin" || n == "jspawnhelper" || n == "jexec") {
                    executable(&p)?;
                }
            }
        }
        let java = resolve(&dir, &runtime.java);
        if !java.is_file() {
            return Err(format!("the runtime {} has no {}", runtime.id, runtime.java));
        }
        Ok(java)
    }

    /// `artifact` installed into `dir`: a zip unpacked, unless it is `file` itself, any other file kept as `file`
    /// (`artifact` for None); used as it is when its marker names its SHA-256. A `file` that is not a jar or a zip is
    /// made executable.
    pub fn install_into(&self, dir: &Path, file: Option<&str>, artifact: &Artifact) -> Result<PathBuf, String> {
        if installed(dir, artifact) {
            return Ok(dir.to_path_buf());
        }
        let parent = dir.parent().map(Path::to_path_buf).unwrap_or_default();
        std::fs::create_dir_all(&parent).map_err(|e| io(e, &parent))?;
        let (tmp, f) = files::temp_file(&parent, ".download", ".tmp").map_err(|e| io(e, &parent))?;
        drop(f);
        let mut staging: Option<PathBuf> = None;
        let r = (|| -> Result<(), String> {
            let p = self.progress;
            download(self.site, artifact, &tmp, &mut |done, total| {
                p(artifact, DOWNLOAD * done as f64 / total.max(1) as f64)
            })?;
            check(&tmp, artifact, &mut |f| p(artifact, DOWNLOAD + CHECK * f))?;
            let s = temp_dir(&parent, ".install")?;
            staging = Some(s.clone());
            if artifact.asset.ends_with(".zip") && file != Some(artifact.asset.as_str()) {
                unzip(&tmp, &s, &mut |f| p(artifact, DOWNLOAD + CHECK + (1.0 - DOWNLOAD - CHECK) * f))?;
            } else {
                let to = resolve(&s, file.unwrap_or("artifact"));
                std::fs::copy(&tmp, &to).map_err(|e| io(e, &to))?;
            }
            if let Some(file) = file {
                let main = resolve(&s, file);
                if main.is_file() && !file.ends_with(".jar") && !file.ends_with(".zip") {
                    executable(&main)?;
                }
            }
            let marker = s.join(MARKER);
            std::fs::write(&marker, format!("{}\n", artifact.sha256)).map_err(|e| io(e, &marker))?;
            if dir.exists() {
                delete(dir).map_err(|e| io(e, dir))?;
            }
            std::fs::create_dir_all(&parent).map_err(|e| io(e, &parent))?;
            std::fs::rename(&s, dir).map_err(|e| io(e, dir))?;
            staging = None;
            p(artifact, 1.0);
            Ok(())
        })();
        let _ = std::fs::remove_file(&tmp);
        if let Some(s) = staging {
            let _ = delete(&s);
        }
        r.map(|_| dir.to_path_buf())
    }
}

/// `runtimes/<id>-<the SHA-256's first 12 hex digits>`.
pub fn runtime_dir(runtime: &Runtime, runtimes: &Path) -> PathBuf {
    runtimes.join(format!("{}-{}", runtime.id, &runtime.artifact.sha256[..12]))
}

/// Whether `runtime` is installed under `runtimes`: `install_runtime` downloads nothing.
pub fn runtime_installed(runtime: &Runtime, runtimes: &Path) -> bool {
    installed(&runtime_dir(runtime, runtimes), &runtime.artifact)
}

/// Whether `dir`'s marker names `artifact`'s SHA-256.
pub fn installed(dir: &Path, artifact: &Artifact) -> bool {
    let marker = dir.join(MARKER);
    marker.is_file()
        && std::fs::read(&marker)
            .map(|b| fastrsc_cli::jstr::strip(&String::from_utf8_lossy(&b)) == artifact.sha256)
            .unwrap_or(false)
}

/// The installs beside `dir` that `ours` names removed; what fails, the next install tries again.
fn remove_others(dir: &Path, ours: &dyn Fn(&str) -> bool) {
    let running = Running::new();
    let _ = old_installs::remove(dir, ours, &|p| running.test(p));
}

/// `artifact` downloaded into `to` on a runtime of its own, `progress` told the bytes written and the signed size.
fn download(site: &SiteApi, artifact: &Artifact, to: &Path, progress: &mut dyn FnMut(u64, u64)) -> Result<(), String> {
    let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().map_err(|e| e.to_string())?;
    rt.block_on(site.download_to(artifact, to, progress)).map_err(|e| e.to_string())
}

/// `file` is `artifact`: its size and SHA-256 as the signed manifest says; the share of it read so far told to `read`.
pub fn check(file: &Path, artifact: &Artifact, read: &mut dyn FnMut(f64)) -> Result<(), String> {
    let size = std::fs::metadata(file).map_err(|e| io(e, file))?.len();
    if size as i64 != artifact.size {
        return Err(format!("{} is {} bytes, not the release's {}", artifact.asset, size, artifact.size));
    }
    if sha256_read(file, read).map_err(|e| io(e, file))? != artifact.sha256 {
        return Err(format!("{} is not the file the release signed", artifact.asset));
    }
    Ok(())
}

pub fn sha256(file: &Path) -> std::io::Result<String> {
    sha256_read(file, &mut |_| {})
}

fn sha256_read(file: &Path, read: &mut dyn FnMut(f64)) -> std::io::Result<String> {
    let mut f = std::fs::File::open(file)?;
    let size = f.metadata()?.len().max(1) as f64;
    let mut d = Sha256::new();
    let mut b = vec![0u8; 64 * 1024];
    let mut count = 0u64;
    loop {
        let n = f.read(&mut b)?;
        if n == 0 {
            break;
        }
        d.update(&b[..n]);
        count += n as u64;
        read(count as f64 / size);
    }
    Ok(fastrsc_cli::release::hex(&d.finalize()))
}

/// `zip` unpacked into `into`, each file's Unix mode kept where the zip has one; an entry that would land outside it is
/// refused. The share of the zip read so far told to `read`.
pub fn unzip(zip: &Path, into: &Path, read: &mut dyn FnMut(f64)) -> Result<(), String> {
    let root = files::normalized(into);
    let file = std::fs::File::open(zip).map_err(|e| io(e, zip))?;
    let mut z = Zip::open(file).map_err(|e| io(e, zip))?;
    let len = z.len.max(1) as f64;
    let mut furthest = 0u64;
    for i in 0..z.entries.len() {
        let name = z.entries[i].name.clone();
        let to =
            inside(&root, &name).ok_or_else(|| format!("the archive's entry {} lands outside its folder", name))?;
        if z.entries[i].is_dir() {
            std::fs::create_dir_all(&to).map_err(|e| io(e, &to))?;
            continue;
        }
        if let Some(parent) = to.parent() {
            std::fs::create_dir_all(parent).map_err(|e| io(e, parent))?;
        }
        if std::fs::symlink_metadata(&to).is_ok() {
            std::fs::remove_file(&to).map_err(|e| io(e, &to))?;
        }
        let mut out = std::io::BufWriter::new(std::fs::File::create(&to).map_err(|e| io(e, &to))?);
        z.extract(i, &mut out, &mut |at| {
            if at > furthest {
                furthest = at;
                read(at as f64 / len);
            }
        })
        .map_err(|e| io(e, &to))?;
        drop(out.into_inner().map_err(|e| io(e.into_error(), &to))?);
        #[cfg(unix)]
        if let Some(mode) = z.entries[i].mode {
            use std::os::unix::fs::PermissionsExt;
            if matches!(mode & 0o170000, 0 | 0o100000) {
                std::fs::set_permissions(&to, std::fs::Permissions::from_mode(mode & 0o777 | 0o600))
                    .map_err(|e| io(e, &to))?;
            }
        }
    }
    read(1.0);
    Ok(())
}

/// `root` and `name` joined, `.` and `..` taken away; None where that is `root` itself or outside it.
fn inside(root: &Path, name: &str) -> Option<PathBuf> {
    use std::path::Component;
    let mut out = root.to_path_buf();
    let mut depth = 0usize;
    for c in Path::new(name).components() {
        match c {
            Component::Normal(n) => {
                out.push(n);
                depth += 1;
            }
            Component::CurDir => {}
            Component::ParentDir => {
                if depth == 0 {
                    return None;
                }
                out.pop();
                depth -= 1;
            }
            Component::RootDir | Component::Prefix(_) => return None,
        }
    }
    if depth == 0 { None } else { Some(out) }
}

/// A new folder `<prefix><random number>` in `parent`, its owner's alone where the system has modes.
fn temp_dir(parent: &Path, prefix: &str) -> Result<PathBuf, String> {
    for _ in 0..100 {
        let p = parent.join(format!("{}{}", prefix, files::random_u64() & 0x7FFF_FFFF_FFFF_FFFF));
        #[cfg(unix)]
        let b = {
            use std::os::unix::fs::DirBuilderExt;
            let mut b = std::fs::DirBuilder::new();
            b.mode(0o700);
            b
        };
        #[cfg(not(unix))]
        let b = std::fs::DirBuilder::new();
        match b.create(&p) {
            Ok(()) => return Ok(p),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(io(e, &p)),
        }
    }
    Err(format!("{}: no temporary folder name was free", parent.display()))
}

/// `rwxr-xr-x` where the system has modes.
pub fn executable(p: &Path) -> Result<(), String> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(p, std::fs::Permissions::from_mode(0o755)).map_err(|e| io(e, p))?;
    }
    let _ = p;
    Ok(())
}

/// `dir` and everything in it deleted; nothing for none.
pub fn delete(dir: &Path) -> std::io::Result<()> {
    match std::fs::symlink_metadata(dir) {
        Err(_) => Ok(()),
        Ok(m) if m.is_dir() => std::fs::remove_dir_all(dir),
        Ok(_) => std::fs::remove_file(dir),
    }
}
