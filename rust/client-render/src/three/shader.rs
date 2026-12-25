//! `orsc.graphics.three.Shader`: the scene's textured scanlines, as the client unrolls them. Each takes the texture's
//! perspective-correct coordinates (`u/z`, `v/z`, `1/z` and their steps over 16 pixels) and the shade, in the client's
//! argument order; a translucent one reads the next pixel of the scanline as it writes the current one, as the client's
//! `dest[i++] = f(dest[i])` does.
//!
//! The calls each overload makes to another with arguments that cannot reach it (`Shader.java:33`, `:407`, `:776`) are
//! left out with their guards, which the scene's arguments never take.

use crate::fast_math::ushr;

/// `Shader.shadeScanline` (`wb.S`, Shader.java:9): a scanline of a 128-pixel texture, its zero texels left out.
#[allow(clippy::too_many_arguments)]
pub(crate) fn textured128_masked(
    var0: i32,
    _var1: i32,
    mut var2: i32,
    mut var3: i32,
    var4: &mut [i32],
    mut var5: i32,
    mut var6: i32,
    mut var7: i32,
    mut var8: i32,
    mut var9: i32,
    var10: i32,
    mut var11: i32,
    mut var12: i32,
    var13: i32,
    var14: &[i32],
    var15: i32,
) {
    if var15 > 0 {
        let mut var16: i32 = 0;
        let mut var17: i32 = 0;
        var11 <<= 2;
        if var5 != 0 {
            var17 = (var8 / var5) << 7;
            var16 = (var7 / var5) << 7;
        }
        var16 = var16.clamp(0, 0x3F80);
        let mut var20: i32 = var15;
        while var20 > 0 {
            var7 += var13;
            var3 = var17;
            var5 += var10;
            var2 = var16;
            var8 += var0;
            if var5 != 0 {
                var16 = (var7 / var5) << 7;
                var17 = (var8 / var5) << 7;
            }
            if var16 >= 0 {
                if var16 > 0x3F80 {
                    var16 = 0x3F80;
                }
            } else {
                var16 = 0;
            }
            let var18: i32 = (var16 - var2) >> 4;
            let var19: i32 = (var17 - var3) >> 4;
            let mut var21: i32 = var6 >> 23;
            var2 += 6291456 & var6;
            var6 += var11;
            if var20 < 16 {
                let mut var22: i32 = 0;
                while var20 > var22 {
                    if ({
                        var12 = ushr(var14[((var3 & 0x3F80) + (var2 >> 7)) as usize], var21);
                        var12
                    }) != 0
                    {
                        var4[var9 as usize] = var12;
                    }
                    var9 += 1;
                    var2 += var18;
                    var3 += var19;
                    if (var22 & 3) == 3 {
                        var2 = (var6 & 6291456) + (16383 & var2);
                        var21 = var6 >> 23;
                        var6 += var11;
                    }
                    var22 += 1;
                }
            } else {
                if ({
                    var12 = ushr(var14[((var3 & 0x3F80) + (var2 >> 7)) as usize], var21);
                    var12
                }) != 0
                {
                    var4[var9 as usize] = var12;
                }
                var2 += var18;
                var9 += 1;
                var3 += var19;
                if ({
                    var12 = ushr(var14[((var2 >> 7) + (0x3F80 & var3)) as usize], var21);
                    var12
                }) != 0
                {
                    var4[var9 as usize] = var12;
                }
                var9 += 1;
                var3 += var19;
                var2 += var18;
                if ({
                    var12 = ushr(var14[((var2 >> 7) + (0x3F80 & var3)) as usize], var21);
                    var12
                }) != 0
                {
                    var4[var9 as usize] = var12;
                }
                var9 += 1;
                var3 += var19;
                var2 += var18;
                if ({
                    var12 = ushr(var14[((var2 >> 7) + (var3 & 0x3F80)) as usize], var21);
                    var12
                }) != 0
                {
                    var4[var9 as usize] = var12;
                }
                var2 += var18;
                var3 += var19;
                var9 += 1;
                var21 = var6 >> 23;
                var2 = (var6 & 6291456) + (16383 & var2);
                var6 += var11;
                if ({
                    var12 = ushr(var14[((var3 & 0x3F80) + (var2 >> 7)) as usize], var21);
                    var12
                }) != 0
                {
                    var4[var9 as usize] = var12;
                }
                var2 += var18;
                var9 += 1;
                var3 += var19;
                if ({
                    var12 = ushr(var14[((0x3F80 & var3) + (var2 >> 7)) as usize], var21);
                    var12
                }) != 0
                {
                    var4[var9 as usize] = var12;
                }
                var9 += 1;
                var2 += var18;
                var3 += var19;
                if ({
                    var12 = ushr(var14[((var2 >> 7) + (0x3F80 & var3)) as usize], var21);
                    var12
                }) != 0
                {
                    var4[var9 as usize] = var12;
                }
                var2 += var18;
                var3 += var19;
                var9 += 1;
                if ({
                    var12 = ushr(var14[((var2 >> 7) + (var3 & 0x3F80)) as usize], var21);
                    var12
                }) != 0
                {
                    var4[var9 as usize] = var12;
                }
                var3 += var19;
                var9 += 1;
                var2 += var18;
                var21 = var6 >> 23;
                var2 = (var2 & 16383) + (6291456 & var6);
                if ({
                    var12 = ushr(var14[((var2 >> 7) + (var3 & 0x3F80)) as usize], var21);
                    var12
                }) != 0
                {
                    var4[var9 as usize] = var12;
                }
                var6 += var11;
                var9 += 1;
                var2 += var18;
                var3 += var19;
                if ({
                    var12 = ushr(var14[((var2 >> 7) + (var3 & 0x3F80)) as usize], var21);
                    var12
                }) != 0
                {
                    var4[var9 as usize] = var12;
                }
                var3 += var19;
                var9 += 1;
                var2 += var18;
                if ({
                    var12 = ushr(var14[((0x3F80 & var3) + (var2 >> 7)) as usize], var21);
                    var12
                }) != 0
                {
                    var4[var9 as usize] = var12;
                }
                var3 += var19;
                var2 += var18;
                var9 += 1;
                if ({
                    var12 = ushr(var14[((var2 >> 7) + (var3 & 0x3F80)) as usize], var21);
                    var12
                }) != 0
                {
                    var4[var9 as usize] = var12;
                }
                var2 += var18;
                var3 += var19;
                var9 += 1;
                var2 = (var2 & 16383) + (var6 & 6291456);
                var21 = var6 >> 23;
                if ({
                    var12 = ushr(var14[((var3 & 0x3F80) + (var2 >> 7)) as usize], var21);
                    var12
                }) != 0
                {
                    var4[var9 as usize] = var12;
                }
                var6 += var11;
                var3 += var19;
                var9 += 1;
                var2 += var18;
                if ({
                    var12 = ushr(var14[((var2 >> 7) + (var3 & 0x3F80)) as usize], var21);
                    var12
                }) != 0
                {
                    var4[var9 as usize] = var12;
                }
                var9 += 1;
                var2 += var18;
                var3 += var19;
                if ({
                    var12 = ushr(var14[((var2 >> 7) + (var3 & 0x3F80)) as usize], var21);
                    var12
                }) != 0
                {
                    var4[var9 as usize] = var12;
                }
                var3 += var19;
                var2 += var18;
                var9 += 1;
                if ({
                    var12 = ushr(var14[((0x3F80 & var3) + (var2 >> 7)) as usize], var21);
                    var12
                }) != 0
                {
                    var4[var9 as usize] = var12;
                }
                var9 += 1;
            }
            var20 -= 16;
        }
    }
}

