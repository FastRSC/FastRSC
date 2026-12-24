//! A bzip2 stream decoded as commons-compress 1.18's `BZip2CompressorInputStream` decodes one, the library the Java
//! loader reads map archives with: the same steps in the same order, so that a damaged stream stops at the same byte
//! of output. Every refusal of that class, a checked `IOException` or an index out of an array's bounds alike, is
//! [`Corrupt`] here.

/// The stream is not one the decoder reads to the end.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Corrupt;

type Result<T> = std::result::Result<T, Corrupt>;

const BASEBLOCKSIZE: i32 = 100000;
const MAX_ALPHA_SIZE: i32 = 258;
const MAX_CODE_LEN: i32 = 23;
const RUNA: i32 = 0;
const RUNB: i32 = 1;
const N_GROUPS: i32 = 6;
const G_SIZE: i32 = 50;
const MAX_SELECTORS: i32 = 2 + (900000 / G_SIZE);

/// `Rand.rNums`.
const RNUMS: [i32; 512] = [
    619, 720, 127, 481, 931, 816, 813, 233, 566, 247, 985, 724, 205, 454, 863, 491, 741, 242, 949, 214, 733, 859, 335,
    708, 621, 574, 73, 654, 730, 472, 419, 436, 278, 496, 867, 210, 399, 680, 480, 51, 878, 465, 811, 169, 869, 675,
    611, 697, 867, 561, 862, 687, 507, 283, 482, 129, 807, 591, 733, 623, 150, 238, 59, 379, 684, 877, 625, 169, 643,
    105, 170, 607, 520, 932, 727, 476, 693, 425, 174, 647, 73, 122, 335, 530, 442, 853, 695, 249, 445, 515, 909, 545,
    703, 919, 874, 474, 882, 500, 594, 612, 641, 801, 220, 162, 819, 984, 589, 513, 495, 799, 161, 604, 958, 533, 221,
    400, 386, 867, 600, 782, 382, 596, 414, 171, 516, 375, 682, 485, 911, 276, 98, 553, 163, 354, 666, 933, 424, 341,
    533, 870, 227, 730, 475, 186, 263, 647, 537, 686, 600, 224, 469, 68, 770, 919, 190, 373, 294, 822, 808, 206, 184,
    943, 795, 384, 383, 461, 404, 758, 839, 887, 715, 67, 618, 276, 204, 918, 873, 777, 604, 560, 951, 160, 578, 722,
    79, 804, 96, 409, 713, 940, 652, 934, 970, 447, 318, 353, 859, 672, 112, 785, 645, 863, 803, 350, 139, 93, 354, 99,
    820, 908, 609, 772, 154, 274, 580, 184, 79, 626, 630, 742, 653, 282, 762, 623, 680, 81, 927, 626, 789, 125, 411,
    521, 938, 300, 821, 78, 343, 175, 128, 250, 170, 774, 972, 275, 999, 639, 495, 78, 352, 126, 857, 956, 358, 619,
    580, 124, 737, 594, 701, 612, 669, 112, 134, 694, 363, 992, 809, 743, 168, 974, 944, 375, 748, 52, 600, 747, 642,
    182, 862, 81, 344, 805, 988, 739, 511, 655, 814, 334, 249, 515, 897, 955, 664, 981, 649, 113, 974, 459, 893, 228,
    433, 837, 553, 268, 926, 240, 102, 654, 459, 51, 686, 754, 806, 760, 493, 403, 415, 394, 687, 700, 946, 670, 656,
    610, 738, 392, 760, 799, 887, 653, 978, 321, 576, 617, 626, 502, 894, 679, 243, 440, 680, 879, 194, 572, 640, 724,
    926, 56, 204, 700, 707, 151, 457, 449, 797, 195, 791, 558, 945, 679, 297, 59, 87, 824, 713, 663, 412, 693, 342,
    606, 134, 108, 571, 364, 631, 212, 174, 643, 304, 329, 343, 97, 430, 751, 497, 314, 983, 374, 822, 928, 140, 206,
    73, 263, 980, 736, 876, 478, 430, 305, 170, 514, 364, 692, 829, 82, 855, 953, 676, 246, 369, 970, 294, 750, 807,
    827, 150, 790, 288, 923, 804, 378, 215, 828, 592, 281, 565, 555, 710, 82, 896, 831, 547, 261, 524, 462, 293, 465,
    502, 56, 661, 821, 976, 991, 658, 869, 905, 758, 745, 193, 768, 550, 608, 933, 378, 286, 215, 979, 792, 961, 61,
    688, 793, 644, 986, 403, 106, 366, 905, 644, 372, 567, 466, 434, 645, 210, 389, 550, 919, 135, 780, 773, 635, 389,
    707, 100, 626, 958, 165, 504, 920, 176, 193, 713, 857, 265, 203, 50, 668, 108, 645, 990, 626, 197, 510, 357, 358,
    850, 858, 364, 936, 638,
];

