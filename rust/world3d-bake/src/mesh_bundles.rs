//! `MeshBundles`: one plane's cell files packed into a few gzipped bundles. A bundle, once gunzipped, is big-endian:
//! u32 `0x52534342`; u16 format 1; u16 entry count; per entry u8 sector a, u8 sector b, u8 kind and u32 length; then
//! each entry's cell file in that order. A plane is cut into bands of whole sector rows (`b`), each at most
//! [`PART_RAW_BYTES`] before compression unless one row alone is more.

/// The most cell bytes, before compression, one bundle holds.
pub const PART_RAW_BYTES: usize = 12 << 20;
pub const MAGIC: u32 = 0x52534342;
pub const FORMAT: u16 = 1;

/// One cell file of `kind` for sectors `(a, b)`.
#[derive(Clone, Debug)]
pub struct Entry {
    pub a: i32,
    pub b: i32,
    pub kind: i32,
    pub bytes: Vec<u8>,
}

/// One bundle: the gzipped bytes, their size unzipped, and the sector rows it covers.
#[derive(Clone, Debug)]
pub struct Part {
    pub gzipped: Vec<u8>,
    pub raw_bytes: i32,
    pub b_min: i32,
    pub b_max: i32,
    pub entries: i32,
}

/// `pack`: `entries` of one plane as bundles, in rows of `b` and then `a`.
pub fn pack(entries: &[Entry]) -> Vec<Part> {
    let mut sorted: Vec<&Entry> = entries.iter().collect();
    sorted.sort_by(|x, y| x.b.cmp(&y.b).then(x.a.cmp(&y.a)).then(x.kind.cmp(&y.kind)));
    let mut parts = Vec::new();
    let mut i = 0;
    while i < sorted.len() {
        let mut raw = 0;
        let mut j = i;
        while j < sorted.len() {
            let row = sorted[j].b;
            let mut k = j;
            let mut row_bytes = 0;
            while k < sorted.len() && sorted[k].b == row {
                row_bytes += sorted[k].bytes.len();
                k += 1;
            }
            if j > i && raw + row_bytes > PART_RAW_BYTES {
                break;
            }
            raw += row_bytes;
            j = k;
        }
        let band = &sorted[i..j];
        let unpacked = encode(band);
        parts.push(Part {
            gzipped: gzip(&unpacked),
            raw_bytes: unpacked.len() as i32,
            b_min: band[0].b,
            b_max: band[band.len() - 1].b,
            entries: band.len() as i32,
        });
        i = j;
    }
    parts
}

pub fn encode(band: &[&Entry]) -> Vec<u8> {
    let mut out = Vec::new();
    out.extend_from_slice(&MAGIC.to_be_bytes());
    out.extend_from_slice(&FORMAT.to_be_bytes());
    out.extend_from_slice(&(band.len() as u16).to_be_bytes());
    for e in band {
        out.push(e.a as u8);
        out.push(e.b as u8);
        out.push(e.kind as u8);
        out.extend_from_slice(&(e.bytes.len() as u32).to_be_bytes());
    }
    for e in band {
        out.extend_from_slice(&e.bytes);
    }
    out
}

/// `gzip`: `raw` gzipped at the best compression.
pub fn gzip(raw: &[u8]) -> Vec<u8> {
    fastrsc_java::zip::gzip(9, raw)
}