/// `Shader.shadeScanline` (`gb.E`, Shader.java:222): a scanline of a 128-pixel texture.
#[allow(clippy::too_many_arguments)]
pub(crate) fn textured128(
    mut var0: i32,
    var1: i32,
    var2: i32,
    mut var3: i32,
    mut val: i32,
    val_step: i32,
    src: &[i32],
    mut d_h: i32,
    mut var8: i32,
    var9: i32,
    mut high: i32,
    mut low: i32,
    dest: &mut [i32],
    var13: i32,
    var14: i32,
) {
    if var14 > 0 {
        let mut var15: i32 = 0;
        let mut var16: i32 = 0;
        if var3 != 0 {
            low = (var8 / var3) << 7;
            high = (var0 / var3) << 7;
        }
        let mut shift: i32 = 0;
        low = low.clamp(0, 0x3F80);
        if var2 == 50 {
            var3 += var9;
            var0 += var13;
            var8 += var1;
            if var3 != 0 {
                var16 = (var0 / var3) << 7;
                var15 = (var8 / var3) << 7;
            }
            if var15 >= 0 {
                if var15 > 0x3F80 {
                    var15 = 0x3F80;
                }
            } else {
                var15 = 0;
            }
            let mut low_step: i32 = (var15 - low) >> 4;
            let mut high_step: i32 = (var16 - high) >> 4;
            let mut var20: i32;
            var20 = var14 >> 4;
            while var20 > 0 {
                low += val & 6291456;
                shift = val >> 23;
                let t1 = d_h as usize;
                d_h += 1;
                dest[t1] = ushr(src[((0x3F80 & high) + (low >> 7)) as usize], shift);
                val += val_step;
                low += low_step;
                high += high_step;
                let t2 = d_h as usize;
                d_h += 1;
                dest[t2] = ushr(src[((low >> 7) + (0x3F80 & high)) as usize], shift);
                high += high_step;
                low += low_step;
                let t3 = d_h as usize;
                d_h += 1;
                dest[t3] = ushr(src[((low >> 7) + (0x3F80 & high)) as usize], shift);
                high += high_step;
                low += low_step;
                let t4 = d_h as usize;
                d_h += 1;
                dest[t4] = ushr(src[((low >> 7) + (0x3F80 & high)) as usize], shift);
                high += high_step;
                low += low_step;
                low = (6291456 & val) + (16383 & low);
                shift = val >> 23;
                let t5 = d_h as usize;
                d_h += 1;
                dest[t5] = ushr(src[((low >> 7) + (high & 0x3F80)) as usize], shift);
                val += val_step;
                low += low_step;
                high += high_step;
                let t6 = d_h as usize;
                d_h += 1;
                dest[t6] = ushr(src[((0x3F80 & high) + (low >> 7)) as usize], shift);
                low += low_step;
                high += high_step;
                let t7 = d_h as usize;
                d_h += 1;
                dest[t7] = ushr(src[((low >> 7) + (0x3F80 & high)) as usize], shift);
                high += high_step;
                low += low_step;
                let t8 = d_h as usize;
                d_h += 1;
                dest[t8] = ushr(src[((0x3F80 & high) + (low >> 7)) as usize], shift);
                high += high_step;
                low += low_step;
                low = (val & 6291456) + (16383 & low);
                shift = val >> 23;
                val += val_step;
                let t9 = d_h as usize;
                d_h += 1;
                dest[t9] = ushr(src[((high & 0x3F80) + (low >> 7)) as usize], shift);
                low += low_step;
                high += high_step;
                let t10 = d_h as usize;
                d_h += 1;
                dest[t10] = ushr(src[((0x3F80 & high) + (low >> 7)) as usize], shift);
                low += low_step;
                high += high_step;
                let t11 = d_h as usize;
                d_h += 1;
                dest[t11] = ushr(src[((low >> 7) + (0x3F80 & high)) as usize], shift);
                high += high_step;
                low += low_step;
                let t12 = d_h as usize;
                d_h += 1;
                dest[t12] = ushr(src[((low >> 7) + (high & 0x3F80)) as usize], shift);
                low += low_step;
                high += high_step;
                low = (16383 & low) + (6291456 & val);
                shift = val >> 23;
                let t13 = d_h as usize;
                d_h += 1;
                dest[t13] = ushr(src[((low >> 7) + (0x3F80 & high)) as usize], shift);
                val += val_step;
                low += low_step;
                high += high_step;
                let t14 = d_h as usize;
                d_h += 1;
                dest[t14] = ushr(src[((low >> 7) + (high & 0x3F80)) as usize], shift);
                low += low_step;
                high += high_step;
                let t15 = d_h as usize;
                d_h += 1;
                dest[t15] = ushr(src[((low >> 7) + (0x3F80 & high)) as usize], shift);
                high += high_step;
                low += low_step;
                let t16 = d_h as usize;
                d_h += 1;
                dest[t16] = ushr(src[((low >> 7) + (0x3F80 & high)) as usize], shift);
                low = var15;
                high = var16;
                var0 += var13;
                var3 += var9;
                var8 += var1;
                if var3 != 0 {
                    var16 = (var0 / var3) << 7;
                    var15 = (var8 / var3) << 7;
                }
                if var15 >= 0 {
                    if var15 > 0x3F80 {
                        var15 = 0x3F80;
                    }
                } else {
                    var15 = 0;
                }
                high_step = (var16 - high) >> 4;
                low_step = (var15 - low) >> 4;
                var20 -= 1;
            }
            var20 = 0;
            while (15 & var14) > var20 {
                if (var20 & 3) == 0 {
                    shift = val >> 23;
                    low = (val & 6291456) + (16383 & low);
                    val += val_step;
                }
                let t17 = d_h as usize;
                d_h += 1;
                dest[t17] = ushr(src[((low >> 7) + (high & 0x3F80)) as usize], shift);
                high += high_step;
                low += low_step;
                var20 += 1;
            }
        }
    }
}

