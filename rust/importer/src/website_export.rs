//! `fastrsc.backbone.importer.WebsiteExport`: the OpenRSC website's character export (Website-Portal
//! PlayerExportService.php:57-163): an outer zip of `playerdata.db` (upstream-schema SQLite holding one player),
//! `playerdata.sql`, `metadata.txt` and `data.zip.gpg`, the last an attached binary OpenPGP signature (`gpg --sign`,
//! PlayerExportService.php:135) over an inner zip of the first three. Only the inner zip is trusted, once its
//! signature checks against a trusted key; the outer copies are unsigned and never read.

use crate::import_policy::Sanctions;
use crate::import_report::ImportReport;
use crate::importer::{ImportError, Importer, Source};
use crate::name_chooser::NameChooser;
use crate::upstream_schema::UpstreamSchema;
use crate::zip_input::{self, ZipError};
use fastrsc_java::string::trim;
use pgp::composed::{PublicOrSecret, SignedPublicKey};
use pgp::packet::{OpsVersionSpecific, Packet, PacketParser, PublicKey, PublicSubkey};
use pgp::types::KeyDetails;
use std::fmt;
use std::io::{BufReader, Read};
use std::path::{Path, PathBuf};

/// What a zip entry or the signed data may hold before it is refused: about ninety times the largest export entry seen
/// (360 KiB). A deliberate deviation (design §2, D-export-bounds).
const LIMIT: usize = 32 << 20;
/// The entries a zip may hold, directories counted: an export's outer zip holds four, its inner zip three.
const MAX_ENTRIES: usize = 32;
/// What a zip's entries may hold in all.
const MAX_IN_ALL: usize = 64 << 20;
/// What a zip's entries may hold in all for each byte of the zip, past `RATIO_FLOOR`; an export's are about 11.
const RATIO: usize = 100;
const RATIO_FLOOR: usize = 1 << 20;

/// What the entries of a zip of `length` bytes may hold in all.
pub fn in_all(length: usize) -> usize {
    MAX_IN_ALL.min(RATIO_FLOOR.max(RATIO.saturating_mul(length)))
}

/// The website's signing key as it publishes it (rsc.vet/openrsc-gpg-public-key-2023-02-16.key).
const WEBSITE_KEY: &[u8] =
    include_bytes!("../../../backbone/src/main/resources/fastrsc/backbone/importer/export-signing-key-2023-02-16.gpg");

/// What reading an export fails with.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ExportError {
    /// `WebsiteExport.Refused`: an export whose signature does not check, or that is not shaped as the website makes
    /// them.
    Refused(String),
    /// `IOException`: bytes that do not read.
    Io(String),
}

impl fmt::Display for ExportError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ExportError::Refused(m) | ExportError::Io(m) => f.write_str(m),
        }
    }
}

impl std::error::Error for ExportError {}

/// The signed inner zip's contents. `metadata`: metadata.txt's lines by key (Server, Timestamp, Muted, Banned,
/// Offences), in their order. `signer`: the key id that signed it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Contents {
    pub playerdata_db: Vec<u8>,
    pub playerdata_sql: String,
    pub metadata: Vec<(String, String)>,
    pub signer: u64,
}

/// `NumberFormatException`'s message for `s`.
fn number_format(s: &str) -> String {
    fastrsc_java::number::parse_message(s, 10)
}

impl Contents {
    fn get_or<'a>(&'a self, key: &str, absent: &'a str) -> &'a str {
        self.metadata.iter().find(|(k, _)| k == key).map_or(absent, |(_, v)| v.as_str())
    }

    pub fn server(&self) -> String {
        self.get_or("Server", "").to_string()
    }

    /// Epoch milliseconds, when the export was made; `Err` the `NumberFormatException`'s message.
    pub fn timestamp(&self) -> Result<i64, String> {
        let t = trim(self.get_or("Timestamp", "0"));
        fastrsc_java::number::parse_long(t, 10).map_err(|_| number_format(t))
    }

