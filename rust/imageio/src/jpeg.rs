//! `com.sun.imageio.plugins.jpeg.JPEGImageWriter` as JDK 27 runs it for an RGB image with no metadata, no source
//! region, subsampling or band subset, and a param of `MODE_EXPLICIT` and a quality: a baseline JFIF file, YCbCr at
//! 4:2:0, its quantisation tables the standard ones scaled by the quality, the standard Huffman tables, no restart
//! interval. The JDK's own copy of the Independent JPEG Group's library, release 6b (`libjavajpeg`), does the encoding;
//! its compression path for that case is translated here, each part cited at the `jdk-27-ga` tag: the colour
//! conversion (`jccolor.c`), the preprocessing controller (`jcprepct.c`) and downsampling (`jcsample.c`), the main
//! and coefficient controllers (`jcmainct.c`, `jccoefct.c`), the integer DCT and quantisation (`jfdctint.c`,
//! `jcdctmgr.c`), the Huffman encoder (`jchuff.c`) and the markers (`jcmarker.c`).
//!
//! This is the Independent JPEG Group's software, altered: translated from C, and cut to the one configuration above
//! (no other colour space, sampling, DCT, entropy coder, restart interval, suspension or memory manager). Its notice:
//!
//! The authors make NO WARRANTY or representation, either express or implied, with respect to this software, its
//! quality, accuracy, merchantability, or fitness for a particular purpose. This software is provided "AS IS", and
//! you, its user, assume the entire risk as to its quality and accuracy.
//!
//! This software is copyright (C) 1991-1998, Thomas G. Lane. All Rights Reserved except as specified below.
//!
//! Permission is hereby granted to use, copy, modify, and distribute this software (or portions thereof) for any
//! purpose, without fee, subject to these conditions: (1) If any part of the source code for this software is
//! distributed, then this README file must be included, with this copyright and no-warranty notice unaltered; and any
//! additions, deletions, or changes to the original files must be clearly indicated in accompanying documentation.
//! (2) If only executable code is distributed, then the accompanying documentation must state that "this software is
//! based in part on the work of the Independent JPEG Group". (3) Permission for use of this software is granted only
//! if the user accepts full responsibility for any undesirable consequences; the authors accept NO LIABILITY for
//! damages of any kind.
//!
//! These conditions apply to any software derived from or based on the IJG code, not just to the unmodified library.

use crate::{Image, Raster};

const DCTSIZE: usize = 8;
const DCTSIZE2: usize = 64;
const CENTERJSAMPLE: i32 = 128;

/// The JPEG writer's bytes for `image`, an `INT_RGB` or `3BYTE_BGR` one, given a param of `MODE_EXPLICIT` and
/// `quality` (0 to 1), as `CardEncoder.jpeg` asks for them. Each side at most 65535 pixels.
pub fn jpeg(image: &Image, quality: f32) -> Vec<u8> {
    image.check();
    assert!(
        matches!(image.raster, Raster::IntRgb(_) | Raster::ThreeByteBgr(_)),
        "the JPEG writer is translated for opaque RGB images only"
    );
    assert!((0.0..=1.0).contains(&quality), "a compression quality of {quality}");
    // jcmarker.c:290-293.
    assert!(image.width <= 65535 && image.height <= 65535, "a JPEG of {}x{}", image.width, image.height);

    // JPEGImageWriter.java:596-602.
    let scale = linear_quality(quality);
    let quant = [scaled(&K1_LUMINANCE, scale), scaled(&K2_CHROMINANCE, scale)];
    let mut c = Compressor::new(image.width, image.height, quant);

    // jcinit.c:76 writes SOI in jpeg_start_compress (imageioJPEG.c:2961), with no JFIF marker of its own
    // (imageioJPEG.c:2848); then the writer's metadata writes its JFIF segment (imageioJPEG.c:2963-2972,
    // JPEGMetadata.java:2379-2411, of which only the JFIF segment writes anything).
    c.out.extend_from_slice(&[0xFF, 0xD8]);
    write_jfif(&mut c.out);
    // jcmaster.c:493-498, at the first jpeg_write_scanlines (jcapistd.c:103-104).
    c.write_frame_header();
    c.write_scan_header();

    // imageioJPEG.c:2980-3032: one scanline a call, its pixels red, green, blue.
    let mut row = vec![0u8; image.width * 3];
    for y in 0..image.height {
        for (x, px) in row.as_chunks_mut::<3>().0.iter_mut().enumerate() {
            px.copy_from_slice(&image.rgba(y * image.width + x)[..3]);
        }
        c.process_data_simple_main(&row);
    }
    // jcapimin.c:160-181: the pass's end flushes the bits, then EOI.
    c.flush_bits();
    c.out.extend_from_slice(&[0xFF, 0xD9]);
    c.out
}