/// `Shader.shadeScanline` (`cb.E`, Shader.java:382): a scanline of a 128-pixel texture blended half and half over the pixels.
#[allow(clippy::too_many_arguments)]
pub(crate) fn textured128_translucent(
    mut var0: i32,
    mut var1: i32,
    mut var2: i32,
    mut var3: i32,
    mut var4: i32,
    var5: i32,
    mut var6: i32,
    mut var7: i32,
    var8: i32,
    var9: i32,
    var10: &[i32],
    var11: i32,
    var12: i32,
    var13: &mut [i32],
    _var14: i32,
) {
    if var11 > 0 {
        let mut var15: i32 = 0;
        let mut var16: i32 = 0;
        let mut var19: i32 = 0;
        if var7 != 0 {
            var3 = (var1 / var7) << 7;
            var6 = (var2 / var7) << 7;
        }
        var7 += var12;
        if var6 >= 0 {
            if var6 > 0x3F80 {
                var6 = 0x3F80;
            }
        } else {
            var6 = 0;
        }
        var1 += var5;
        var2 += var8;
        if var7 != 0 {
            var15 = (var2 / var7) << 7;
            var16 = (var1 / var7) << 7;
        }
        if var15 >= 0 {
            if var15 > 0x3F80 {
                var15 = 0x3F80;
            }
        } else {
            var15 = 0;
        }
        let mut var17: i32 = (var15 - var6) >> 4;
        let mut var18: i32 = (var16 - var3) >> 4;
        let mut var20: i32;
        var20 = var11 >> 4;
        while var20 > 0 {
            var19 = var4 >> 23;
            var6 += var4 & 6291456;
            var4 += var9;
            let t18 = var0 as usize;
            var0 += 1;
            var13[t18] = ((var13[var0 as usize] >> 1) & 8355711)
                + (ushr(var10[((var6 >> 7) + (var3 & 0x3F80)) as usize], var19));
            var3 += var18;
            var6 += var17;
            let t19 = var0 as usize;
            var0 += 1;
            var13[t19] = ((var13[var0 as usize] >> 1) & 8355711)
                + (ushr(var10[((var6 >> 7) + (0x3F80 & var3)) as usize], var19));
            var6 += var17;
            var3 += var18;
            let t20 = var0 as usize;
            var0 += 1;
            var13[t20] = (ushr(var10[((0x3F80 & var3) + (var6 >> 7)) as usize], var19))
                + ((16711422 & var13[var0 as usize]) >> 1);
            var3 += var18;
            var6 += var17;
            let t21 = var0 as usize;
            var0 += 1;
            var13[t21] = ((16711422 & var13[var0 as usize]) >> 1)
                + (ushr(var10[((var3 & 0x3F80) + (var6 >> 7)) as usize], var19));
            var3 += var18;
            var6 += var17;
            var19 = var4 >> 23;
            var6 = (var6 & 16383) + (var4 & 6291456);
            var4 += var9;
            let t22 = var0 as usize;
            var0 += 1;
            var13[t22] = ((var13[var0 as usize] >> 1) & 8355711)
                + (ushr(var10[((0x3F80 & var3) + (var6 >> 7)) as usize], var19));
            var3 += var18;
            var6 += var17;
            let t23 = var0 as usize;
            var0 += 1;
            var13[t23] = (ushr(var10[((var6 >> 7) + (var3 & 0x3F80)) as usize], var19))
                + ((var13[var0 as usize] >> 1) & 8355711);
            var3 += var18;
            var6 += var17;
            let t24 = var0 as usize;
            var0 += 1;
            var13[t24] = ((var13[var0 as usize] & 16711423) >> 1)
                + (ushr(var10[((var3 & 0x3F80) + (var6 >> 7)) as usize], var19));
            var6 += var17;
            var3 += var18;
            let t25 = var0 as usize;
            var0 += 1;
            var13[t25] = (ushr(var10[((var6 >> 7) + (0x3F80 & var3)) as usize], var19))
                + ((var13[var0 as usize] & 16711423) >> 1);
            var6 += var17;
            var3 += var18;
            var6 = (16383 & var6) + (var4 & 6291456);
            var19 = var4 >> 23;
            let t26 = var0 as usize;
            var0 += 1;
            var13[t26] = ((16711423 & var13[var0 as usize]) >> 1)
                + (ushr(var10[((var6 >> 7) + (var3 & 0x3F80)) as usize], var19));
            var4 += var9;
            var3 += var18;
            var6 += var17;
            let t27 = var0 as usize;
            var0 += 1;
            var13[t27] = ((var13[var0 as usize] >> 1) & 8355711)
                + (ushr(var10[((var6 >> 7) + (0x3F80 & var3)) as usize], var19));
            var6 += var17;
            var3 += var18;
            let t28 = var0 as usize;
            var0 += 1;
            var13[t28] = (ushr(var10[((var3 & 0x3F80) + (var6 >> 7)) as usize], var19))
                + (8355711 & (var13[var0 as usize] >> 1));
            var6 += var17;
            var3 += var18;
            let t29 = var0 as usize;
            var0 += 1;
            var13[t29] = ((16711423 & var13[var0 as usize]) >> 1)
                + (ushr(var10[((0x3F80 & var3) + (var6 >> 7)) as usize], var19));
            var3 += var18;
            var6 += var17;
            var6 = (var6 & 16383) + (var4 & 6291456);
            var19 = var4 >> 23;
            let t30 = var0 as usize;
            var0 += 1;
            var13[t30] = (8355711 & (var13[var0 as usize] >> 1))
                + (ushr(var10[((var6 >> 7) + (var3 & 0x3F80)) as usize], var19));
            var4 += var9;
            var6 += var17;
            var3 += var18;
            let t31 = var0 as usize;
            var0 += 1;
            var13[t31] = ((var13[var0 as usize] >> 1) & 8355711)
                + (ushr(var10[((var6 >> 7) + (0x3F80 & var3)) as usize], var19));
            var6 += var17;
            var3 += var18;
            let t32 = var0 as usize;
            var0 += 1;
            var13[t32] = (ushr(var10[((var3 & 0x3F80) + (var6 >> 7)) as usize], var19))
                + ((var13[var0 as usize] >> 1) & 8355711);
            var6 += var17;
            var3 += var18;
            let t33 = var0 as usize;
            var0 += 1;
            var13[t33] = ((var13[var0 as usize] >> 1) & 8355711)
                + (ushr(var10[((var6 >> 7) + (0x3F80 & var3)) as usize], var19));
            var7 += var12;
            var1 += var5;
            var2 += var8;
            var3 = var16;
            var6 = var15;
            if var7 != 0 {
                var16 = (var1 / var7) << 7;
                var15 = (var2 / var7) << 7;
            }
            if var15 >= 0 {
                if var15 > 0x3F80 {
                    var15 = 0x3F80;
                }
            } else {
                var15 = 0;
            }
            var18 = (var16 - var3) >> 4;
            var17 = (var15 - var6) >> 4;
            var20 -= 1;
        }
        var20 = 0;
        while (var11 & 15) > var20 {
            if (var20 & 3) == 0 {
                var6 = (var4 & 6291456) + (var6 & 16383);
                var19 = var4 >> 23;
                var4 += var9;
            }
            let t34 = var0 as usize;
            var0 += 1;
            var13[t34] = (ushr(var10[((var3 & 0x3F80) + (var6 >> 7)) as usize], var19))
                + ((var13[var0 as usize] & 16711422) >> 1);
            var6 += var17;
            var3 += var18;
            var20 += 1;
        }
    }
}

