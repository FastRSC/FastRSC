//! The authentic client's sleep image (`fastrsc.server.player.SleepImage`): 255 by 40 pixels, each black or white,
//! sent as run lengths of one byte each (the 177 client's `Surface.method_237`, mudclient177 Surface.java:676-745;
//! the client port's `surface_read_sleep_word`, rsc-c surface.c:935-980, its size surface.h:105-106). The client
//! reads, after the opcode:
//!
//! - row 0 as runs of black and white in turn, black first, a run of 0 allowed, until the runs cover its 255 pixels;
//! - each later row as runs of pixels the same as the one above, each run but the row's last followed by one pixel
//!   that is not; a row the same as the one above is the single byte 255, and one whose last pixel differs from above
//!   ends at that pixel, with no run after it.
//!
//! There is no header, length or terminator: the client stops after row 39. Upstream's conversion
//! ([`super::captcha::run_length`], CaptchaGenerator.java:259-296) writes a run after every row, so a row whose last
//! pixel differs from the one above would take a byte too many; its last column is made one colour first (:298-313),
//! so [`encode`] gives its bytes for every picture it converts.

use super::captcha::{self, Picture};
use crate::fault::Fault;

pub const WIDTH: usize = 255;
pub const HEIGHT: usize = 40;

fn size(pixels: usize) -> Result<(), Fault> {
    if pixels != WIDTH * HEIGHT {
        return Err(Fault::illegal_argument(format!("a sleep image is {WIDTH} by {HEIGHT}, not {pixels} pixels")));
    }
    Ok(())
}

/// The run lengths of `white`, row after row, true a white pixel, 255 by 40.
pub fn encode(white: &[bool]) -> Result<Vec<u8>, Fault> {
    size(white.len())?;
    let mut out = Vec::with_capacity(WIDTH);
    let mut colour = false;
    let mut run = 0u8;
    for &pixel in &white[..WIDTH] {
        if pixel == colour {
            run += 1;
        } else {
            out.push(run);
            run = 1;
            colour = !colour;
        }
    }
    out.push(run);
    for y in 1..HEIGHT {
        let at = y * WIDTH;
        run = 0;
        let mut flipped = false;
        for x in 0..WIDTH {
            flipped = white[at + x] != white[at + x - WIDTH];
            if flipped {
                out.push(run);
                run = 0;
            } else {
                run += 1;
            }
        }
        if !flipped {
            out.push(run);
        }
    }
    Ok(out)
}

/// The image the client draws from `data`, true a white pixel. An `IllegalArgumentException` where the client would
/// read past the end, or a row's runs pass its end (the client writes on into the next row).
pub fn decode(data: &[u8]) -> Result<Vec<bool>, Fault> {
    let mut white = vec![false; WIDTH * HEIGHT];
    if decode_into(data, &mut white)? < 0 {
        return Err(Fault::illegal_argument(format!("the image ends after {} bytes, before its last row", data.len())));
    }
    Ok(white)
}

/// How many bytes of `data` the client reads for its image; -1 where it would read past the end. An
/// `IllegalArgumentException` where a row's runs pass its end.
pub fn length(data: &[u8]) -> Result<i32, Fault> {
    decode_into(data, &mut vec![false; WIDTH * HEIGHT])
}

fn decode_into(data: &[u8], white: &mut [bool]) -> Result<i32, Fault> {
    let mut offset = 0;
    let mut index = 0;
    let mut colour = false;
    while index < WIDTH {
        if offset == data.len() {
            return Ok(-1);
        }
        let run = usize::from(data[offset]);
        offset += 1;
        if index + run > WIDTH {
            return Err(Fault::illegal_argument("row 0's runs pass its end"));
        }
        for _ in 0..run {
            white[index] = colour;
            index += 1;
        }
        colour = !colour;
    }
    for y in 1..HEIGHT {
        let mut x = 0;
        while x < WIDTH {
            if offset == data.len() {
                return Ok(-1);
            }
            let run = usize::from(data[offset]);
            offset += 1;
            if x + run > WIDTH {
                return Err(Fault::illegal_argument(format!("row {y}'s runs pass its end")));
            }
            for _ in 0..run {
                white[index] = white[index - WIDTH];
                index += 1;
                x += 1;
            }
            if x < WIDTH {
                white[index] = !white[index - WIDTH];
                index += 1;
                x += 1;
            }
        }
    }
    Ok(offset as i32)
}

/// The pixels upstream's conversion reads from `picture` (CaptchaGenerator.java:209-296): its top left 255 by 40,
/// white where its ARGB as an int is above -5000, after its last column is made one colour
/// ([`captcha::run_length`]). The picture is left as it was.
pub fn pixels(picture: &Picture) -> Result<Vec<bool>, Fault> {
    decode(&run_length(picture)?)
}

/// The authentic client's image of `picture`, as a prerendered file's is made (CaptchaGenerator.java:209-296).
pub fn run_length(picture: &Picture) -> Result<Vec<u8>, Fault> {
    captcha::run_length(Some(&mut picture.clone()))
}

/// `white` as a picture: 255 by 40, white on black, as the authentic client shows it.
pub fn picture(white: &[bool]) -> Result<Picture, Fault> {
    size(white.len())?;
    let argb = white.iter().map(|&w| if w { -1 } else { 0xFF00_0000u32 as i32 }).collect();
    Ok(Picture { width: WIDTH, height: HEIGHT, argb })
}
