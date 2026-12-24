//! A payload read as upstream's `Packet` reads its Netty buffer (net/Packet.java): a read past the end throws.

use super::chat_cipher;
use super::malformed_packet::malformed;
use crate::fault::Fault;

/// `(char) b` of a Java byte: a byte past 127 sign-extends, so it is a character from U+FF80 on.
pub fn byte_char(b: u8) -> char {
    char::from_u32(u32::from(b as i8 as i16 as u16)).expect("no byte widens to a surrogate")
}

pub struct PacketReader<'a> {
    b: &'a [u8],
    at: usize,
}

impl<'a> PacketReader<'a> {
    pub fn new(b: &'a [u8]) -> PacketReader<'a> {
        PacketReader { b, at: 0 }
    }

    /// `getReadableBytes`.
    pub fn readable(&self) -> i32 {
        (self.b.len() - self.at) as i32
    }

    fn need(&self, n: usize) -> Result<(), Fault> {
        if self.at + n > self.b.len() {
            return Err(malformed(format!(
                "readerIndex({}) + length({}) exceeds writerIndex({})",
                self.at,
                n,
                self.b.len()
            )));
        }
        Ok(())
    }

    pub fn read_byte(&mut self) -> Result<i32, Fault> {
        self.need(1)?;
        let v = self.b[self.at] as i8;
        self.at += 1;
        Ok(i32::from(v))
    }

    pub fn read_unsigned_byte(&mut self) -> Result<i32, Fault> {
        Ok(self.read_byte()? & 0xFF)
    }

    pub fn read_short(&mut self) -> Result<i32, Fault> {
        self.need(2)?;
        let v = i16::from_be_bytes([self.b[self.at], self.b[self.at + 1]]);
        self.at += 2;
        Ok(i32::from(v))
    }

    pub fn read_unsigned_short(&mut self) -> Result<i32, Fault> {
        Ok(self.read_short()? & 0xFFFF)
    }

    pub fn read_int(&mut self) -> Result<i32, Fault> {
        self.need(4)?;
        let v = i32::from_be_bytes([self.b[self.at], self.b[self.at + 1], self.b[self.at + 2], self.b[self.at + 3]]);
        self.at += 4;
        Ok(v)
    }

    pub fn read_long(&mut self) -> Result<i64, Fault> {
        let high = i64::from(self.read_int()?) & 0xFFFF_FFFF;
        Ok(high << 32 | i64::from(self.read_int()?) & 0xFFFF_FFFF)
    }

    pub fn read_bytes(&mut self, n: i32) -> Result<Vec<u8>, Fault> {
        if n < 0 {
            return Err(malformed(format!("negative length {n}")));
        }
        let n = n as usize;
        self.need(n)?;
        let out = self.b[self.at..self.at + n].to_vec();
        self.at += n;
        Ok(out)
    }

    /// `readRemainingData`.
    pub fn rest(&mut self) -> Result<Vec<u8>, Fault> {
        self.read_bytes(self.readable())
    }

    /// `Packet.readString`: each byte up to a newline, which it takes, or the end, as `(char) b`
    /// (Packet.java:160-166).
    pub fn read_string(&mut self) -> String {
        let mut s = String::new();
        while self.at < self.b.len() {
            let c = self.b[self.at];
            self.at += 1;
            if c == 10 {
                break;
            }
            s.push(byte_char(c));
        }
        s
    }

    /// `Packet.readString(int)`: as many bytes as `length` and the payload hold, as `(char) b`
    /// (Packet.java:189-195).
    pub fn read_fixed_string(&mut self, length: i32) -> String {
        let mut s = String::new();
        let mut n = length;
        while self.at < self.b.len() && n > 0 {
            n -= 1;
            s.push(byte_char(self.b[self.at]));
            self.at += 1;
        }
        s
    }

    /// `Packet.readZeroPaddedString`: "" unless it starts with a zero, else up to the next zero or the end
    /// (Packet.java:173-182).
    pub fn read_zero_padded_string(&mut self) -> Result<String, Fault> {
        if self.read_byte()? != 0 {
            return Ok(String::new());
        }
        let mut s = String::new();
        while self.at < self.b.len() {
            let c = self.b[self.at];
            self.at += 1;
            if c == 0 {
                break;
            }
            s.push(byte_char(c));
        }
        Ok(s)
    }

    /// `DataConversions.getEncryptedString`: the rest of the payload deciphered (DataConversions.java:350-363).
    pub fn read_encrypted_string(&mut self) -> Result<String, Fault> {
        Ok(chat_cipher::decode(&self.rest()?))
    }
}