    /// The bans, mutes and offences the export's players row has reset to 0 (PlayerExportService.php:188).
    pub fn sanctions(&self) -> Result<Sanctions, String> {
        let banned = trim(self.get_or("Banned", "0"));
        let muted = trim(self.get_or("Muted", "0"));
        let offences = trim(self.get_or("Offences", "0"));
        let offences = fastrsc_java::number::parse_int(offences, 10).map_err(|_| number_format(offences))?;
        Ok(Sanctions::new(banned, muted, offences))
    }

    /// What the importer records as this export's source.
    pub fn source(&self) -> Result<Source, String> {
        Ok(Source::website_export(&self.server(), self.timestamp()?, self.sanctions()?))
    }
}

/// A key a signature is checked with: a ring's primary key or one of its subkeys.
#[derive(Clone, Debug)]
pub enum TrustedKey {
    Primary(PublicKey),
    Subkey(PublicSubkey),
}

/// A key ring collection (`PGPPublicKeyRingCollection`).
#[derive(Clone, Debug, Default)]
pub struct Keys {
    pub rings: Vec<SignedPublicKey>,
}

fn key_id(id: &pgp::types::KeyId) -> u64 {
    let b = id.as_ref();
    u64::from_be_bytes([b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7]])
}

impl Keys {
    /// `getPublicKey(keyID)`: the primary key or subkey of any ring with that id.
    pub fn public_key(&self, id: u64) -> Option<TrustedKey> {
        for ring in &self.rings {
            if key_id(&ring.primary_key.legacy_key_id()) == id {
                return Some(TrustedKey::Primary(ring.primary_key.clone()));
            }
            for sub in &ring.public_subkeys {
                if key_id(&sub.key.legacy_key_id()) == id {
                    return Some(TrustedKey::Subkey(sub.key.clone()));
                }
            }
        }
        None
    }
}

/// The keys the website signs with, as shipped beside the importer.
pub fn website_keys() -> Result<Keys, ExportError> {
    keys(WEBSITE_KEY)
}

/// A key ring collection, binary or armoured.
pub fn keys(input: impl Read) -> Result<Keys, ExportError> {
    let not = |_| ExportError::Io("not an OpenPGP public key ring".to_string());
    let (parsed, _) = PublicOrSecret::from_reader_many(input).map_err(not)?;
    let mut rings = Vec::new();
    for k in parsed {
        match k.map_err(not)? {
            PublicOrSecret::Public(p) => rings.push(p),
            PublicOrSecret::Secret(_) => return Err(ExportError::Io("not an OpenPGP public key ring".to_string())),
        }
    }
    Ok(Keys { rings })
}

/// `keys`' signing keys, by key id.
pub fn trusting(keys: Keys) -> impl Fn(u64) -> Option<TrustedKey> {
    move |id| keys.public_key(id)
}

/// Reads the export at `outer_zip`: its signed inner zip, once the signature checks against `trusted`.
pub fn read(outer_zip: &Path, trusted: &dyn Fn(u64) -> Option<TrustedKey>) -> Result<Contents, ExportError> {
    let bytes = std::fs::read(outer_zip).map_err(|e| ExportError::Io(e.to_string()))?;
    from_bytes(&bytes, trusted)
}

/// [`read`] of an export handed over whole, as the admin API takes one.
pub fn from_bytes(outer_zip: &[u8], trusted: &dyn Fn(u64) -> Option<TrustedKey>) -> Result<Contents, ExportError> {
    let outer = match entries(outer_zip) {
        Ok(e) => e,
        Err(ZipError::Zip(_)) => return Err(ExportError::Refused("the export is not a zip".to_string())),
        Err(e) => return Err(zip_error(e)),
    };
    let Some(signed) = outer.into_iter().find(|(n, _)| n == "data.zip.gpg").map(|(_, b)| b) else {
        return Err(ExportError::Refused("no data.zip.gpg in the export".to_string()));
    };
    let v = verify(&signed, trusted)?;
    let mut inner = entries(&v.data).map_err(zip_error)?;
    for name in ["playerdata.db", "metadata.txt"] {
        if !inner.iter().any(|(n, _)| n == name) {
            return Err(ExportError::Refused(format!("the signed zip has no {name}")));
        }
    }
    let mut take = |name: &str| inner.iter().position(|(n, _)| n == name).map(|at| inner.swap_remove(at).1);
    let text = take("metadata.txt").expect("checked above");
    let mut metadata: Vec<(String, String)> = Vec::new();
    for line in fastrsc_java::string::decode_utf8(&text).split('\n') {
        if let Some(colon) = line.find(':')
            && colon > 0
        {
            let k = trim(&line[..colon]).to_string();
            let v = trim(&line[colon + 1..]).to_string();
            match metadata.iter_mut().find(|(n, _)| *n == k) {
                Some(e) => e.1 = v,
                None => metadata.push((k, v)),
            }
        }
    }
    let sql = take("playerdata.sql").unwrap_or_default();
    let db = take("playerdata.db").expect("checked above");
    Ok(Contents {
        playerdata_db: db,
        playerdata_sql: fastrsc_java::string::decode_utf8(&sql),
        metadata,
        signer: v.signer,
    })
}