/// `JPEG.convertToLinearQuality`, `JPEG.java:273-290`.
fn linear_quality(quality: f32) -> f32 {
    let q = if quality <= 0.0 { 0.01 } else { quality.min(1.0) };
    if q < 0.5 { 0.5 / q } else { 2.0 - q * 2.0 }
}

/// `JPEGQTable.getScaledInstance(scale, true)`, `JPEGQTable.java:177-192`: natural order.
fn scaled(table: &[u16; DCTSIZE2], scale: f32) -> [u16; DCTSIZE2] {
    table.map(|q| ((q as f32 * scale + 0.5) as i32).clamp(1, 255) as u16)
}

/// `JPEGQTable.java:44-53`, table K.1.
const K1_LUMINANCE: [u16; DCTSIZE2] = [
    16, 11, 10, 16, 24, 40, 51, 61, 12, 12, 14, 19, 26, 58, 60, 55, 14, 13, 16, 24, 40, 57, 69, 56, 14, 17, 22, 29, 51,
    87, 80, 62, 18, 22, 37, 56, 68, 109, 103, 77, 24, 35, 55, 64, 81, 104, 113, 92, 49, 64, 78, 87, 103, 121, 120, 101,
    72, 92, 95, 98, 112, 100, 103, 99,
];

/// `JPEGQTable.java:66-75`, table K.2.
const K2_CHROMINANCE: [u16; DCTSIZE2] = [
    17, 18, 24, 47, 99, 99, 99, 99, 18, 21, 26, 66, 99, 99, 99, 99, 24, 26, 56, 99, 99, 99, 99, 99, 47, 66, 99, 99, 99,
    99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99,
    99, 99, 99, 99, 99, 99,
];

/// `jpeg_natural_order`, `jutils.c:57-65`: the natural-order position of the i'th coefficient in zigzag order.
const NATURAL_ORDER: [usize; DCTSIZE2] = [
    0, 1, 8, 16, 9, 2, 3, 10, 17, 24, 32, 25, 18, 11, 4, 5, 12, 19, 26, 33, 40, 48, 41, 34, 27, 20, 13, 6, 7, 14, 21,
    28, 35, 42, 49, 56, 57, 50, 43, 36, 29, 22, 15, 23, 30, 37, 44, 51, 58, 59, 52, 45, 38, 31, 39, 46, 53, 60, 61, 54,
    47, 55, 62, 63,
];

/// A Huffman table as a DHT segment holds it: the count of codes of each length 1 to 16, and the symbols.
struct HuffTable {
    bits: [u8; 16],
    values: &'static [u8],
}

/// `JPEG.getDefaultHuffmanTables` (`JPEG.java:305-315`, `JPEGImageWriter.java:950-951`): the tables of
/// `JPEGHuffmanTable.java:46-123`, K.3 to K.6. Index 0 luminance, 1 chrominance.
const DC_TABLES: [HuffTable; 2] = [
    HuffTable {
        bits: [0, 1, 5, 1, 1, 1, 1, 1, 1, 0, 0, 0, 0, 0, 0, 0],
        values: &[0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11],
    },
    HuffTable {
        bits: [0, 3, 1, 1, 1, 1, 1, 1, 1, 1, 1, 0, 0, 0, 0, 0],
        values: &[0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11],
    },
];

