//! `com.openrsc.client.model`: the landscape's sectors and tiles.

/// `Tile`: one landscape tile as the client holds it.
#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub struct Tile {
    pub ground_elevation: i8,
    pub ground_texture: i8,
    pub roof_texture: i8,
    pub horizontal_wall: i8,
    pub vertical_wall: i8,
    pub diagonal_walls: i32,
    pub ground_overlay: i8,
}

const WIDTH: i32 = 48;
const HEIGHT: i32 = 48;

/// `Sector`: 48 by 48 tiles, column by column.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Sector {
    tiles: Vec<Tile>,
}

impl Default for Sector {
    fn default() -> Self {
        Sector::new()
    }
}

impl Sector {
    pub fn new() -> Sector {
        Sector { tiles: vec![Tile::default(); (WIDTH * HEIGHT) as usize] }
    }

    /// `Sector.unpack` (Sector.java): 10 bytes a tile, the diagonal walls a big-endian int. `None` for too few bytes.
    pub fn unpack(data: &[u8]) -> Option<Sector> {
        let length = (WIDTH * HEIGHT) as usize;
        if data.len() < 10 * length {
            return None;
        }
        let mut sector = Sector::new();
        for (i, b) in data.as_chunks::<10>().0.iter().take(length).enumerate() {
            sector.tiles[i] = Tile {
                ground_elevation: b[0] as i8,
                ground_texture: b[1] as i8,
                ground_overlay: b[2] as i8,
                roof_texture: b[3] as i8,
                horizontal_wall: b[4] as i8,
                vertical_wall: b[5] as i8,
                diagonal_walls: i32::from_be_bytes([b[6], b[7], b[8], b[9]]),
            };
        }
        Some(sector)
    }

    pub fn set_tile(&mut self, x: i32, y: i32, t: Tile) {
        self.tiles[(x * WIDTH + y) as usize] = t;
    }

    pub fn tile(&self, x: i32, y: i32) -> &Tile {
        &self.tiles[(x * WIDTH + y) as usize]
    }

    pub fn tile_mut(&mut self, x: i32, y: i32) -> &mut Tile {
        &mut self.tiles[(x * WIDTH + y) as usize]
    }

    pub fn tile_at(&self, i: usize) -> &Tile {
        &self.tiles[i]
    }

    pub fn tile_at_mut(&mut self, i: usize) -> &mut Tile {
        &mut self.tiles[i]
    }
}

/// A sprite as its holders share it: a sprite archive's frame, a surface's table.
pub type SpriteRef = std::rc::Rc<std::cell::RefCell<Sprite>>;

/// `Sprite`: an image of rgb pixels, its shift and its bounds.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Sprite {
    pub pixels: Vec<i32>,
    pub width: i32,
    pub height: i32,
    pub requires_shift: bool,
    pub x_shift: i32,
    pub y_shift: i32,
    pub something1: i32,
    pub something2: i32,
}

impl Sprite {
    pub fn new(pixels: Vec<i32>, width: i32, height: i32) -> Sprite {
        Sprite { pixels, width, height, ..Sprite::default() }
    }

    /// `Sprite.unpack` (Sprite.java): big-endian ints. An error for too few bytes.
    pub fn unpack(data: &[u8]) -> Result<Sprite, String> {
        if data.len() < 25 {
            return Err("Provided buffer too short - Headers missing".into());
        }
        let int = |at: usize| i32::from_be_bytes([data[at], data[at + 1], data[at + 2], data[at + 3]]);
        let width = int(0);
        let height = int(4);
        let requires_shift = data[8] == 1;
        let (x_shift, y_shift, something1, something2) = (int(9), int(13), int(17), int(21));
        let count = (width * height) as usize;
        if data.len() - 25 < count * 4 {
            return Err("Provided buffer too short - Pixels missing".into());
        }
        let pixels = (0..count).map(|c| int(25 + c * 4)).collect();
        Ok(Sprite { pixels, width, height, requires_shift, x_shift, y_shift, something1, something2 })
    }

    /// `Sprite.getUnknownSprite`: the pink and black checkerboard.
    pub fn unknown(width: i32, height: i32) -> Sprite {
        let mut pixels = Vec::with_capacity((width * height) as usize);
        let square = width / 6;
        for y in 0..height {
            for x in 0..width {
                let even = (x / square) % 2 == 0;
                pixels.push(if ((y / square) % 2 == 0) == even { 1 } else { 0xFF00FF });
            }
        }
        Sprite::new(pixels, width, height)
    }
}