/// `CRC.crc32Table`.
const CRC32_TABLE: [u32; 256] = [
    0x00000000, 0x04c11db7, 0x09823b6e, 0x0d4326d9, 0x130476dc, 0x17c56b6b, 0x1a864db2, 0x1e475005, 0x2608edb8,
    0x22c9f00f, 0x2f8ad6d6, 0x2b4bcb61, 0x350c9b64, 0x31cd86d3, 0x3c8ea00a, 0x384fbdbd, 0x4c11db70, 0x48d0c6c7,
    0x4593e01e, 0x4152fda9, 0x5f15adac, 0x5bd4b01b, 0x569796c2, 0x52568b75, 0x6a1936c8, 0x6ed82b7f, 0x639b0da6,
    0x675a1011, 0x791d4014, 0x7ddc5da3, 0x709f7b7a, 0x745e66cd, 0x9823b6e0, 0x9ce2ab57, 0x91a18d8e, 0x95609039,
    0x8b27c03c, 0x8fe6dd8b, 0x82a5fb52, 0x8664e6e5, 0xbe2b5b58, 0xbaea46ef, 0xb7a96036, 0xb3687d81, 0xad2f2d84,
    0xa9ee3033, 0xa4ad16ea, 0xa06c0b5d, 0xd4326d90, 0xd0f37027, 0xddb056fe, 0xd9714b49, 0xc7361b4c, 0xc3f706fb,
    0xceb42022, 0xca753d95, 0xf23a8028, 0xf6fb9d9f, 0xfbb8bb46, 0xff79a6f1, 0xe13ef6f4, 0xe5ffeb43, 0xe8bccd9a,
    0xec7dd02d, 0x34867077, 0x30476dc0, 0x3d044b19, 0x39c556ae, 0x278206ab, 0x23431b1c, 0x2e003dc5, 0x2ac12072,
    0x128e9dcf, 0x164f8078, 0x1b0ca6a1, 0x1fcdbb16, 0x018aeb13, 0x054bf6a4, 0x0808d07d, 0x0cc9cdca, 0x7897ab07,
    0x7c56b6b0, 0x71159069, 0x75d48dde, 0x6b93dddb, 0x6f52c06c, 0x6211e6b5, 0x66d0fb02, 0x5e9f46bf, 0x5a5e5b08,
    0x571d7dd1, 0x53dc6066, 0x4d9b3063, 0x495a2dd4, 0x44190b0d, 0x40d816ba, 0xaca5c697, 0xa864db20, 0xa527fdf9,
    0xa1e6e04e, 0xbfa1b04b, 0xbb60adfc, 0xb6238b25, 0xb2e29692, 0x8aad2b2f, 0x8e6c3698, 0x832f1041, 0x87ee0df6,
    0x99a95df3, 0x9d684044, 0x902b669d, 0x94ea7b2a, 0xe0b41de7, 0xe4750050, 0xe9362689, 0xedf73b3e, 0xf3b06b3b,
    0xf771768c, 0xfa325055, 0xfef34de2, 0xc6bcf05f, 0xc27dede8, 0xcf3ecb31, 0xcbffd686, 0xd5b88683, 0xd1799b34,
    0xdc3abded, 0xd8fba05a, 0x690ce0ee, 0x6dcdfd59, 0x608edb80, 0x644fc637, 0x7a089632, 0x7ec98b85, 0x738aad5c,
    0x774bb0eb, 0x4f040d56, 0x4bc510e1, 0x46863638, 0x42472b8f, 0x5c007b8a, 0x58c1663d, 0x558240e4, 0x51435d53,
    0x251d3b9e, 0x21dc2629, 0x2c9f00f0, 0x285e1d47, 0x36194d42, 0x32d850f5, 0x3f9b762c, 0x3b5a6b9b, 0x0315d626,
    0x07d4cb91, 0x0a97ed48, 0x0e56f0ff, 0x1011a0fa, 0x14d0bd4d, 0x19939b94, 0x1d528623, 0xf12f560e, 0xf5ee4bb9,
    0xf8ad6d60, 0xfc6c70d7, 0xe22b20d2, 0xe6ea3d65, 0xeba91bbc, 0xef68060b, 0xd727bbb6, 0xd3e6a601, 0xdea580d8,
    0xda649d6f, 0xc423cd6a, 0xc0e2d0dd, 0xcda1f604, 0xc960ebb3, 0xbd3e8d7e, 0xb9ff90c9, 0xb4bcb610, 0xb07daba7,
    0xae3afba2, 0xaafbe615, 0xa7b8c0cc, 0xa379dd7b, 0x9b3660c6, 0x9ff77d71, 0x92b45ba8, 0x9675461f, 0x8832161a,
    0x8cf30bad, 0x81b02d74, 0x857130c3, 0x5d8a9099, 0x594b8d2e, 0x5408abf7, 0x50c9b640, 0x4e8ee645, 0x4a4ffbf2,
    0x470cdd2b, 0x43cdc09c, 0x7b827d21, 0x7f436096, 0x7200464f, 0x76c15bf8, 0x68860bfd, 0x6c47164a, 0x61043093,
    0x65c52d24, 0x119b4be9, 0x155a565e, 0x18197087, 0x1cd86d30, 0x029f3d35, 0x065e2082, 0x0b1d065b, 0x0fdc1bec,
    0x3793a651, 0x3352bbe6, 0x3e119d3f, 0x3ad08088, 0x2497d08d, 0x2056cd3a, 0x2d15ebe3, 0x29d4f654, 0xc5a92679,
    0xc1683bce, 0xcc2b1d17, 0xc8ea00a0, 0xd6ad50a5, 0xd26c4d12, 0xdf2f6bcb, 0xdbee767c, 0xe3a1cbc1, 0xe760d676,
    0xea23f0af, 0xeee2ed18, 0xf0a5bd1d, 0xf464a0aa, 0xf9278673, 0xfde69bc4, 0x89b8fd09, 0x8d79e0be, 0x803ac667,
    0x84fbdbd0, 0x9abc8bd5, 0x9e7d9662, 0x933eb0bb, 0x97ffad0c, 0xafb010b1, 0xab710d06, 0xa6322bdf, 0xa2f33668,
    0xbcb4666d, 0xb8757bda, 0xb5365d03, 0xb1f740b4,
];