/// `Shader.shadeScanline` (`jb.D`, Shader.java:579): a scanline of a 64-pixel texture blended half and half over the pixels.
#[allow(clippy::too_many_arguments)]
pub(crate) fn textured64_translucent(
    var0: &mut [i32],
    var1: i32,
    var2: i32,
    mut var3: i32,
    mut var4: i32,
    mut var5: i32,
    mut var6: i32,
    var7: i32,
    mut var8: i32,
    mut var9: i32,
    var10: &[i32],
    _var11: bool,
    var12: i32,
    mut var13: i32,
    mut var14: i32,
) {
    if var7 > 0 {
        let mut var15: i32 = 0;
        let mut var16: i32 = 0;
        if var3 != 0 {
            var16 = (var13 / var3) << 6;
            var15 = (var8 / var3) << 6;
        }
        var4 <<= 2;
        var15 = var15.clamp(0, 0xFC0);
        let mut var19: i32 = var7;
        while var19 > 0 {
            var3 += var2;
            var14 = var15;
            var8 += var12;
            var9 = var16;
            var13 += var1;
            if var3 != 0 {
                var15 = (var8 / var3) << 6;
                var16 = (var13 / var3) << 6;
            }
            if var15 >= 0 {
                if var15 > 0xFC0 {
                    var15 = 0xFC0;
                }
            } else {
                var15 = 0;
            }
            let var18: i32 = (var16 - var9) >> 4;
            let var17: i32 = (var15 - var14) >> 4;
            let mut var20: i32 = var5 >> 20;
            var14 += var5 & 786432;
            var5 += var4;
            if var19 >= 16 {
                let t35 = var6 as usize;
                var6 += 1;
                var0[t35] = ((var0[var6 as usize] >> 1) & 0x7f7f7f)
                    + (ushr(var10[((0xFC0 & var9) + (var14 >> 6)) as usize], var20));
                var14 += var17;
                var9 += var18;
                let t36 = var6 as usize;
                var6 += 1;
                var0[t36] = ((var0[var6 as usize] & 0xfefeff) >> 1)
                    + (ushr(var10[((0xFC0 & var9) + (var14 >> 6)) as usize], var20));
                var9 += var18;
                var14 += var17;
                let t37 = var6 as usize;
                var6 += 1;
                var0[t37] = ((0xfefeff & var0[var6 as usize]) >> 1)
                    + (ushr(var10[((var9 & 0xFC0) + (var14 >> 6)) as usize], var20));
                var9 += var18;
                var14 += var17;
                let t38 = var6 as usize;
                var6 += 1;
                var0[t38] = ((var0[var6 as usize] & 0xfefeff) >> 1)
                    + (ushr(var10[((var14 >> 6) + (0xFC0 & var9)) as usize], var20));
                var14 += var17;
                var9 += var18;
                var14 = (var5 & 786432) + (4095 & var14);
                var20 = var5 >> 20;
                let t39 = var6 as usize;
                var6 += 1;
                var0[t39] = (ushr(var10[((var9 & 0xFC0) + (var14 >> 6)) as usize], var20))
                    + ((var0[var6 as usize] & 0xFEFEFE) >> 1);
                var5 += var4;
                var14 += var17;
                var9 += var18;
                let t40 = var6 as usize;
                var6 += 1;
                var0[t40] = (ushr(var10[((var14 >> 6) + (0xFC0 & var9)) as usize], var20))
                    + ((var0[var6 as usize] & 0xfefeff) >> 1);
                var14 += var17;
                var9 += var18;
                let t41 = var6 as usize;
                var6 += 1;
                var0[t41] = (ushr(var10[((0xFC0 & var9) + (var14 >> 6)) as usize], var20))
                    + ((var0[var6 as usize] & 0xfefeff) >> 1);
                var9 += var18;
                var14 += var17;
                let t42 = var6 as usize;
                var6 += 1;
                var0[t42] = (ushr(var10[((0xFC0 & var9) + (var14 >> 6)) as usize], var20))
                    + ((0xfefeff & var0[var6 as usize]) >> 1);
                var14 += var17;
                var9 += var18;
                var14 = (786432 & var5) + (4095 & var14);
                var20 = var5 >> 20;
                let t43 = var6 as usize;
                var6 += 1;
                var0[t43] = (ushr(var10[((0xFC0 & var9) + (var14 >> 6)) as usize], var20))
                    + ((var0[var6 as usize] & 0xFEFEFE) >> 1);
                var5 += var4;
                var14 += var17;
                var9 += var18;
                let t44 = var6 as usize;
                var6 += 1;
                var0[t44] = (ushr(var10[((var9 & 0xFC0) + (var14 >> 6)) as usize], var20))
                    + ((var0[var6 as usize] >> 1) & 0x7f7f7f);
                var9 += var18;
                var14 += var17;
                let t45 = var6 as usize;
                var6 += 1;
                var0[t45] = (ushr(var10[((0xFC0 & var9) + (var14 >> 6)) as usize], var20))
                    + ((var0[var6 as usize] & 0xfefeff) >> 1);
                var14 += var17;
                var9 += var18;
                let t46 = var6 as usize;
                var6 += 1;
                var0[t46] = ((0xFEFEFE & var0[var6 as usize]) >> 1)
                    + (ushr(var10[((var14 >> 6) + (var9 & 0xFC0)) as usize], var20));
                var14 += var17;
                var9 += var18;
                var14 = (var5 & 786432) + (var14 & 4095);
                var20 = var5 >> 20;
                let t47 = var6 as usize;
                var6 += 1;
                var0[t47] = (ushr(var10[((var9 & 0xFC0) + (var14 >> 6)) as usize], var20))
                    + ((0xFEFEFE & var0[var6 as usize]) >> 1);
                var5 += var4;
                var14 += var17;
                var9 += var18;
                let t48 = var6 as usize;
                var6 += 1;
                var0[t48] = ((var0[var6 as usize] & 0xfefeff) >> 1)
                    + (ushr(var10[((var9 & 0xFC0) + (var14 >> 6)) as usize], var20));
                var14 += var17;
                var9 += var18;
                let t49 = var6 as usize;
                var6 += 1;
                var0[t49] = (ushr(var10[((0xFC0 & var9) + (var14 >> 6)) as usize], var20))
                    + ((var0[var6 as usize] >> 1) & 0x7f7f7f);
                var9 += var18;
                var14 += var17;
                let t50 = var6 as usize;
                var6 += 1;
                var0[t50] = (ushr(var10[((var14 >> 6) + (0xFC0 & var9)) as usize], var20))
                    + ((var0[var6 as usize] & 0xfefeff) >> 1);
            } else {
                let mut var21: i32 = 0;
                while var19 > var21 {
                    let t51 = var6 as usize;
                    var6 += 1;
                    var0[t51] = (ushr(var10[((var14 >> 6) + (var9 & 0xFC0)) as usize], var20))
                        + ((0xFEFEFE & var0[var6 as usize]) >> 1);
                    var9 += var18;
                    var14 += var17;
                    if (var21 & 3) == 3 {
                        var20 = var5 >> 20;
                        var14 = (var14 & 4095) + (786432 & var5);
                        var5 += var4;
                    }
                    var21 += 1;
                }
            }
            var19 -= 16;
        }
    }
}

