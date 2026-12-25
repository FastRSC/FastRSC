//! `orsc.graphics.two.SpriteArchive`: the custom sprite pack, `video/Custom_Sprites.osar`, a gzipped tree of
//! subspaces of entries of frames.

use std::cell::RefCell;
use std::rc::Rc;

use crate::model::{Sprite, SpriteRef};

/// `Entry.TYPE`, by the layers each has.
fn type_has_layers(kind: u8) -> bool {
    // SPRITE and NPC have none; PLAYER_PART, PLAYER_EQUIPPABLE_HASCOMBAT and PLAYER_EQUIPPABLE_NOCOMBAT some.
    matches!(kind, 1..=3)
}

/// `Entry`: a named run of frames.
#[derive(Debug)]
pub struct Entry {
    pub id: String,
    pub kind: u8,
    pub layer: Option<u8>,
    pub frames: Vec<Option<SpriteRef>>,
}

/// `Subspace`.
#[derive(Debug)]
pub struct Subspace {
    pub name: String,
    pub entries: Vec<Rc<Entry>>,
}

struct Stream<'a> {
    data: &'a [u8],
    at: usize,
}

impl Stream<'_> {
    fn get(&mut self) -> Option<i8> {
        let b = *self.data.get(self.at)?;
        self.at += 1;
        Some(b as i8)
    }

    fn get_short(&mut self) -> Option<i16> {
        let b = self.data.get(self.at..self.at + 2)?;
        self.at += 2;
        Some(i16::from_be_bytes([b[0], b[1]]))
    }

    /// `readString`: up to the zero byte; what it read when the bytes run out.
    fn read_string(&mut self) -> String {
        let mut s = String::new();
        while let Some(c) = self.get() {
            if c == 0 {
                break;
            }
            s.push(char::from(c as u8));
        }
        s
    }
}

/// `Unpacker.unpackArchive` (Unpacker.java): the archive's subspaces; `None` for one that is not gzip. As the
/// client, an entry cut short keeps the frames read, and a subspace cut short the entries read.
pub fn unpack_archive(bytes: &[u8]) -> Option<Vec<Subspace>> {
    let data = fastrsc_world::io::gzip::read(bytes).ok()?;
    let mut input = Stream { data: &data, at: 0 };
    let count = i32::from(input.get()?) & 0xFF;
    let mut subspaces = Vec::new();
    for _ in 0..count {
        let name = input.read_string();
        let mut subspace = Subspace { name, entries: Vec::new() };
        read_subspace(&mut input, &mut subspace);
        subspaces.push(subspace);
    }
    Some(subspaces)
}

fn read_subspace(stream: &mut Stream, subspace: &mut Subspace) -> Option<()> {
    let num_entries = i32::from(stream.get_short()?) & 0xFFFF;
    for _ in 0..num_entries {
        let id = stream.read_string();
        let kind = stream.get()? as u8;
        if kind > 4 {
            return None;
        }
        let layer = if type_has_layers(kind) {
            let l = stream.get()? as u8;
            if l > 11 {
                return None;
            }
            Some(l)
        } else {
            None
        };
        let frame_count = stream.get()? as u8;
        let mut entry = Entry { id, kind, layer, frames: vec![None; usize::from(frame_count)] };
        read_entry(stream, &mut entry);
        subspace.entries.push(Rc::new(entry));
    }
    Some(())
}

fn read_entry(stream: &mut Stream, entry: &mut Entry) -> Option<()> {
    let table_size = (i32::from(stream.get()?) & 0xFF) + 1;
    let mut color_table = Vec::with_capacity(table_size as usize);
    for _ in 0..table_size {
        let red = i32::from(stream.get()?) & 0xFF;
        let green = i32::from(stream.get()?) & 0xFF;
        let blue = i32::from(stream.get()?) & 0xFF;
        color_table.push(red << 16 | green << 8 | blue);
    }
    for i in 0..entry.frames.len() {
        let width = i32::from(stream.get_short()?) & 0xFFFF;
        let height = i32::from(stream.get_short()?) & 0xFFFF;
        let use_shift = stream.get()? == 1;
        let offset_x = i32::from(stream.get_short()?);
        let offset_y = i32::from(stream.get_short()?);
        let bound_width = i32::from(stream.get_short()?) & 0xFFFF;
        let bound_height = i32::from(stream.get_short()?) & 0xFFFF;
        let mut sprite = Sprite::new(vec![0; (width * height) as usize], width, height);
        sprite.requires_shift = use_shift;
        sprite.x_shift = offset_x;
        sprite.y_shift = offset_y;
        sprite.something1 = bound_width;
        sprite.something2 = bound_height;
        let sprite = Rc::new(RefCell::new(sprite));
        // A frame cut short is not kept (Unpacker.java readEntry).
        for p in 0..(width * height) as usize {
            sprite.borrow_mut().pixels[p] = *color_table.get(usize::from(stream.get()? as u8))?;
        }
        entry.frames[i] = Some(sprite);
    }
    Some(())
}