const AC_TABLES: [HuffTable; 2] = [
    HuffTable {
        bits: [0, 2, 1, 3, 3, 2, 4, 3, 5, 5, 4, 4, 0, 0, 1, 0x7d],
        values: &[
            0x01, 0x02, 0x03, 0x00, 0x04, 0x11, 0x05, 0x12, 0x21, 0x31, 0x41, 0x06, 0x13, 0x51, 0x61, 0x07, 0x22, 0x71,
            0x14, 0x32, 0x81, 0x91, 0xa1, 0x08, 0x23, 0x42, 0xb1, 0xc1, 0x15, 0x52, 0xd1, 0xf0, 0x24, 0x33, 0x62, 0x72,
            0x82, 0x09, 0x0a, 0x16, 0x17, 0x18, 0x19, 0x1a, 0x25, 0x26, 0x27, 0x28, 0x29, 0x2a, 0x34, 0x35, 0x36, 0x37,
            0x38, 0x39, 0x3a, 0x43, 0x44, 0x45, 0x46, 0x47, 0x48, 0x49, 0x4a, 0x53, 0x54, 0x55, 0x56, 0x57, 0x58, 0x59,
            0x5a, 0x63, 0x64, 0x65, 0x66, 0x67, 0x68, 0x69, 0x6a, 0x73, 0x74, 0x75, 0x76, 0x77, 0x78, 0x79, 0x7a, 0x83,
            0x84, 0x85, 0x86, 0x87, 0x88, 0x89, 0x8a, 0x92, 0x93, 0x94, 0x95, 0x96, 0x97, 0x98, 0x99, 0x9a, 0xa2, 0xa3,
            0xa4, 0xa5, 0xa6, 0xa7, 0xa8, 0xa9, 0xaa, 0xb2, 0xb3, 0xb4, 0xb5, 0xb6, 0xb7, 0xb8, 0xb9, 0xba, 0xc2, 0xc3,
            0xc4, 0xc5, 0xc6, 0xc7, 0xc8, 0xc9, 0xca, 0xd2, 0xd3, 0xd4, 0xd5, 0xd6, 0xd7, 0xd8, 0xd9, 0xda, 0xe1, 0xe2,
            0xe3, 0xe4, 0xe5, 0xe6, 0xe7, 0xe8, 0xe9, 0xea, 0xf1, 0xf2, 0xf3, 0xf4, 0xf5, 0xf6, 0xf7, 0xf8, 0xf9, 0xfa,
        ],
    },
    HuffTable {
        bits: [0, 2, 1, 2, 4, 4, 3, 4, 7, 5, 4, 4, 0, 1, 2, 0x77],
        values: &[
            0x00, 0x01, 0x02, 0x03, 0x11, 0x04, 0x05, 0x21, 0x31, 0x06, 0x12, 0x41, 0x51, 0x07, 0x61, 0x71, 0x13, 0x22,
            0x32, 0x81, 0x08, 0x14, 0x42, 0x91, 0xa1, 0xb1, 0xc1, 0x09, 0x23, 0x33, 0x52, 0xf0, 0x15, 0x62, 0x72, 0xd1,
            0x0a, 0x16, 0x24, 0x34, 0xe1, 0x25, 0xf1, 0x17, 0x18, 0x19, 0x1a, 0x26, 0x27, 0x28, 0x29, 0x2a, 0x35, 0x36,
            0x37, 0x38, 0x39, 0x3a, 0x43, 0x44, 0x45, 0x46, 0x47, 0x48, 0x49, 0x4a, 0x53, 0x54, 0x55, 0x56, 0x57, 0x58,
            0x59, 0x5a, 0x63, 0x64, 0x65, 0x66, 0x67, 0x68, 0x69, 0x6a, 0x73, 0x74, 0x75, 0x76, 0x77, 0x78, 0x79, 0x7a,
            0x82, 0x83, 0x84, 0x85, 0x86, 0x87, 0x88, 0x89, 0x8a, 0x92, 0x93, 0x94, 0x95, 0x96, 0x97, 0x98, 0x99, 0x9a,
            0xa2, 0xa3, 0xa4, 0xa5, 0xa6, 0xa7, 0xa8, 0xa9, 0xaa, 0xb2, 0xb3, 0xb4, 0xb5, 0xb6, 0xb7, 0xb8, 0xb9, 0xba,
            0xc2, 0xc3, 0xc4, 0xc5, 0xc6, 0xc7, 0xc8, 0xc9, 0xca, 0xd2, 0xd3, 0xd4, 0xd5, 0xd6, 0xd7, 0xd8, 0xd9, 0xda,
            0xe2, 0xe3, 0xe4, 0xe5, 0xe6, 0xe7, 0xe8, 0xe9, 0xea, 0xf2, 0xf3, 0xf4, 0xf5, 0xf6, 0xf7, 0xf8, 0xf9, 0xfa,
        ],
    },
];

/// `JFIFMarkerSegment.write`, `JFIFMarkerSegment.java:364-404`, of the default segment (`JFIFMarkerSegment.java:112-121`):
/// version 1.2, an aspect ratio of 1:1, no thumbnail.
fn write_jfif(out: &mut Vec<u8>) {
    out.extend_from_slice(&[0xFF, 0xE0, 0, 16, b'J', b'F', b'I', b'F', 0, 1, 2, 0, 0, 1, 0, 1, 0, 0]);
}

/// `jpeg_make_c_derived_tbl`, `jchuff.c:183-268`: each symbol's code and its length (0 for none).
struct Derived {
    code: [u32; 256],
    size: [u8; 256],
}

impl Derived {
    fn new(table: &HuffTable) -> Derived {
        let mut huffsize = Vec::with_capacity(table.values.len());
        for (l, &n) in table.bits.iter().enumerate() {
            huffsize.extend(std::iter::repeat_n(l as u8 + 1, n as usize));
        }
        let mut d = Derived { code: [0; 256], size: [0; 256] };
        let mut code = 0u32;
        let mut si = huffsize[0];
        let mut p = 0;
        while p < huffsize.len() {
            while p < huffsize.len() && huffsize[p] == si {
                d.code[table.values[p] as usize] = code;
                d.size[table.values[p] as usize] = si;
                p += 1;
                code += 1;
            }
            code <<= 1;
            si += 1;
        }
        d
    }
}

