//! A custom-client frame being built: a u16 length that counts itself and the opcode (payload + 3,
//! RSCProtocolEncoderMain.java:33-39), the opcode, the payload. Writes follow upstream's `PacketBuilder`.

pub struct Out {
    buf: Vec<u8>,
}

impl Out {
    pub fn new(opcode: i32) -> Out {
        Out { buf: vec![0, 0, opcode as u8] }
    }

    pub fn write_byte(&mut self, v: i32) -> &mut Out {
        self.buf.push(v as u8);
        self
    }

    pub fn write_short(&mut self, v: i32) -> &mut Out {
        self.buf.extend_from_slice(&(v as u16).to_be_bytes());
        self
    }

    pub fn write_int(&mut self, v: i32) -> &mut Out {
        self.buf.extend_from_slice(&v.to_be_bytes());
        self
    }

    pub fn write_long(&mut self, v: i64) -> &mut Out {
        self.write_int((v >> 32) as i32);
        self.write_int(v as i32)
    }

    pub fn write(&mut self, b: &[u8]) -> &mut Out {
        self.buf.extend_from_slice(b);
        self
    }

    /// `PacketBuilder.writeString`: the bytes, then a newline (PacketBuilder.java:166-170).
    pub fn write_string(&mut self, s: &str) -> &mut Out {
        self.write(s.as_bytes());
        self.write_byte(10)
    }

    /// `PacketBuilder.writeUnsignedShortInt`: a short when it fits, else an int with the top bit set
    /// (PacketBuilder.java:96-103).
    pub fn write_unsigned_short_int(&mut self, value: i32) -> &mut Out {
        let value = value & i32::MAX;
        if value <= i32::from(i16::MAX) {
            return self.write_short(value);
        }
        self.write_int(i32::MIN.wrapping_add(value))
    }

    pub fn payload_length(&self) -> i32 {
        self.buf.len() as i32 - 3
    }

    /// The whole frame. The length field is the frame's own size, truncated to 16 bits.
    pub fn frame(mut self) -> Vec<u8> {
        let len = self.buf.len();
        self.buf[0] = (len >> 8) as u8;
        self.buf[1] = len as u8;
        self.buf
    }
}