fn zip_error(e: ZipError) -> ExportError {
    match e {
        ZipError::Zip(m) | ZipError::Io(m) => ExportError::Io(m),
        ZipError::TooLarge(name) => ExportError::Refused(format!("{name} is larger than {LIMIT} bytes")),
        ZipError::TooMany => ExportError::Refused(format!("the zip holds more than {MAX_ENTRIES} entries")),
        ZipError::TooMuch(in_all) => {
            ExportError::Refused(format!("the zip's entries hold more than {in_all} bytes in all"))
        }
    }
}

/// A zip's entries but its directories by name, each read whole up to the limit, at most `MAX_ENTRIES` of them, and
/// all of them, directories included, together at most [`in_all`] bytes.
/// A deliberate deviation (design §2, D-export-bounds).
fn entries(zip: &[u8]) -> Result<Vec<(String, Vec<u8>)>, ZipError> {
    zip_input::entries(zip, zip_input::Bounds { entry: LIMIT, entries: MAX_ENTRIES, in_all: in_all(zip.len()) })
}

struct Verified {
    data: Vec<u8>,
    signer: u64,
}

/// `PGPUtil.getDecoderStream`: binary as is, armoured text without its armour.
fn decoded(message: &[u8]) -> Result<Vec<u8>, ExportError> {
    if message.first().is_none_or(|b| b & 0x80 != 0) {
        return Ok(message.to_vec());
    }
    let mut d = pgp::armor::Dearmor::new(BufReader::new(message));
    let mut out = Vec::new();
    d.read_to_end(&mut out).map_err(|e| ExportError::Io(e.to_string()))?;
    Ok(out)
}

/// The next packet, none at the end; a packet that does not parse is the `IOException` Bouncy Castle's factory throws.
fn next(packets: &mut dyn Iterator<Item = pgp::errors::Result<Packet>>) -> Result<Option<Packet>, ExportError> {
    packets.next().transpose().map_err(|e| ExportError::Io(e.to_string()))
}