/// A component after `jpeg_set_colorspace(JCS_YCbCr)` (`jcparam.c:436-444`), the JDK's ids, sampling factors and
/// table selectors set over it (`imageioJPEG.c:2856-2862` from `SOFMarkerSegment.java:48-72`, which match), and its
/// sizes per `jcmaster.c:104-114` and `jcmaster.c:362-376`.
struct Component {
    id: u8,
    h: usize,
    v: usize,
    quant: usize,
    table: usize,
    width_in_blocks: usize,
    last_col_width: usize,
    last_row_height: usize,
    /// The preprocessor's conversion buffer: `max_v` rows (`jcprepct.c:351-355`).
    color_buf: Vec<Vec<u8>>,
    /// The main controller's buffer: an iMCU row, `v * DCTSIZE` rows of `width_in_blocks * DCTSIZE` samples.
    main: Vec<Vec<u8>>,
    last_dc: i32,
}

struct Compressor {
    width: usize,
    height: usize,
    max_h: usize,
    max_v: usize,
    comps: Vec<Component>,
    quant: [[u16; DCTSIZE2]; 2],
    dc: [Derived; 2],
    ac: [Derived; 2],
    total_imcu_rows: usize,
    mcus_per_row: usize,
    /// `jccolor.c:101-117`.
    rgb_ycc: Vec<i32>,
    // jcprepct.c's state.
    next_buf_row: usize,
    rows_to_go: usize,
    // jcmainct.c's state.
    cur_imcu_row: usize,
    rowgroup_ctr: usize,
    // jccoefct.c's state.
    imcu_row_num: usize,
    // jchuff.c's state.
    put_buffer: i32,
    put_bits: i32,
    out: Vec<u8>,
}

const R_Y_OFF: usize = 0;
const G_Y_OFF: usize = 256;
const B_Y_OFF: usize = 2 * 256;
const R_CB_OFF: usize = 3 * 256;
const G_CB_OFF: usize = 4 * 256;
const B_CB_OFF: usize = 5 * 256;
const R_CR_OFF: usize = B_CB_OFF;
const G_CR_OFF: usize = 6 * 256;
const B_CR_OFF: usize = 7 * 256;
const SCALEBITS: i32 = 16;

impl Compressor {
    fn new(width: usize, height: usize, quant: [[u16; DCTSIZE2]; 2]) -> Compressor {
        let factors = [(1u8, 2usize, 2usize, 0usize), (2, 1, 1, 1), (3, 1, 1, 1)];
        let max_h = 2;
        let max_v = 2;
        let comps = factors
            .iter()
            .map(|&(id, h, v, t)| {
                let width_in_blocks = (width * h).div_ceil(max_h * DCTSIZE);
                let height_in_blocks = (height * v).div_ceil(max_v * DCTSIZE);
                let last = |n: usize, m: usize| if n.is_multiple_of(m) { m } else { n % m };
                Component {
                    id,
                    h,
                    v,
                    quant: t,
                    table: t,
                    width_in_blocks,
                    last_col_width: last(width_in_blocks, h),
                    last_row_height: last(height_in_blocks, v),
                    color_buf: vec![vec![0; width_in_blocks * DCTSIZE * max_h / h]; max_v],
                    main: vec![vec![0; width_in_blocks * DCTSIZE]; v * DCTSIZE],
                    last_dc: 0,
                }
            })
            .collect();

        const ONE_HALF: i32 = 1 << (SCALEBITS - 1);
        const CBCR_OFFSET: i32 = CENTERJSAMPLE << SCALEBITS;
        let fix = |x: f64| (x * (1i64 << SCALEBITS) as f64 + 0.5) as i32;
        let mut rgb_ycc = vec![0; 8 * 256];
        for i in 0..256 {
            let n = i as i32;
            rgb_ycc[i + R_Y_OFF] = fix(0.29900) * n;
            rgb_ycc[i + G_Y_OFF] = fix(0.58700) * n;
            rgb_ycc[i + B_Y_OFF] = fix(0.11400) * n + ONE_HALF;
            rgb_ycc[i + R_CB_OFF] = -fix(0.16874) * n;
            rgb_ycc[i + G_CB_OFF] = -fix(0.33126) * n;
            rgb_ycc[i + B_CB_OFF] = fix(0.50000) * n + CBCR_OFFSET + ONE_HALF - 1;
            rgb_ycc[i + G_CR_OFF] = -fix(0.41869) * n;
            rgb_ycc[i + B_CR_OFF] = -fix(0.08131) * n;
        }

        Compressor {
            width,
            height,
            max_h,
            max_v,
            comps,
            quant,
            dc: [Derived::new(&DC_TABLES[0]), Derived::new(&DC_TABLES[1])],
            ac: [Derived::new(&AC_TABLES[0]), Derived::new(&AC_TABLES[1])],
            total_imcu_rows: height.div_ceil(max_v * DCTSIZE),
            mcus_per_row: width.div_ceil(max_h * DCTSIZE),
            rgb_ycc,
            next_buf_row: 0,
            rows_to_go: height,
            cur_imcu_row: 0,
            rowgroup_ctr: 0,
            imcu_row_num: 0,
            put_buffer: 0,
            put_bits: 0,
            out: Vec::new(),
        }
    }