fn at<T: Copy>(array: &[T], index: i32) -> Result<T> {
    usize::try_from(index).ok().and_then(|i| array.get(i)).copied().ok_or(Corrupt)
}

fn slot<T>(array: &mut [T], index: i32) -> Result<&mut T> {
    usize::try_from(index).ok().and_then(|i| array.get_mut(i)).ok_or(Corrupt)
}

fn check_bounds(check_val: i32, limit_exclusive: i32) -> Result<()> {
    if check_val < 0 || check_val >= limit_exclusive { Err(Corrupt) } else { Ok(()) }
}

/// `utils.BitInputStream`, big-endian.
struct BitInputStream<'a> {
    input: &'a [u8],
    at: usize,
    bits_cached: i64,
    bits_cached_size: i32,
}

impl BitInputStream<'_> {
    fn read(&mut self) -> i64 {
        match self.input.get(self.at) {
            Some(&b) => {
                self.at += 1;
                b as i64
            }
            None => -1,
        }
    }

    fn mask(count: i32) -> i64 {
        ((1u64 << count) - 1) as i64
    }

    /// The next `count` bits; -1 at the end of the input.
    fn read_bits(&mut self, count: i32) -> Result<i64> {
        if !(0..=63).contains(&count) {
            return Err(Corrupt);
        }
        while self.bits_cached_size < count && self.bits_cached_size < 57 {
            let next_byte = self.read();
            if next_byte < 0 {
                return Ok(-1);
            }
            self.bits_cached = self.bits_cached.wrapping_shl(8);
            self.bits_cached |= next_byte;
            self.bits_cached_size += 8;
        }
        if self.bits_cached_size < count {
            let bits_to_add_count = count - self.bits_cached_size;
            let overflow_bits = 8 - bits_to_add_count;
            let next_byte = self.read();
            if next_byte < 0 {
                return Ok(next_byte);
            }
            self.bits_cached = self.bits_cached.wrapping_shl(bits_to_add_count as u32);
            let bits_to_add =
                ((next_byte as u64) >> (overflow_bits as u32 & 63)) as i64 & at(&MASKS, bits_to_add_count)?;
            self.bits_cached |= bits_to_add;
            let overflow = next_byte & at(&MASKS, overflow_bits)?;
            let bits_out = self.bits_cached & Self::mask(count);
            self.bits_cached = overflow;
            self.bits_cached_size = overflow_bits;
            return Ok(bits_out);
        }
        let bits_out = (self.bits_cached >> (self.bits_cached_size - count)) & Self::mask(count);
        self.bits_cached_size -= count;
        Ok(bits_out)
    }

    fn bs_r(&mut self, n: i32) -> Result<i32> {
        let thech = self.read_bits(n)?;
        if thech < 0 {
            return Err(Corrupt);
        }
        Ok(thech as i32)
    }

    fn bs_get_bit(&mut self) -> Result<bool> {
        Ok(self.bs_r(1)? != 0)
    }

    fn bs_get_u_byte(&mut self) -> Result<u16> {
        Ok(self.bs_r(8)? as u16)
    }

    fn bs_get_int(&mut self) -> Result<i32> {
        self.bs_r(32)
    }
}

/// `BitInputStream.MASKS`.
const MASKS: [i64; 64] = {
    let mut masks = [0i64; 64];
    let mut i = 1;
    while i < 64 {
        masks[i] = (masks[i - 1] << 1) + 1;
        i += 1;
    }
    masks
};