/// An attached signature: one-pass signature, literal data, signature, optionally compressed, as gpg writes it.
fn verify(message: &[u8], trusted: &dyn Fn(u64) -> Option<TrustedKey>) -> Result<Verified, ExportError> {
    let not_attached = || ExportError::Refused("data.zip.gpg is not an attached signature".to_string());
    let bytes = decoded(message)?;
    let mut outer = PacketParser::new(BufReader::new(&bytes[..]));
    let mut o = next(&mut outer)?;
    while matches!(o, Some(Packet::Marker(_))) {
        o = next(&mut outer)?;
    }
    let inner_bytes;
    let mut inner_parser;
    let packets: &mut dyn Iterator<Item = pgp::errors::Result<Packet>> = if let Some(Packet::CompressedData(cd)) = &o {
        let mut d = cd
            .decompress()
            .map_err(|_| ExportError::Refused("data.zip.gpg could not be read as OpenPGP".to_string()))?
            .take((LIMIT + (1 << 16)) as u64);
        let mut held = Vec::new();
        d.read_to_end(&mut held).map_err(|e| ExportError::Io(e.to_string()))?;
        if held.len() > LIMIT + (1 << 16) - 1 {
            return Err(ExportError::Refused(format!("the signed data is larger than {LIMIT} bytes")));
        }
        inner_bytes = held;
        inner_parser = PacketParser::new(BufReader::new(&inner_bytes[..]));
        o = next(&mut inner_parser)?;
        &mut inner_parser
    } else {
        &mut outer
    };
    // Bouncy Castle's one-pass signature list: the run of one-pass signatures, of which the first is checked.
    let Some(Packet::OnePassSignature(one)) = o else {
        return Err(not_attached());
    };
    let mut after = next(packets)?;
    while matches!(after, Some(Packet::OnePassSignature(_))) {
        after = next(packets)?;
    }
    let one_id = match one.version_specific() {
        OpsVersionSpecific::V3 { key_id: id } => key_id(id),
        OpsVersionSpecific::V6 { fingerprint, .. } => u64::from_be_bytes([
            fingerprint[0],
            fingerprint[1],
            fingerprint[2],
            fingerprint[3],
            fingerprint[4],
            fingerprint[5],
            fingerprint[6],
            fingerprint[7],
        ]),
        _ => return Err(ExportError::Refused("data.zip.gpg could not be read as OpenPGP".to_string())),
    };
    let Some(key) = trusted(one_id) else {
        return Err(ExportError::Refused(format!(
            "data.zip.gpg is signed by key {}, which is not trusted",
            format!("{one_id:x}").to_uppercase()
        )));
    };
    let Some(Packet::LiteralData(literal)) = after else {
        return Err(ExportError::Refused("data.zip.gpg holds no signed data".to_string()));
    };
    if literal.data().len() > LIMIT {
        return Err(ExportError::Refused(format!("the signed data is larger than {LIMIT} bytes")));
    }
    let data = literal.data().to_vec();
    let Some(Packet::Signature(sig)) = next(packets)? else {
        return Err(ExportError::Refused("data.zip.gpg has no signature after its data".to_string()));
    };
    let sig_id = sig.issuer_key_id().first().map_or(0, |id| key_id(id));
    // The one-pass signature's verifier hashes as it says: a signature of another hash or type does not check.
    let same = sig.hash_alg() == Some(one.hash_algorithm()) && sig.typ() == Some(one.typ());
    let checked = same
        && match &key {
            TrustedKey::Primary(k) => sig.verify(k, &data[..]).is_ok(),
            TrustedKey::Subkey(k) => sig.verify(k, &data[..]).is_ok(),
        };
    if sig_id != one_id || !checked {
        return Err(ExportError::Refused("the signature of data.zip.gpg does not check".to_string()));
    }
    Ok(Verified { data, signer: one_id })
}

/// A directory of its own under `scratch` (`Files.createTempDirectory(scratch, "export")`).
fn temp_dir(scratch: &Path) -> std::io::Result<PathBuf> {
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    loop {
        let nanos =
            std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos() as u64);
        let n = nanos ^ u64::from(std::process::id()) << 32 ^ NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let dir = scratch.join(format!("export{n}"));
        match std::fs::create_dir(&dir) {
            Ok(()) => return Ok(dir),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e),
        }
    }
}

/// Imports the export's player through `importer`, under the importer's rules as a database's accounts are (one
/// import per source character, the export's bans, mutes and offences ignored, the name `names` chooses): the signed
/// SQLite database written to a file of its own under `scratch`, read, and removed.
pub fn import_into(
    importer: &Importer<'_>,
    export: &Contents,
    scratch: &Path,
    names: &mut dyn NameChooser,
) -> Result<ImportReport, ImportError> {
    let io = |e: std::io::Error| ImportError::Io(e.to_string());
    let dir = temp_dir(scratch).map_err(io)?;
    let db = dir.join("playerdata.db");
    let imported = (|| -> Result<ImportReport, ImportError> {
        std::fs::write(&db, &export.playerdata_db).map_err(io)?;
        let mut src = UpstreamSchema::sqlite(&db)?;
        let source = export.source().map_err(ImportError::Runtime)?;
        let report = importer.import_all(&mut src, &source, names);
        let closed = src.close();
        let report = report?;
        closed?;
        Ok(report)
    })();
    let removed = std::fs::remove_file(&db)
        .or_else(|e| if e.kind() == std::io::ErrorKind::NotFound { Ok(()) } else { Err(e) })
        .and_then(|()| std::fs::remove_dir(&dir));
    let report = imported?;
    removed.map_err(io)?;
    Ok(report)
}