    /// `write_frame_header`, `jcmarker.c:498-552`: a DQT a table, then SOF0 (8-bit tables, tables 0 and 1).
    fn write_frame_header(&mut self) {
        let mut sent = [false; 2];
        for ci in 0..self.comps.len() {
            let t = self.comps[ci].quant;
            if !sent[t] {
                // emit_dqt, jcmarker.c:148-185, in zigzag order.
                self.out.extend_from_slice(&[0xFF, 0xDB, 0, 67, t as u8]);
                for &n in &NATURAL_ORDER {
                    self.out.push(self.quant[t][n] as u8);
                }
                sent[t] = true;
            }
        }
        // emit_sof, jcmarker.c:281-308.
        self.out.extend_from_slice(&[0xFF, 0xC0]);
        self.out.extend_from_slice(&((3 * self.comps.len() + 8) as u16).to_be_bytes());
        self.out.push(8);
        self.out.extend_from_slice(&(self.height as u16).to_be_bytes());
        self.out.extend_from_slice(&(self.width as u16).to_be_bytes());
        self.out.push(self.comps.len() as u8);
        for c in &self.comps {
            self.out.extend_from_slice(&[c.id, ((c.h << 4) + c.v) as u8, c.quant as u8]);
        }
    }

    /// `write_scan_header`, `jcmarker.c:555-603`: each component's DC then AC table not yet sent, then SOS.
    fn write_scan_header(&mut self) {
        let mut sent = [false; 2];
        for ci in 0..self.comps.len() {
            let t = self.comps[ci].table;
            if !sent[t] {
                // emit_dht, jcmarker.c:188-224.
                for (class, table) in [(0u8, &DC_TABLES[t]), (0x10, &AC_TABLES[t])] {
                    self.out.extend_from_slice(&[0xFF, 0xC4]);
                    self.out.extend_from_slice(&((table.values.len() + 19) as u16).to_be_bytes());
                    self.out.push(class + t as u8);
                    self.out.extend_from_slice(&table.bits);
                    self.out.extend_from_slice(table.values);
                }
                sent[t] = true;
            }
        }
        // emit_sos, jcmarker.c:312-352.
        self.out.extend_from_slice(&[0xFF, 0xDA]);
        self.out.extend_from_slice(&((2 * self.comps.len() + 6) as u16).to_be_bytes());
        self.out.push(self.comps.len() as u8);
        for c in &self.comps {
            self.out.extend_from_slice(&[c.id, ((c.table << 4) + c.table) as u8]);
        }
        self.out.extend_from_slice(&[0, 63, 0]);
    }

    /// `process_data_simple_main`, `jcmainct.c:117-162`, given one row.
    fn process_data_simple_main(&mut self, row: &[u8]) {
        let mut in_row_ctr = 0;
        while self.cur_imcu_row < self.total_imcu_rows {
            if self.rowgroup_ctr < DCTSIZE {
                self.pre_process_data(row, &mut in_row_ctr);
            }
            if self.rowgroup_ctr != DCTSIZE {
                return;
            }
            self.compress_data();
            self.rowgroup_ctr = 0;
            self.cur_imcu_row += 1;
        }
    }

    /// `pre_process_data`, `jcprepct.c:132-189`, given one row, into the main buffer's `DCTSIZE` row groups.
    fn pre_process_data(&mut self, row: &[u8], in_row_ctr: &mut usize) {
        while *in_row_ctr < 1 && self.rowgroup_ctr < DCTSIZE {
            self.rgb_ycc_convert(row, self.next_buf_row);
            *in_row_ctr += 1;
            self.next_buf_row += 1;
            self.rows_to_go -= 1;
            if self.rows_to_go == 0 && self.next_buf_row < self.max_v {
                for c in &mut self.comps {
                    expand_bottom_edge(&mut c.color_buf, self.width, self.next_buf_row, self.max_v);
                }
                self.next_buf_row = self.max_v;
            }
            if self.next_buf_row == self.max_v {
                self.downsample(self.rowgroup_ctr);
                self.next_buf_row = 0;
                self.rowgroup_ctr += 1;
            }
            if self.rows_to_go == 0 && self.rowgroup_ctr < DCTSIZE {
                for c in &mut self.comps {
                    expand_bottom_edge(
                        &mut c.main,
                        c.width_in_blocks * DCTSIZE,
                        self.rowgroup_ctr * c.v,
                        DCTSIZE * c.v,
                    );
                }
                self.rowgroup_ctr = DCTSIZE;
                break;
            }
        }
    }