struct Data {
    in_use: [bool; 256],
    seq_to_unseq: [u8; 256],
    selector: Vec<u8>,
    selector_mtf: Vec<u8>,
    unzftab: [i32; 256],
    limit: Vec<Vec<i32>>,
    base: Vec<Vec<i32>>,
    perm: Vec<Vec<i32>>,
    min_lens: [i32; N_GROUPS as usize],
    cftab: [i32; 257],
    yy: [u16; 256],
    len: Vec<Vec<u16>>,
    pos: [u8; N_GROUPS as usize],
    tt: Option<Vec<i32>>,
    ll8: Vec<u8>,
}

impl Data {
    fn new(block_size_100k: i32) -> Data {
        let tables = || vec![vec![0i32; MAX_ALPHA_SIZE as usize]; N_GROUPS as usize];
        Data {
            in_use: [false; 256],
            seq_to_unseq: [0; 256],
            selector: vec![0; MAX_SELECTORS as usize],
            selector_mtf: vec![0; MAX_SELECTORS as usize],
            unzftab: [0; 256],
            limit: tables(),
            base: tables(),
            perm: tables(),
            min_lens: [0; N_GROUPS as usize],
            cftab: [0; 257],
            yy: [0; 256],
            len: vec![vec![0u16; MAX_ALPHA_SIZE as usize]; N_GROUPS as usize],
            pos: [0; N_GROUPS as usize],
            tt: None,
            ll8: vec![0; (block_size_100k * BASEBLOCKSIZE) as usize],
        }
    }

    fn init_tt(&mut self, length: i32) -> Result<()> {
        let length = usize::try_from(length).map_err(|_| Corrupt)?;
        if self.tt.as_ref().is_none_or(|tt| tt.len() < length) {
            self.tt = Some(vec![0; length]);
        }
        Ok(())
    }

