use crate::shape::Dump;

/// `World.sceneryLocs`: the scenery id last registered on each tile, by packed tile, held as sorted arrays
/// (`World.java:1065-1071`).
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct SceneryIds {
    tiles: Vec<i32>,
    ids: Vec<i32>,
}

impl SceneryIds {
    pub fn of(by_tile: &fastrsc_java::HashMap<i32, i32>) -> SceneryIds {
        let mut tiles: Vec<i32> = by_tile.keys().copied().collect();
        tiles.sort_unstable();
        let ids = tiles.iter().map(|tile| by_tile.get(tile).copied().expect("a key of the map")).collect();
        SceneryIds { tiles, ids }
    }

    /// `World.getSceneryLoc`: the id on `tile`, or -1.
    pub fn get(&self, tile: i32) -> i32 {
        self.tiles.binary_search(&tile).map_or(-1, |i| self.ids[i])
    }

    pub fn size(&self) -> usize {
        self.tiles.len()
    }

    /// The `i`th tile in tile order.
    pub fn tile(&self, i: usize) -> i32 {
        self.tiles[i]
    }

    pub fn id(&self, i: usize) -> i32 {
        self.ids[i]
    }
}

/// Each tile and its id, in tile order.
impl Dump for SceneryIds {
    fn dump(&self, out: &mut String) {
        out.push('[');
        for i in 0..self.size() {
            if i > 0 {
                out.push(',');
            }
            out.push_str(&format!("{}:{}", self.tile(i), self.id(i)));
        }
        out.push(']');
    }

    fn dump_lines(&self, path: &str, out: &mut String) {
        out.push_str(&format!("{path}.size={}\n", self.size()));
        for i in 0..self.size() {
            out.push_str(&format!("{path}[{i}]={}:{}\n", self.tile(i), self.id(i)));
        }
    }
}