    /// `rgb_ycc_convert`, `jccolor.c:134-176`, of one row into the conversion buffers' row `output_row`.
    fn rgb_ycc_convert(&mut self, row: &[u8], output_row: usize) {
        let ctab = &self.rgb_ycc;
        let [y, cb, cr] = &mut self.comps[..] else { unreachable!("three components") };
        let (y, cb, cr) = (&mut y.color_buf[output_row], &mut cb.color_buf[output_row], &mut cr.color_buf[output_row]);
        for (col, &[r, g, b]) in row.as_chunks::<3>().0.iter().enumerate() {
            let (r, g, b) = (r as usize, g as usize, b as usize);
            y[col] = ((ctab[r + R_Y_OFF] + ctab[g + G_Y_OFF] + ctab[b + B_Y_OFF]) >> SCALEBITS) as u8;
            cb[col] = ((ctab[r + R_CB_OFF] + ctab[g + G_CB_OFF] + ctab[b + B_CB_OFF]) >> SCALEBITS) as u8;
            cr[col] = ((ctab[r + R_CR_OFF] + ctab[g + G_CR_OFF] + ctab[b + B_CR_OFF]) >> SCALEBITS) as u8;
        }
    }

    /// `sep_downsample`, `jcsample.c:118-133`, with each component's method of `jcsample.c:487-517`.
    fn downsample(&mut self, out_row_group_index: usize) {
        let (width, max_h, max_v) = (self.width, self.max_h, self.max_v);
        for c in &mut self.comps {
            let out = out_row_group_index * c.v;
            let output_cols = c.width_in_blocks * DCTSIZE;
            if c.h == max_h && c.v == max_v {
                // fullsize_downsample, jcsample.c:191-200.
                for r in 0..max_v {
                    c.main[out + r][..width].copy_from_slice(&c.color_buf[r][..width]);
                }
                expand_right_edge(&mut c.main[out..out + max_v], width, output_cols);
            } else if c.h * 2 == max_h && c.v * 2 == max_v {
                // h2v2_downsample, jcsample.c:253-284.
                expand_right_edge(&mut c.color_buf, width, output_cols * 2);
                for outrow in 0..c.v {
                    let (in0, in1) = (&c.color_buf[2 * outrow], &c.color_buf[2 * outrow + 1]);
                    let outp = &mut c.main[out + outrow];
                    let mut bias = 1;
                    for (outcol, o) in outp[..output_cols].iter_mut().enumerate() {
                        let i = 2 * outcol;
                        let sum = in0[i] as i32 + in0[i + 1] as i32 + in1[i] as i32 + in1[i + 1] as i32;
                        *o = ((sum + bias) >> 2) as u8;
                        bias ^= 3;
                    }
                }
            } else {
                unreachable!("sampling factors {}x{} of {}x{}", c.h, c.v, max_h, max_v);
            }
        }
    }

    /// `compress_data`, `jccoefct.c:147-222`, of an interleaved scan: one MCU row an iMCU row.
    fn compress_data(&mut self) {
        let last_mcu_col = self.mcus_per_row - 1;
        let last_imcu_row = self.total_imcu_rows - 1;
        let blocks_in_mcu: usize = self.comps.iter().map(|c| c.h * c.v).sum();
        let mut mcu = vec![[0i16; DCTSIZE2]; blocks_in_mcu];
        let mut membership = Vec::with_capacity(blocks_in_mcu);
        for (ci, c) in self.comps.iter().enumerate() {
            membership.extend(std::iter::repeat_n(ci, c.h * c.v));
        }
        for mcu_col in 0..=last_mcu_col {
            let mut blkn = 0;
            for ci in 0..self.comps.len() {
                let c = &self.comps[ci];
                let blockcnt = if mcu_col < last_mcu_col { c.h } else { c.last_col_width };
                let xpos = mcu_col * c.h * DCTSIZE;
                let mut ypos = 0;
                for yindex in 0..c.v {
                    if self.imcu_row_num < last_imcu_row || yindex < c.last_row_height {
                        for bi in 0..blockcnt {
                            mcu[blkn + bi] = forward_dct(&c.main, &self.quant[c.quant], ypos, xpos + bi * DCTSIZE);
                        }
                        for bi in blockcnt..c.h {
                            mcu[blkn + bi] = [0; DCTSIZE2];
                            mcu[blkn + bi][0] = mcu[blkn + bi - 1][0];
                        }
                    } else {
                        for bi in 0..c.h {
                            mcu[blkn + bi] = [0; DCTSIZE2];
                            mcu[blkn + bi][0] = mcu[blkn - 1][0];
                        }
                    }
                    blkn += c.h;
                    ypos += DCTSIZE;
                }
            }
            // encode_mcu_huff, jchuff.c:480-529.
            for (block, &ci) in mcu.iter().zip(&membership) {
                let (t, last_dc) = (self.comps[ci].table, self.comps[ci].last_dc);
                self.encode_one_block(block, last_dc, t);
                self.comps[ci].last_dc = block[0] as i32;
            }
        }
        self.imcu_row_num += 1;
    }