/// `Shader.shadeScanline` (`p.B`, Shader.java:737): a scanline of a 64-pixel texture.
#[allow(clippy::too_many_arguments)]
pub(crate) fn textured64(
    mut var0: i32,
    _var1: i32,
    var2: i32,
    mut var3: i32,
    var4: i32,
    src: &[i32],
    mut var6: i32,
    mut var7: i32,
    mut var8: i32,
    mut var9: i32,
    dest: &mut [i32],
    mut var11: i32,
    mut var12: i32,
    var13: i32,
    var14: i32,
) {
    if var14 > 0 {
        let mut var15: i32 = 0;
        let mut var16: i32 = 0;
        if var12 != 0 {
            var16 = (var3 / var12) << 6;
            var15 = (var8 / var12) << 6;
        }
        var0 <<= 2;
        if var15 >= 0 {
            if var15 > 4032 {
                var15 = 4032;
            }
        } else {
            var15 = 0;
        }
        let mut var19: i32 = var14;
        while var19 > 0 {
            var12 += var13;
            var8 += var4;
            var3 += var2;
            var9 = var15;
            var7 = var16;
            if var12 != 0 {
                var15 = (var8 / var12) << 6;
                var16 = (var3 / var12) << 6;
            }
            var15 = var15.clamp(0, 4032);
            let var18: i32 = (var16 - var7) >> 4;
            let var17: i32 = (var15 - var9) >> 4;
            let mut var20: i32 = var6 >> 20;
            var9 += 786432 & var6;
            var6 += var0;
            if var19 >= 16 {
                let t52 = var11 as usize;
                var11 += 1;
                dest[t52] = ushr(src[((var7 & 4032) + (var9 >> 6)) as usize], var20);
                var7 += var18;
                var9 += var17;
                let t53 = var11 as usize;
                var11 += 1;
                dest[t53] = ushr(src[((var9 >> 6) + (var7 & 4032)) as usize], var20);
                var7 += var18;
                var9 += var17;
                let t54 = var11 as usize;
                var11 += 1;
                dest[t54] = ushr(src[((var9 >> 6) + (4032 & var7)) as usize], var20);
                var9 += var17;
                var7 += var18;
                let t55 = var11 as usize;
                var11 += 1;
                dest[t55] = ushr(src[((var9 >> 6) + (4032 & var7)) as usize], var20);
                var9 += var17;
                var7 += var18;
                var20 = var6 >> 20;
                var9 = (var6 & 786432) + (4095 & var9);
                var6 += var0;
                let t56 = var11 as usize;
                var11 += 1;
                dest[t56] = ushr(src[((4032 & var7) + (var9 >> 6)) as usize], var20);
                var7 += var18;
                var9 += var17;
                let t57 = var11 as usize;
                var11 += 1;
                dest[t57] = ushr(src[((var7 & 4032) + (var9 >> 6)) as usize], var20);
                var9 += var17;
                var7 += var18;
                let t58 = var11 as usize;
                var11 += 1;
                dest[t58] = ushr(src[((var7 & 4032) + (var9 >> 6)) as usize], var20);
                var7 += var18;
                var9 += var17;
                let t59 = var11 as usize;
                var11 += 1;
                dest[t59] = ushr(src[((var9 >> 6) + (4032 & var7)) as usize], var20);
                var9 += var17;
                var7 += var18;
                var20 = var6 >> 20;
                var9 = (786432 & var6) + (4095 & var9);
                var6 += var0;
                let t60 = var11 as usize;
                var11 += 1;
                dest[t60] = ushr(src[((var7 & 4032) + (var9 >> 6)) as usize], var20);
                var7 += var18;
                var9 += var17;
                let t61 = var11 as usize;
                var11 += 1;
                dest[t61] = ushr(src[((var9 >> 6) + (var7 & 4032)) as usize], var20);
                var7 += var18;
                var9 += var17;
                let t62 = var11 as usize;
                var11 += 1;
                dest[t62] = ushr(src[((var7 & 4032) + (var9 >> 6)) as usize], var20);
                var7 += var18;
                var9 += var17;
                let t63 = var11 as usize;
                var11 += 1;
                dest[t63] = ushr(src[((4032 & var7) + (var9 >> 6)) as usize], var20);
                var7 += var18;
                var9 += var17;
                var20 = var6 >> 20;
                var9 = (4095 & var9) + (var6 & 786432);
                var6 += var0;
                let t64 = var11 as usize;
                var11 += 1;
                dest[t64] = ushr(src[((var7 & 4032) + (var9 >> 6)) as usize], var20);
                var7 += var18;
                var9 += var17;
                let t65 = var11 as usize;
                var11 += 1;
                dest[t65] = ushr(src[((var9 >> 6) + (var7 & 4032)) as usize], var20);
                var7 += var18;
                var9 += var17;
                let t66 = var11 as usize;
                var11 += 1;
                dest[t66] = ushr(src[((var9 >> 6) + (var7 & 4032)) as usize], var20);
                var9 += var17;
                var7 += var18;
                let t67 = var11 as usize;
                var11 += 1;
                dest[t67] = ushr(src[((4032 & var7) + (var9 >> 6)) as usize], var20);
            } else {
                let mut var21: i32 = 0;
                while var21 < var19 {
                    let t68 = var11 as usize;
                    var11 += 1;
                    dest[t68] = ushr(src[((var9 >> 6) + (4032 & var7)) as usize], var20);
                    var7 += var18;
                    var9 += var17;
                    if (3 & var21) == 3 {
                        var20 = var6 >> 20;
                        var9 = (var6 & 786432) + (4095 & var9);
                        var6 += var0;
                    }
                    var21 += 1;
                }
            }
            var19 -= 16;
        }
    }
}

