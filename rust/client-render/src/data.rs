//! `com.openrsc.data`: the client's archives, a table of hashed names over bzip2'd entries.

fn name_hash(name: &str) -> i32 {
    let mut hash: i32 = 0;
    for c in name.to_uppercase().encode_utf16() {
        hash = hash * 61 + i32::from(c) - 32;
    }
    hash
}

fn u8_at(data: &[u8], i: usize) -> i32 {
    i32::from(data[i])
}

/// `DataFileDecrypter.unpackData(dest, decmpLen, src, cmpLen, offset)`: the client's headerless bzip2. Decoded as the
/// stream it is with its `BZh1` header put back, which gives a well-formed entry's bytes.
pub fn unpack_data(dest: &mut [u8], decmp_len: usize, src: &[u8], cmp_len: usize, offset: usize) {
    let mut stream = Vec::with_capacity(cmp_len + 4);
    stream.extend_from_slice(b"BZh1");
    stream.extend_from_slice(&src[offset..offset + cmp_len]);
    fastrsc_world::io::bzip2::read(&stream, &mut dest[..decmp_len]).expect("a well-formed archive entry");
}

/// `DataOperations.getDataFileOffset`: where entry `filename`'s bytes start, 0 for none.
pub fn get_data_file_offset(filename: &str, data: &[u8]) -> i32 {
    let num_entries = (u8_at(data, 0) << 8) + u8_at(data, 1);
    let wanted_hash = name_hash(filename);
    let mut offset = 2 + num_entries * 10;
    for entry in 0..num_entries as usize {
        let file_hash = u8_at(data, entry * 10 + 2) * 0x1000000
            + u8_at(data, entry * 10 + 3) * 0x10000
            + u8_at(data, entry * 10 + 4) * 256
            + u8_at(data, entry * 10 + 5);
        let file_size =
            u8_at(data, entry * 10 + 9) * 0x10000 + u8_at(data, entry * 10 + 10) * 256 + u8_at(data, entry * 10 + 11);
        if file_hash == wanted_hash {
            return offset;
        }
        offset += file_size;
    }
    0
}

/// `DataOperations.loadData(file, len, arc)`: entry `file`, with `len` bytes to spare after it; `None` for none.
pub fn load_data(file: &str, len: usize, arc: &[u8]) -> Option<Vec<u8>> {
    let arc_length = u8_at(arc, 0) * 256 + u8_at(arc, 1);
    let hash = name_hash(file);
    let mut offset = (2 + arc_length * 10) as usize;
    for i in 0..arc_length as usize {
        let entry_hash = u8_at(arc, i * 10 + 2) * 16777216
            + u8_at(arc, i * 10 + 3) * 65536
            + u8_at(arc, i * 10 + 4) * 256
            + u8_at(arc, i * 10 + 5);
        let decmp_len =
            (u8_at(arc, i * 10 + 6) * 65536 + u8_at(arc, i * 10 + 7) * 256 + u8_at(arc, i * 10 + 8)) as usize;
        let cmp_len =
            (u8_at(arc, i * 10 + 9) * 65536 + u8_at(arc, i * 10 + 10) * 256 + u8_at(arc, i * 10 + 11)) as usize;
        if entry_hash == hash {
            let mut dest = vec![0u8; decmp_len + len];
            if decmp_len != cmp_len {
                unpack_data(&mut dest, decmp_len, arc, cmp_len, offset);
            } else {
                dest[..decmp_len].copy_from_slice(&arc[offset..offset + decmp_len]);
            }
            return Some(dest);
        }
        offset += cmp_len;
    }
    None
}

/// `WorldRenderer.unpackArchive` (WorldRenderer.java:536): a `.orsc` blob, its 6-byte (decompressed, compressed)
/// lengths over its bzip2'd payload.
pub fn unpack_archive(path: &std::path::Path) -> Vec<u8> {
    let raw = std::fs::read(path).unwrap_or_else(|e| panic!("Failed to read archive: {}: {e}", path.display()));
    let decmp_len = ((u8_at(&raw, 0)) << 16 | u8_at(&raw, 1) << 8 | u8_at(&raw, 2)) as usize;
    let cmp_len = ((u8_at(&raw, 3)) << 16 | u8_at(&raw, 4) << 8 | u8_at(&raw, 5)) as usize;
    let mut payload = raw[6..].to_vec();
    payload.resize(cmp_len, 0);
    if cmp_len != decmp_len {
        let mut out = vec![0u8; decmp_len];
        unpack_data(&mut out, decmp_len, &payload, cmp_len, 0);
        return out;
    }
    payload
}