    /// `encode_one_block`, `jchuff.c:357-447`.
    fn encode_one_block(&mut self, block: &[i16; DCTSIZE2], last_dc: i32, t: usize) {
        let mut temp = block[0] as i32 - last_dc;
        let mut temp2 = temp;
        if temp < 0 {
            temp = -temp;
            temp2 -= 1;
        }
        let nbits = 32 - temp.leading_zeros() as usize;
        assert!(nbits <= 11, "a DC difference of {} bits", nbits);
        let (code, size) = (self.dc[t].code[nbits], self.dc[t].size[nbits]);
        self.emit_bits(code, size);
        if nbits != 0 {
            self.emit_bits(temp2 as u32, nbits as u8);
        }

        let mut r = 0;
        for &k in &NATURAL_ORDER[1..] {
            let mut temp = block[k] as i32;
            if temp == 0 {
                r += 1;
                continue;
            }
            while r > 15 {
                let (code, size) = (self.ac[t].code[0xF0], self.ac[t].size[0xF0]);
                self.emit_bits(code, size);
                r -= 16;
            }
            let mut temp2 = temp;
            if temp < 0 {
                temp = -temp;
                temp2 -= 1;
            }
            let nbits = 32 - temp.leading_zeros() as usize;
            assert!(nbits <= 10, "an AC coefficient of {} bits", nbits);
            let i = (r << 4) + nbits;
            let (code, size) = (self.ac[t].code[i], self.ac[t].size[i]);
            self.emit_bits(code, size);
            self.emit_bits(temp2 as u32, nbits as u8);
            r = 0;
        }
        if r > 0 {
            let (code, size) = (self.ac[t].code[0], self.ac[t].size[0]);
            self.emit_bits(code, size);
        }
    }

    /// `emit_bits`, `jchuff.c:306-340`: the bits left-justified in the low 24 of the buffer, each full byte out, an
    /// 0xFF followed by a stuffed 0.
    fn emit_bits(&mut self, code: u32, size: u8) {
        assert!(size != 0, "a symbol with no Huffman code");
        let mut put_buffer = (code & ((1u32 << size) - 1)) as i32;
        let mut put_bits = self.put_bits + size as i32;
        put_buffer <<= 24 - put_bits;
        put_buffer |= self.put_buffer;
        while put_bits >= 8 {
            let c = ((put_buffer >> 16) & 0xFF) as u8;
            self.out.push(c);
            if c == 0xFF {
                self.out.push(0);
            }
            put_buffer <<= 8;
            put_bits -= 8;
        }
        self.put_buffer = put_buffer;
        self.put_bits = put_bits;
    }

    /// `flush_bits`, `jchuff.c:344-351`: a partial byte filled with ones.
    fn flush_bits(&mut self) {
        self.emit_bits(0x7F, 7);
        self.put_buffer = 0;
        self.put_bits = 0;
    }
}

/// `expand_right_edge`, `jcsample.c:91-108`.
fn expand_right_edge(rows: &mut [Vec<u8>], input_cols: usize, output_cols: usize) {
    if output_cols > input_cols {
        for row in rows {
            let pixval = row[input_cols - 1];
            row[input_cols..output_cols].fill(pixval);
        }
    }
}

/// `expand_bottom_edge`, `jcprepct.c:110-119`: rows `input_rows` up to `output_rows` copies of the one above them.
fn expand_bottom_edge(rows: &mut [Vec<u8>], num_cols: usize, input_rows: usize, output_rows: usize) {
    let (above, below) = rows.split_at_mut(input_rows);
    let last = &above[input_rows - 1][..num_cols];
    for row in &mut below[..output_rows - input_rows] {
        row[..num_cols].copy_from_slice(last);
    }
}