/// `Shader.shadeScanline` (`cb.B`, Shader.java:882): a scanline of a 64-pixel texture, its zero texels left out.
#[allow(clippy::too_many_arguments)]
pub(crate) fn textured64_masked(
    var0: i32,
    mut var1: i32,
    mut var2: i32,
    var3: i32,
    mut var4: i32,
    var5: i32,
    var6: i32,
    mut var7: i32,
    var8: &[i32],
    var9: &mut [i32],
    mut var10: i32,
    mut var11: i32,
    mut var12: i32,
    var13: i32,
    mut var14: i32,
    mut var15: i32,
) {
    if var0 > 0 {
        let mut var16: i32 = 0;
        let mut var17: i32 = 0;
        if var1 != 0 {
            var16 = (var11 / var1) << 6;
            var17 = (var15 / var1) << 6;
        }
        var7 <<= 2;
        if var16 >= 0 {
            if var16 > 4032 {
                var16 = 4032;
            }
        } else {
            var16 = 0;
        }
        if var3 == 25 {
            let mut var20: i32 = var0;
            while var20 > 0 {
                var4 = var17;
                var12 = var16;
                var11 += var5;
                var1 += var6;
                var15 += var13;
                if var1 != 0 {
                    var17 = (var15 / var1) << 6;
                    var16 = (var11 / var1) << 6;
                }
                var16 = var16.clamp(0, 4032);
                let var19: i32 = (var17 - var4) >> 4;
                let var18: i32 = (var16 - var12) >> 4;
                var12 += 786432 & var14;
                let mut var21: i32 = var14 >> 20;
                var14 += var7;
                if var20 >= 16 {
                    if ({
                        var2 = ushr(var8[((var12 >> 6) + (4032 & var4)) as usize], var21);
                        var2
                    }) != 0
                    {
                        var9[var10 as usize] = var2;
                    }
                    var10 += 1;
                    var4 += var19;
                    var12 += var18;
                    if ({
                        var2 = ushr(var8[((var12 >> 6) + (var4 & 4032)) as usize], var21);
                        var2
                    }) != 0
                    {
                        var9[var10 as usize] = var2;
                    }
                    var4 += var19;
                    var10 += 1;
                    var12 += var18;
                    if ({
                        var2 = ushr(var8[((var12 >> 6) + (4032 & var4)) as usize], var21);
                        var2
                    }) != 0
                    {
                        var9[var10 as usize] = var2;
                    }
                    var4 += var19;
                    var10 += 1;
                    var12 += var18;
                    if ({
                        var2 = ushr(var8[((4032 & var4) + (var12 >> 6)) as usize], var21);
                        var2
                    }) != 0
                    {
                        var9[var10 as usize] = var2;
                    }
                    var10 += 1;
                    var12 += var18;
                    var4 += var19;
                    var21 = var14 >> 20;
                    var12 = (786432 & var14) + (4095 & var12);
                    var14 += var7;
                    if ({
                        var2 = ushr(var8[((var12 >> 6) + (4032 & var4)) as usize], var21);
                        var2
                    }) != 0
                    {
                        var9[var10 as usize] = var2;
                    }
                    var10 += 1;
                    var12 += var18;
                    var4 += var19;
                    if ({
                        var2 = ushr(var8[((var4 & 4032) + (var12 >> 6)) as usize], var21);
                        var2
                    }) != 0
                    {
                        var9[var10 as usize] = var2;
                    }
                    var10 += 1;
                    var12 += var18;
                    var4 += var19;
                    if ({
                        var2 = ushr(var8[((var4 & 4032) + (var12 >> 6)) as usize], var21);
                        var2
                    }) != 0
                    {
                        var9[var10 as usize] = var2;
                    }
                    var10 += 1;
                    var12 += var18;
                    var4 += var19;
                    if ({
                        var2 = ushr(var8[((var4 & 4032) + (var12 >> 6)) as usize], var21);
                        var2
                    }) != 0
                    {
                        var9[var10 as usize] = var2;
                    }
                    var4 += var19;
                    var10 += 1;
                    var12 += var18;
                    var12 = (var12 & 4095) + (var14 & 786432);
                    var21 = var14 >> 20;
                    if ({
                        var2 = ushr(var8[((var12 >> 6) + (var4 & 4032)) as usize], var21);
                        var2
                    }) != 0
                    {
                        var9[var10 as usize] = var2;
                    }
                    var14 += var7;
                    var10 += 1;
                    var12 += var18;
                    var4 += var19;
                    if ({
                        var2 = ushr(var8[((var12 >> 6) + (4032 & var4)) as usize], var21);
                        var2
                    }) != 0
                    {
                        var9[var10 as usize] = var2;
                    }
                    var4 += var19;
                    var12 += var18;
                    var10 += 1;
                    if ({
                        var2 = ushr(var8[((var12 >> 6) + (4032 & var4)) as usize], var21);
                        var2
                    }) != 0
                    {
                        var9[var10 as usize] = var2;
                    }
                    var12 += var18;
                    var4 += var19;
                    var10 += 1;
                    if ({
                        var2 = ushr(var8[((var4 & 4032) + (var12 >> 6)) as usize], var21);
                        var2
                    }) != 0
                    {
                        var9[var10 as usize] = var2;
                    }
                    var10 += 1;
                    var12 += var18;
                    var4 += var19;
                    var21 = var14 >> 20;
                    var12 = (var14 & 786432) + (var12 & 4095);
                    var14 += var7;
                    if ({
                        var2 = ushr(var8[((var4 & 4032) + (var12 >> 6)) as usize], var21);
                        var2
                    }) != 0
                    {
                        var9[var10 as usize] = var2;
                    }
                    var4 += var19;
                    var12 += var18;
                    var10 += 1;
                    if ({
                        var2 = ushr(var8[((var4 & 4032) + (var12 >> 6)) as usize], var21);
                        var2
                    }) != 0
                    {
                        var9[var10 as usize] = var2;
                    }
                    var10 += 1;
                    var12 += var18;
                    var4 += var19;
                    if ({
                        var2 = ushr(var8[((var4 & 4032) + (var12 >> 6)) as usize], var21);
                        var2
                    }) != 0
                    {
                        var9[var10 as usize] = var2;
                    }
                    var4 += var19;
                    var10 += 1;
                    var12 += var18;
                    if ({
                        var2 = ushr(var8[((4032 & var4) + (var12 >> 6)) as usize], var21);
                        var2
                    }) != 0
                    {
                        var9[var10 as usize] = var2;
                    }
                    var10 += 1;
                } else {
                    let mut var22: i32 = 0;
                    while var20 > var22 {
                        if ({
                            var2 = ushr(var8[((var12 >> 6) + (4032 & var4)) as usize], var21);
                            var2
                        }) != 0
                        {
                            var9[var10 as usize] = var2;
                        }
                        var10 += 1;
                        var12 += var18;
                        var4 += var19;
                        if (3 & var22) == 3 {
                            var21 = var14 >> 20;
                            var12 = (4095 & var12) + (var14 & 786432);
                            var14 += var7;
                        }
                        var22 += 1;
                    }
                }
                var20 -= 16;
            }
        }
    }
}
