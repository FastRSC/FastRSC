//! Website exports for the tests, as the Java tests' `Exports` and `WebsiteExportTest` make them: a signing key of
//! the tests' own, data signed as `gpg --sign` writes it, and zips as `ZipOutputStream` writes them.

use fastrsc_importer::website_export::TrustedKey;
use pgp::composed::{KeyType, MessageBuilder, SecretKeyParamsBuilder, SignedSecretKey};
use pgp::crypto::hash::HashAlgorithm;
use pgp::packet::{Packet, PacketParser, PacketTrait};
use pgp::types::{CompressionAlgorithm, KeyDetails, Password};
use std::io::Read;
use std::sync::OnceLock;

/// A signing key of the tests' own: RSA, 2,048 bits, made once for the test binary.
pub fn key() -> &'static SignedSecretKey {
    static KEY: OnceLock<SignedSecretKey> = OnceLock::new();
    KEY.get_or_init(|| {
        SecretKeyParamsBuilder::default()
            .key_type(KeyType::Rsa(2048))
            .can_certify(true)
            .can_sign(true)
            .primary_user_id("Export Test <export@test.invalid>".into())
            .build()
            .expect("the key's parameters")
            .generate(&mut rand::rng())
            .expect("a key")
    })
}

/// `key`'s id, as `PGPKeyPair.getKeyID` gives it.
pub fn key_id(key: &SignedSecretKey) -> u64 {
    let id = key.primary_key.legacy_key_id();
    let b: &[u8] = id.as_ref();
    u64::from_be_bytes(b.try_into().expect("eight bytes"))
}

/// The trust in `key` alone.
pub fn trusting_only(key: &'static SignedSecretKey) -> impl Fn(u64) -> Option<TrustedKey> {
    let id = key_id(key);
    let public = key.to_public_key().primary_key;
    move |asked| (asked == id).then(|| TrustedKey::Primary(public.clone()))
}

/// `data` as `gpg --sign` writes it: compressed, a one-pass signature, the literal data, the signature.
pub fn sign(key: &SignedSecretKey, data: &[u8]) -> Vec<u8> {
    let mut builder = MessageBuilder::from_bytes("data.zip", data.to_vec());
    builder.compression(CompressionAlgorithm::ZLIB).sign(&key.primary_key, Password::empty(), HashAlgorithm::Sha256);
    builder.to_vec(&mut rand::rng()).expect("the signed message")
}

/// The signed message uncompressed: its one-pass signature, its data (one bit flipped if `flip`), its signature.
pub fn rewrite(signed: &[u8], flip: bool) -> Vec<u8> {
    let mut outer = PacketParser::new(signed);
    let Some(Ok(Packet::CompressedData(cd))) = outer.next() else { panic!("not compressed") };
    let mut inner = Vec::new();
    cd.decompress().expect("a decompressor").read_to_end(&mut inner).expect("the compressed packets");
    let mut packets = PacketParser::new(&inner[..]);
    let Some(Ok(Packet::OnePassSignature(ops))) = packets.next() else { panic!("no one-pass signature") };
    let Some(Ok(Packet::LiteralData(literal))) = packets.next() else { panic!("no literal data") };
    let Some(Ok(Packet::Signature(sig))) = packets.next() else { panic!("no signature") };
    let mut data = literal.data().to_vec();
    if flip {
        let mid = data.len() / 2;
        data[mid] ^= 1;
    }
    let mut out = Vec::new();
    ops.to_writer_with_header(&mut out).expect("the one-pass signature");
    out.extend(literal_packet("data.zip", &data));
    sig.to_writer_with_header(&mut out).expect("the signature");
    out
}

/// A binary literal data packet (RFC 9580 §5.9) of `data`, its length in the new format's five-octet form.
fn literal_packet(name: &str, data: &[u8]) -> Vec<u8> {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs()) as u32;
    let mut body = vec![b'b', name.len() as u8];
    body.extend_from_slice(name.as_bytes());
    body.extend_from_slice(&now.to_be_bytes());
    body.extend_from_slice(data);
    let mut out = vec![0xC0 | 11, 0xFF];
    out.extend_from_slice(&(body.len() as u32).to_be_bytes());
    out.extend(body);
    out
}

/// A zip of `entries` in their order, as `ZipOutputStream` writes one: each entry deflated, its sizes and CRC in a
/// data descriptor after it, then the central directory.
pub fn zip(entries: &[(&str, Vec<u8>)]) -> Vec<u8> {
    let mut out = Vec::new();
    let mut central = Vec::new();
    for (name, data) in entries {
        let offset = out.len() as u32;
        let mut deflate = flate2::write::DeflateEncoder::new(Vec::new(), flate2::Compression::default());
        std::io::Write::write_all(&mut deflate, data).expect("deflated");
        let compressed = deflate.finish().expect("deflated");
        let mut crc = flate2::Crc::new();
        crc.update(data);
        let crc = crc.sum();
        let flags: u16 = if name.is_ascii() { 0x08 } else { 0x0808 };
        let local = |out: &mut Vec<u8>, sig: u32, crc: u32, csize: u32, size: u32| {
            out.extend_from_slice(&sig.to_le_bytes());
            out.extend_from_slice(&20u16.to_le_bytes());
            out.extend_from_slice(&flags.to_le_bytes());
            out.extend_from_slice(&8u16.to_le_bytes());
            out.extend_from_slice(&0u32.to_le_bytes());
            out.extend_from_slice(&crc.to_le_bytes());
            out.extend_from_slice(&csize.to_le_bytes());
            out.extend_from_slice(&size.to_le_bytes());
            out.extend_from_slice(&(name.len() as u16).to_le_bytes());
            out.extend_from_slice(&0u16.to_le_bytes());
        };
        local(&mut out, 0x0403_4b50, 0, 0, 0);
        out.extend_from_slice(name.as_bytes());
        out.extend_from_slice(&compressed);
        out.extend_from_slice(&0x0807_4b50u32.to_le_bytes());
        out.extend_from_slice(&crc.to_le_bytes());
        out.extend_from_slice(&(compressed.len() as u32).to_le_bytes());
        out.extend_from_slice(&(data.len() as u32).to_le_bytes());

        central.extend_from_slice(&0x0201_4b50u32.to_le_bytes());
        central.extend_from_slice(&20u16.to_le_bytes());
        let mut rest = Vec::new();
        local(&mut rest, 0, crc, compressed.len() as u32, data.len() as u32);
        central.extend_from_slice(&rest[4..]);
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u32.to_le_bytes());
        central.extend_from_slice(&offset.to_le_bytes());
        central.extend_from_slice(name.as_bytes());
    }
    let start = out.len() as u32;
    let count = entries.len() as u16;
    out.extend_from_slice(&central);
    out.extend_from_slice(&0x0605_4b50u32.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&count.to_le_bytes());
    out.extend_from_slice(&count.to_le_bytes());
    out.extend_from_slice(&(central.len() as u32).to_le_bytes());
    out.extend_from_slice(&start.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out
}