    fn tt(&self) -> Result<&[i32]> {
        self.tt.as_deref().ok_or(Corrupt)
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum State {
    Eof,
    StartBlock,
    RandPartA,
    RandPartB,
    RandPartC,
    NoRandPartA,
    NoRandPartB,
    NoRandPartC,
}

struct BZip2CompressorInputStream<'a> {
    last: i32,
    orig_ptr: i32,
    block_size_100k: i32,
    block_randomised: bool,
    global_crc: i32,
    n_in_use: i32,
    bin: BitInputStream<'a>,
    current_state: State,
    stored_block_crc: i32,
    stored_combined_crc: i32,
    computed_block_crc: i32,
    computed_combined_crc: i32,
    su_count: i32,
    su_ch2: i32,
    su_ch_prev: i32,
    su_i2: i32,
    su_j2: i32,
    su_r_n_to_go: i32,
    su_r_t_pos: i32,
    su_t_pos: i32,
    su_z: u16,
    data: Option<Data>,
}

impl<'a> BZip2CompressorInputStream<'a> {
    fn new(input: &'a [u8]) -> Result<BZip2CompressorInputStream<'a>> {
        let mut s = BZip2CompressorInputStream {
            last: 0,
            orig_ptr: 0,
            block_size_100k: 0,
            block_randomised: false,
            global_crc: 0,
            n_in_use: 0,
            bin: BitInputStream { input, at: 0, bits_cached: 0, bits_cached_size: 0 },
            current_state: State::StartBlock,
            stored_block_crc: 0,
            stored_combined_crc: 0,
            computed_block_crc: 0,
            computed_combined_crc: 0,
            su_count: 0,
            su_ch2: 0,
            su_ch_prev: 0,
            su_i2: 0,
            su_j2: 0,
            su_r_n_to_go: 0,
            su_r_t_pos: 0,
            su_t_pos: 0,
            su_z: 0,
            data: None,
        };
        s.global_crc = -1;
        s.init()?;
        s.init_block()?;
        Ok(s)
    }

    fn update_crc(&mut self, in_ch: i32) {
        let mut temp = (self.global_crc >> 24) ^ in_ch;
        if temp < 0 {
            temp += 256;
        }
        // A byte, so the index is one of the table's.
        self.global_crc = (self.global_crc << 8) ^ CRC32_TABLE[(temp & 0xff) as usize] as i32;
    }

    fn data(&mut self) -> Result<&mut Data> {
        self.data.as_mut().ok_or(Corrupt)
    }

    fn make_maps(&mut self) -> Result<()> {
        let data = self.data()?;
        let mut n_in_use_shadow = 0;
        for i in 0..256 {
            if data.in_use[i] {
                data.seq_to_unseq[n_in_use_shadow] = i as u8;
                n_in_use_shadow += 1;
            }
        }
        self.n_in_use = n_in_use_shadow as i32;
        Ok(())
    }

    fn read0(&mut self) -> Result<i32> {
        match self.current_state {
            State::Eof => Ok(-1),
            State::StartBlock => self.setup_block(),
            State::RandPartA => Err(Corrupt),
            State::RandPartB => self.setup_rand_part_b(),
            State::RandPartC => self.setup_rand_part_c(),
            State::NoRandPartA => Err(Corrupt),
            State::NoRandPartB => self.setup_no_rand_part_b(),
            State::NoRandPartC => self.setup_no_rand_part_c(),
        }
    }

    fn read_next_byte(&mut self) -> Result<i32> {
        Ok(self.bin.read_bits(8)? as i32)
    }

    fn init(&mut self) -> Result<()> {
        let magic0 = self.read_next_byte()?;
        let magic1 = self.read_next_byte()?;
        let magic2 = self.read_next_byte()?;
        if magic0 != b'B' as i32 || magic1 != b'Z' as i32 || magic2 != b'h' as i32 {
            return Err(Corrupt);
        }
        let block_size = self.read_next_byte()?;
        if block_size < b'1' as i32 || block_size > b'9' as i32 {
            return Err(Corrupt);
        }
        self.block_size_100k = block_size - b'0' as i32;
        self.computed_combined_crc = 0;
        Ok(())
    }

    fn init_block(&mut self) -> Result<()> {
        let mut magic = [0u16; 6];
        for m in &mut magic {
            *m = self.bin.bs_get_u_byte()?;
        }
        if magic == [0x17, 0x72, 0x45, 0x38, 0x50, 0x90] {
            // Streams are not concatenated, so the end of one is the end.
            return self.complete();
        }
        if magic != [0x31, 0x41, 0x59, 0x26, 0x53, 0x59] {
            self.current_state = State::Eof;
            return Err(Corrupt);
        }
        self.stored_block_crc = self.bin.bs_get_int()?;
        self.block_randomised = self.bin.bs_r(1)? == 1;
        if self.data.is_none() {
            self.data = Some(Data::new(self.block_size_100k));
        }
        self.get_and_move_to_front_decode()?;
        self.global_crc = -1;
        self.current_state = State::StartBlock;
        Ok(())
    }

    fn end_block(&mut self) -> Result<()> {
        self.computed_block_crc = !self.global_crc;
        if self.stored_block_crc != self.computed_block_crc {
            return Err(Corrupt);
        }
        self.computed_combined_crc = self.computed_combined_crc.rotate_left(1);
        self.computed_combined_crc ^= self.computed_block_crc;
        Ok(())
    }

    fn complete(&mut self) -> Result<()> {
        self.stored_combined_crc = self.bin.bs_get_int()?;
        self.current_state = State::Eof;
        self.data = None;
        if self.stored_combined_crc != self.computed_combined_crc {
            return Err(Corrupt);
        }
        Ok(())
    }

    fn hb_create_decode_tables(
        limit: &mut [i32],
        base: &mut [i32],
        perm: &mut [i32],
        length: &[u16],
        min_len: i32,
        max_len: i32,
        alpha_size: i32,
    ) -> Result<()> {
        let mut pp = 0;
        let mut i = min_len;
        while i <= max_len {
            for j in 0..alpha_size {
                if at(length, j)? as i32 == i {
                    *slot(perm, pp)? = j;
                    pp += 1;
                }
            }
            i += 1;
        }
        let mut i = MAX_CODE_LEN;
        loop {
            i -= 1;
            if i <= 0 {
                break;
            }
            *slot(base, i)? = 0;
            *slot(limit, i)? = 0;
        }
        for i in 0..alpha_size {
            let l = at(length, i)? as i32;
            check_bounds(l, MAX_ALPHA_SIZE)?;
            let b = slot(base, l + 1)?;
            *b = b.wrapping_add(1);
        }
        let mut b = at(base, 0)?;
        for i in 1..MAX_CODE_LEN {
            b = b.wrapping_add(at(base, i)?);
            *slot(base, i)? = b;
        }
        let mut i = min_len;
        let mut vec = 0i32;
        let mut b = at(base, i)?;
        while i <= max_len {
            let nb = at(base, i + 1)?;
            vec = vec.wrapping_add(nb.wrapping_sub(b));
            b = nb;
            *slot(limit, i)? = vec.wrapping_sub(1);
            vec = vec.wrapping_shl(1);
            i += 1;
        }
        let mut i = min_len + 1;
        while i <= max_len {
            let v = (at(limit, i - 1)?.wrapping_add(1)).wrapping_shl(1).wrapping_sub(at(base, i)?);
            *slot(base, i)? = v;
            i += 1;
        }
        Ok(())
    }

    fn recv_decoding_tables(&mut self) -> Result<()> {
        let mut in_use16 = 0;
        for i in 0..16 {
            if self.bin.bs_get_bit()? {
                in_use16 |= 1 << i;
            }
        }
        self.data()?.in_use.fill(false);
        for i in 0..16 {
            if (in_use16 & (1 << i)) != 0 {
                let i16 = i << 4;
                for j in 0..16 {
                    if self.bin.bs_get_bit()? {
                        self.data()?.in_use[i16 + j] = true;
                    }
                }
            }
        }
        self.make_maps()?;
        let alpha_size = self.n_in_use + 2;
        let n_groups = self.bin.bs_r(3)?;
        let n_selectors = self.bin.bs_r(15)?;
        check_bounds(alpha_size, MAX_ALPHA_SIZE + 1)?;
        check_bounds(n_groups, N_GROUPS + 1)?;
        check_bounds(n_selectors, MAX_SELECTORS + 1)?;
        for i in 0..n_selectors {
            let mut j = 0i32;
            while self.bin.bs_get_bit()? {
                j = j.wrapping_add(1);
            }
            *slot(&mut self.data()?.selector_mtf, i)? = j as u8;
        }
        let data = self.data.as_mut().ok_or(Corrupt)?;
        let mut v = n_groups;
        loop {
            v -= 1;
            if v < 0 {
                break;
            }
            *slot(&mut data.pos, v)? = v as u8;
        }
        for i in 0..n_selectors {
            let mut v = at(&data.selector_mtf, i)? as i32;
            check_bounds(v, N_GROUPS)?;
            let tmp = at(&data.pos, v)?;
            while v > 0 {
                data.pos[v as usize] = data.pos[v as usize - 1];
                v -= 1;
            }
            data.pos[0] = tmp;
            *slot(&mut data.selector, i)? = tmp;
        }
        for t in 0..n_groups {
            let mut curr = self.bin.bs_r(5)?;
            for i in 0..alpha_size {
                while self.bin.bs_get_bit()? {
                    curr = curr.wrapping_add(if self.bin.bs_get_bit()? { -1 } else { 1 });
                }
                let data = self.data.as_mut().ok_or(Corrupt)?;
                *slot(slot(&mut data.len, t)?, i)? = curr as u16;
            }
        }
        self.create_huffman_decoding_tables(alpha_size, n_groups)
    }

    fn create_huffman_decoding_tables(&mut self, alpha_size: i32, n_groups: i32) -> Result<()> {
        let data = self.data.as_mut().ok_or(Corrupt)?;
        for t in 0..n_groups {
            let mut min_len = 32;
            let mut max_len = 0;
            let len_t = slot(&mut data.len, t)?;
            let mut i = alpha_size;
            loop {
                i -= 1;
                if i < 0 {
                    break;
                }
                let lent = at(len_t, i)? as i32;
                if lent > max_len {
                    max_len = lent;
                }
                if lent < min_len {
                    min_len = lent;
                }
            }
            let t = t as usize;
            Self::hb_create_decode_tables(
                data.limit.get_mut(t).ok_or(Corrupt)?,
                data.base.get_mut(t).ok_or(Corrupt)?,
                data.perm.get_mut(t).ok_or(Corrupt)?,
                data.len.get(t).ok_or(Corrupt)?,
                min_len,
                max_len,
                alpha_size,
            )?;
            data.min_lens[t] = min_len;
        }
        Ok(())
    }

    /// The next symbol of the block, by the tables of group `zt`.
    fn next_symbol(&mut self, zt: i32) -> Result<i32> {
        let data = self.data.as_ref().ok_or(Corrupt)?;
        let limit_zt = data.limit.get(zt as usize).ok_or(Corrupt)?;
        let mut zn = at(&data.min_lens, zt)?;
        check_bounds(zn, MAX_ALPHA_SIZE)?;
        let mut zvec = self.bin.bs_r(zn)?;
        while zvec > at(limit_zt, zn)? {
            zn += 1;
            check_bounds(zn, MAX_ALPHA_SIZE)?;
            zvec = zvec.wrapping_shl(1) | self.bin.bs_r(1)?;
        }
        let tmp = zvec.wrapping_sub(at(data.base.get(zt as usize).ok_or(Corrupt)?, zn)?);
        check_bounds(tmp, MAX_ALPHA_SIZE)?;
        at(data.perm.get(zt as usize).ok_or(Corrupt)?, tmp)
    }

    fn get_and_move_to_front_decode(&mut self) -> Result<()> {
        self.orig_ptr = self.bin.bs_r(24)?;
        self.recv_decoding_tables()?;
        let limit_last = self.block_size_100k * 100000;
        {
            let data = self.data()?;
            let mut i = 256;
            while i > 0 {
                i -= 1;
                data.yy[i] = i as u16;
                data.unzftab[i] = 0;
            }
        }
        let mut group_no = 0i32;
        let mut group_pos = G_SIZE - 1;
        let eob = self.n_in_use + 1;
        let zt0 = at(&self.data()?.selector, 0)? as i32;
        check_bounds(zt0, N_GROUPS)?;
        let mut next_sym = self.next_symbol(zt0)?;
        let mut last_shadow = -1i32;
        let mut zt = at(&self.data()?.selector, group_no)? as i32;
        check_bounds(zt, N_GROUPS)?;
        while next_sym != eob {
            if next_sym == RUNA || next_sym == RUNB {
                let mut s = -1i32;
                let mut n = 1i32;
                loop {
                    if next_sym == RUNA {
                        s = s.wrapping_add(n);
                    } else if next_sym == RUNB {
                        s = s.wrapping_add(n.wrapping_shl(1));
                    } else {
                        break;
                    }
                    if group_pos == 0 {
                        group_pos = G_SIZE - 1;
                        group_no += 1;
                        check_bounds(group_no, MAX_SELECTORS)?;
                        zt = at(&self.data()?.selector, group_no)? as i32;
                        check_bounds(zt, N_GROUPS)?;
                    } else {
                        group_pos -= 1;
                    }
                    next_sym = self.next_symbol(zt)?;
                    n = n.wrapping_shl(1);
                }
                let data = self.data.as_mut().ok_or(Corrupt)?;
                let yy0 = data.yy[0] as i32;
                check_bounds(yy0, 256)?;
                let ch = at(&data.seq_to_unseq, yy0)?;
                let count = &mut data.unzftab[ch as usize];
                *count = count.wrapping_add(s.wrapping_add(1));
                last_shadow = last_shadow.wrapping_add(1);
                let from = last_shadow;
                last_shadow = last_shadow.wrapping_add(s);
                // Arrays.fill checks its range before it writes.
                let to = last_shadow.wrapping_add(1);
                if from > to || from < 0 || to as usize > data.ll8.len() {
                    return Err(Corrupt);
                }
                data.ll8[from as usize..to as usize].fill(ch);
                if last_shadow >= limit_last {
                    return Err(Corrupt);
                }
            } else {
                last_shadow += 1;
                if last_shadow >= limit_last {
                    return Err(Corrupt);
                }
                check_bounds(next_sym, 256 + 1)?;
                let data = self.data.as_mut().ok_or(Corrupt)?;
                let tmp = at(&data.yy, next_sym - 1)?;
                check_bounds(tmp as i32, 256)?;
                let unseq = at(&data.seq_to_unseq, tmp as i32)?;
                let count = &mut data.unzftab[unseq as usize];
                *count = count.wrapping_add(1);
                *slot(&mut data.ll8, last_shadow)? = unseq;
                data.yy.copy_within(0..(next_sym - 1) as usize, 1);
                data.yy[0] = tmp;
                if group_pos == 0 {
                    group_pos = G_SIZE - 1;
                    group_no += 1;
                    check_bounds(group_no, MAX_SELECTORS)?;
                    zt = at(&data.selector, group_no)? as i32;
                    check_bounds(zt, N_GROUPS)?;
                } else {
                    group_pos -= 1;
                }
                next_sym = self.next_symbol(zt)?;
            }
        }
        self.last = last_shadow;
        Ok(())
    }

    fn setup_block(&mut self) -> Result<i32> {
        if self.current_state == State::Eof || self.data.is_none() {
            return Ok(-1);
        }
        let last = self.last;
        let orig_ptr = self.orig_ptr;
        let data = self.data.as_mut().ok_or(Corrupt)?;
        let tt_len = last + 1;
        data.init_tt(tt_len)?;
        data.cftab[0] = 0;
        data.cftab[1..257].copy_from_slice(&data.unzftab);
        let mut c = data.cftab[0];
        for i in 1..=256 {
            c = c.wrapping_add(data.cftab[i]);
            data.cftab[i] = c;
        }
        let tt = data.tt.as_mut().ok_or(Corrupt)?;
        for i in 0..=last {
            let b = at(&data.ll8, i)?;
            let tmp = data.cftab[b as usize];
            data.cftab[b as usize] = tmp.wrapping_add(1);
            check_bounds(tmp, tt_len)?;
            *slot(tt, tmp)? = i;
        }
        if orig_ptr < 0 || orig_ptr as usize >= tt.len() {
            return Err(Corrupt);
        }
        self.su_t_pos = tt[orig_ptr as usize];
        self.su_count = 0;
        self.su_i2 = 0;
        // Not a char and not the end.
        self.su_ch2 = 256;
        if self.block_randomised {
            self.su_r_n_to_go = 0;
            self.su_r_t_pos = 0;
            return self.setup_rand_part_a();
        }
        self.setup_no_rand_part_a()
    }

    fn next_rand(&mut self) -> Result<()> {
        if self.su_r_n_to_go == 0 {
            self.su_r_n_to_go = at(&RNUMS, self.su_r_t_pos)? - 1;
            self.su_r_t_pos += 1;
            if self.su_r_t_pos == 512 {
                self.su_r_t_pos = 0;
            }
        } else {
            self.su_r_n_to_go -= 1;
        }
        Ok(())
    }

    fn setup_rand_part_a(&mut self) -> Result<i32> {
        if self.su_i2 <= self.last {
            self.su_ch_prev = self.su_ch2;
            let data = self.data.as_ref().ok_or(Corrupt)?;
            let mut su_ch2_shadow = at(&data.ll8, self.su_t_pos)? as i32;
            check_bounds(self.su_t_pos, data.tt()?.len() as i32)?;
            self.su_t_pos = at(data.tt()?, self.su_t_pos)?;
            self.next_rand()?;
            su_ch2_shadow ^= if self.su_r_n_to_go == 1 { 1 } else { 0 };
            self.su_ch2 = su_ch2_shadow;
            self.su_i2 += 1;
            self.current_state = State::RandPartB;
            self.update_crc(su_ch2_shadow);
            return Ok(su_ch2_shadow);
        }
        self.end_block()?;
        self.init_block()?;
        self.setup_block()
    }

    fn setup_no_rand_part_a(&mut self) -> Result<i32> {
        if self.su_i2 <= self.last {
            self.su_ch_prev = self.su_ch2;
            let data = self.data.as_ref().ok_or(Corrupt)?;
            let su_ch2_shadow = at(&data.ll8, self.su_t_pos)? as i32;
            self.su_ch2 = su_ch2_shadow;
            check_bounds(self.su_t_pos, data.tt()?.len() as i32)?;
            self.su_t_pos = at(data.tt()?, self.su_t_pos)?;
            self.su_i2 += 1;
            self.current_state = State::NoRandPartB;
            self.update_crc(su_ch2_shadow);
            return Ok(su_ch2_shadow);
        }
        self.current_state = State::NoRandPartA;
        self.end_block()?;
        self.init_block()?;
        self.setup_block()
    }

    fn setup_rand_part_b(&mut self) -> Result<i32> {
        if self.su_ch2 != self.su_ch_prev {
            self.current_state = State::RandPartA;
            self.su_count = 1;
            return self.setup_rand_part_a();
        }
        self.su_count += 1;
        if self.su_count >= 4 {
            let data = self.data.as_ref().ok_or(Corrupt)?;
            self.su_z = at(&data.ll8, self.su_t_pos)? as u16;
            check_bounds(self.su_t_pos, data.tt()?.len() as i32)?;
            self.su_t_pos = at(data.tt()?, self.su_t_pos)?;
            self.next_rand()?;
            self.su_j2 = 0;
            self.current_state = State::RandPartC;
            if self.su_r_n_to_go == 1 {
                self.su_z ^= 1;
            }
            return self.setup_rand_part_c();
        }
        self.current_state = State::RandPartA;
        self.setup_rand_part_a()
    }

    fn setup_rand_part_c(&mut self) -> Result<i32> {
        if self.su_j2 < self.su_z as i32 {
            self.update_crc(self.su_ch2);
            self.su_j2 += 1;
            return Ok(self.su_ch2);
        }
        self.current_state = State::RandPartA;
        self.su_i2 += 1;
        self.su_count = 0;
        self.setup_rand_part_a()
    }

    fn setup_no_rand_part_b(&mut self) -> Result<i32> {
        if self.su_ch2 != self.su_ch_prev {
            self.su_count = 1;
            return self.setup_no_rand_part_a();
        }
        self.su_count += 1;
        if self.su_count >= 4 {
            let data = self.data.as_ref().ok_or(Corrupt)?;
            check_bounds(self.su_t_pos, data.ll8.len() as i32)?;
            self.su_z = at(&data.ll8, self.su_t_pos)? as u16;
            self.su_t_pos = at(data.tt()?, self.su_t_pos)?;
            self.su_j2 = 0;
            return self.setup_no_rand_part_c();
        }
        self.setup_no_rand_part_a()
    }

    fn setup_no_rand_part_c(&mut self) -> Result<i32> {
        if self.su_j2 < self.su_z as i32 {
            let su_ch2_shadow = self.su_ch2;
            self.update_crc(su_ch2_shadow);
            self.su_j2 += 1;
            self.current_state = State::NoRandPartC;
            return Ok(su_ch2_shadow);
        }
        self.su_i2 += 1;
        self.su_count = 0;
        self.setup_no_rand_part_a()
    }
}

/// `new BZip2CompressorInputStream(src).read(dest)`: one read, which fills `dest` or stops at the stream's end, and
/// leaves what it had written when the stream turns out corrupt. A stream longer than `dest` is not read to its end,
/// so nothing after the last byte wanted is checked.
pub fn read(src: &[u8], dest: &mut [u8]) -> Result<()> {
    let mut stream = BZip2CompressorInputStream::new(src)?;
    for out in dest.iter_mut() {
        let b = stream.read0()?;
        if b < 0 {
            break;
        }
        *out = b as u8;
    }
    Ok(())
}