/// `forward_DCT`, `jcdctmgr.c:184-268`, of one block: its samples less `CENTERJSAMPLE`, `jpeg_fdct_islow`, each
/// coefficient divided by its divisor (`jcdctmgr.c:78-90`: the table's value times 8) rounding half away from zero.
fn forward_dct(rows: &[Vec<u8>], quant: &[u16; DCTSIZE2], start_row: usize, start_col: usize) -> [i16; DCTSIZE2] {
    let mut ws = [0i32; DCTSIZE2];
    for r in 0..DCTSIZE {
        let row = &rows[start_row + r][start_col..start_col + DCTSIZE];
        for c in 0..DCTSIZE {
            ws[r * DCTSIZE + c] = row[c] as i32 - CENTERJSAMPLE;
        }
    }
    fdct_islow(&mut ws);
    let mut out = [0i16; DCTSIZE2];
    for i in 0..DCTSIZE2 {
        let qval = (quant[i] as i32) << 3;
        let temp = ws[i];
        let divide = |a: i32| if a >= qval { a / qval } else { 0 };
        out[i] = if temp < 0 { -divide(-temp + (qval >> 1)) } else { divide(temp + (qval >> 1)) } as i16;
    }
    out
}

const CONST_BITS: i32 = 13;
const PASS1_BITS: i32 = 2;
const FIX_0_298631336: i32 = 2446;
const FIX_0_390180644: i32 = 3196;
const FIX_0_541196100: i32 = 4433;
const FIX_0_765366865: i32 = 6270;
const FIX_0_899976223: i32 = 7373;
const FIX_1_175875602: i32 = 9633;
const FIX_1_501321110: i32 = 12299;
const FIX_1_847759065: i32 = 15137;
const FIX_1_961570560: i32 = 16069;
const FIX_2_053119869: i32 = 16819;
const FIX_2_562915447: i32 = 20995;
const FIX_3_072711026: i32 = 25172;

/// `DESCALE`, `jdct.h:150`: an arithmetic right shift rounding half up.
fn descale(x: i32, n: i32) -> i32 {
    (x + (1 << (n - 1))) >> n
}

/// `jpeg_fdct_islow`, `jfdctint.c:144-285`: rows with results scaled up by `PASS1_BITS`, then columns.
fn fdct_islow(data: &mut [i32; DCTSIZE2]) {
    for pass in 0..2 {
        let (step, stride) = if pass == 0 { (DCTSIZE, 1) } else { (1, DCTSIZE) };
        for ctr in 0..DCTSIZE {
            let base = ctr * step;
            let d = |k: usize| base + k * stride;
            let tmp0 = data[d(0)] + data[d(7)];
            let tmp7 = data[d(0)] - data[d(7)];
            let tmp1 = data[d(1)] + data[d(6)];
            let tmp6 = data[d(1)] - data[d(6)];
            let tmp2 = data[d(2)] + data[d(5)];
            let tmp5 = data[d(2)] - data[d(5)];
            let tmp3 = data[d(3)] + data[d(4)];
            let tmp4 = data[d(3)] - data[d(4)];

            let tmp10 = tmp0 + tmp3;
            let tmp13 = tmp0 - tmp3;
            let tmp11 = tmp1 + tmp2;
            let tmp12 = tmp1 - tmp2;

            let shift = if pass == 0 { CONST_BITS - PASS1_BITS } else { CONST_BITS + PASS1_BITS };
            if pass == 0 {
                data[d(0)] = (tmp10 + tmp11) << PASS1_BITS;
                data[d(4)] = (tmp10 - tmp11) << PASS1_BITS;
            } else {
                data[d(0)] = descale(tmp10 + tmp11, PASS1_BITS);
                data[d(4)] = descale(tmp10 - tmp11, PASS1_BITS);
            }
            let z1 = (tmp12 + tmp13) * FIX_0_541196100;
            data[d(2)] = descale(z1 + tmp13 * FIX_0_765366865, shift);
            data[d(6)] = descale(z1 + tmp12 * -FIX_1_847759065, shift);

            let z1 = tmp4 + tmp7;
            let z2 = tmp5 + tmp6;
            let z3 = tmp4 + tmp6;
            let z4 = tmp5 + tmp7;
            let z5 = (z3 + z4) * FIX_1_175875602;

            let tmp4 = tmp4 * FIX_0_298631336;
            let tmp5 = tmp5 * FIX_2_053119869;
            let tmp6 = tmp6 * FIX_3_072711026;
            let tmp7 = tmp7 * FIX_1_501321110;
            let z1 = z1 * -FIX_0_899976223;
            let z2 = z2 * -FIX_2_562915447;
            let z3 = z3 * -FIX_1_961570560 + z5;
            let z4 = z4 * -FIX_0_390180644 + z5;

            data[d(7)] = descale(tmp4 + z1 + z3, shift);
            data[d(5)] = descale(tmp5 + z2 + z4, shift);
            data[d(3)] = descale(tmp6 + z2 + z3, shift);
            data[d(1)] = descale(tmp7 + z1 + z4, shift);
        }
    }
}
