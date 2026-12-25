//! `orsc.MiscFunctions`: the scene's gradient scanlines.

/// `MiscFunctions.copyBlock4` (MiscFunctions.java:63): a gradient's scanline, a texel for each 4 pixels.
pub(crate) fn copy_block4(
    mut src_step: i32,
    mut val: i32,
    src: &[i32],
    mut src_i: i32,
    mut dest_i: i32,
    dest: &mut [i32],
    negated_count: i32,
) {
    if negated_count < 0 {
        val = src[((0xFF00 & src_i) >> 8) as usize];
        src_step <<= 1;
        src_i += src_step;
        let mut neg_count: i32 = negated_count / 8;
        let mut i: i32;
        i = neg_count;
        while i < 0 {
            let t1 = dest_i as usize;
            dest_i += 1;
            dest[t1] = val;
            let t2 = dest_i as usize;
            dest_i += 1;
            dest[t2] = val;
            val = src[((0xFF00 & src_i) >> 8) as usize];
            src_i += src_step;
            let t3 = dest_i as usize;
            dest_i += 1;
            dest[t3] = val;
            let t4 = dest_i as usize;
            dest_i += 1;
            dest[t4] = val;
            val = src[((src_i & 0xFF00) >> 8) as usize];
            let t5 = dest_i as usize;
            dest_i += 1;
            dest[t5] = val;
            src_i += src_step;
            let t6 = dest_i as usize;
            dest_i += 1;
            dest[t6] = val;
            val = src[((0xFF00 & src_i) >> 8) as usize];
            src_i += src_step;
            let t7 = dest_i as usize;
            dest_i += 1;
            dest[t7] = val;
            let t8 = dest_i as usize;
            dest_i += 1;
            dest[t8] = val;
            val = src[((src_i & 0xFF00) >> 8) as usize];
            src_i += src_step;
            i += 1;
        }
        neg_count = -(negated_count % 8);
        i = 0;
        while neg_count > i {
            let t9 = dest_i as usize;
            dest_i += 1;
            dest[t9] = val;
            if (i & 1) == 1 {
                val = src[((src_i >> 8) & 0xFF) as usize];
                src_i += src_step;
            }
            i += 1;
        }
    }
}

/// `MiscFunctions.copyBlock16` (MiscFunctions.java:111): a gradient's scanline, a texel for each 16 pixels.
pub(crate) fn copy_block16(
    mut val: i32,
    mut src_stride: i32,
    neg_count: i32,
    dest: &mut [i32],
    src: &[i32],
    mut src_head: i32,
    mut dest_head: i32,
) {
    if neg_count < 0 {
        val = src[(255 & (src_head >> 8)) as usize];
        src_stride <<= 2;
        src_head += src_stride;
        let mut neg_cap: i32 = neg_count / 16;
        let mut i: i32 = neg_cap;
        while i < 0 {
            let t10 = dest_head as usize;
            dest_head += 1;
            dest[t10] = val;
            let t11 = dest_head as usize;
            dest_head += 1;
            dest[t11] = val;
            let t12 = dest_head as usize;
            dest_head += 1;
            dest[t12] = val;
            let t13 = dest_head as usize;
            dest_head += 1;
            dest[t13] = val;
            val = src[((src_head & 0xFF00) >> 8) as usize];
            src_head += src_stride;
            let t14 = dest_head as usize;
            dest_head += 1;
            dest[t14] = val;
            let t15 = dest_head as usize;
            dest_head += 1;
            dest[t15] = val;
            let t16 = dest_head as usize;
            dest_head += 1;
            dest[t16] = val;
            let t17 = dest_head as usize;
            dest_head += 1;
            dest[t17] = val;
            val = src[((0xFF00 & src_head) >> 8) as usize];
            let t18 = dest_head as usize;
            dest_head += 1;
            dest[t18] = val;
            src_head += src_stride;
            let t19 = dest_head as usize;
            dest_head += 1;
            dest[t19] = val;
            let t20 = dest_head as usize;
            dest_head += 1;
            dest[t20] = val;
            let t21 = dest_head as usize;
            dest_head += 1;
            dest[t21] = val;
            val = src[(0xFF & (src_head >> 8)) as usize];
            src_head += src_stride;
            let t22 = dest_head as usize;
            dest_head += 1;
            dest[t22] = val;
            let t23 = dest_head as usize;
            dest_head += 1;
            dest[t23] = val;
            let t24 = dest_head as usize;
            dest_head += 1;
            dest[t24] = val;
            let t25 = dest_head as usize;
            dest_head += 1;
            dest[t25] = val;
            val = src[((0xFF00 & src_head) >> 8) as usize];
            src_head += src_stride;
            i += 1;
        }
        neg_cap = -(neg_count % 16);
        let mut var9: i32 = 0;
        while neg_cap > var9 {
            let t26 = dest_head as usize;
            dest_head += 1;
            dest[t26] = val;
            if (3 & var9) == 3 {
                val = src[(255 & (src_head >> 8)) as usize];
                src_head += src_stride;
            }
            var9 += 1;
        }
    }
}
