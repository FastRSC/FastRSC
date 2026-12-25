//! `TracedRoute`.

/// A [`Route`](crate::route::Route) laid out over the map for drawing, from
/// [`Engine::trace`](crate::engine::Engine::trace): parallel arrays of the tiles it passes through in walk order, the
/// first being where the trace starts.
///
/// `jump[i]` marks a tile not walked to from the one before: a hop's landing, or the far end of a stretch the trace
/// could not search and drew straight. A renderer breaks the line there.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TracedRoute {
    pub xs: Vec<i32>,
    pub ys: Vec<i32>,
    pub jump: Vec<bool>,
}

impl TracedRoute {
    pub fn size(&self) -> usize {
        self.xs.len()
    }
}
