//! The JDK's rasterisers a sleep word's lettering is filled and stroked by, unantialiased on a one-bit picture, with
//! the arithmetic of the JDK's own (libawt's `ProcessPath.c` and `ShapeSpanIterator.c`, Marlin's `Stroker`): the same
//! coordinates in give the same pixels out.
//!
//! - [`fill_path`]: `LoopPipe.fill` while the stroke is thin, the `FillPath` loop (ProcessPath.c `doFillPath`),
//!   fixed point of ten fraction bits, sampled at pixel corners.
//! - [`Spans`]: `LoopPipe.fill` once the stroke is wide (`getFillSSI`, which normalises each point to the nearest
//!   quarter), and the stroke's outline (`getStrokeSpans`): edges stepped at pixel centres.
//! - [`stroke`]: `LoopPipe.draw` with a wide `BasicStroke`, Marlin's `strokeTo` into [`Spans`].
//! - [`line`]: `drawLine`'s Bresenham (DrawLine.c `LineUtils_SetupBresenham`).
//!
//! Only lines are drawn: a glyph of the sleep word font is lines alone, and a square-capped, mitred stroke of lines
//! is lines.

use super::outline::Seg;
use crate::fault::Fault;

/// A one-bit picture, white where set.
pub struct Bits {
    pub width: i32,
    pub height: i32,
    pub white: Vec<bool>,
}

impl Bits {
    pub fn new(width: i32, height: i32) -> Bits {
        Bits { width, height, white: vec![false; (width * height) as usize] }
    }

    pub fn get(&self, x: i32, y: i32) -> bool {
        self.white[(y * self.width + x) as usize]
    }

    pub fn set(&mut self, x: i32, y: i32, white: bool) {
        self.white[(y * self.width + x) as usize] = white;
    }

    /// Whites `[x0, x1)` of row `y`; a span outside the picture is a rasteriser's bug.
    fn span(&mut self, x0: i32, x1: i32, y: i32) -> Result<(), Fault> {
        if y < 0 || y >= self.height || x0 < 0 || x1 > self.width {
            return Err(Fault::not_built(format!("a span [{x0}, {x1}) of row {y} outside the picture")));
        }
        for x in x0..x1 {
            self.set(x, y, true);
        }
        Ok(())
    }
}

// ---- FillPath (ProcessPath.c) --------------------------------------------------------------------------------------

const MDP_PREC: i32 = 10;
const MDP_MULT: i32 = 1 << MDP_PREC;
const MDP_W_MASK: i32 = -MDP_MULT;
const CALC_BND: i32 = 1 << (30 - MDP_PREC);
const EPSF: f32 = 1.0f32 / MDP_MULT as f32;
const UPPER_BND: f32 = f32::MAX / 4.0;
const LOWER_BND: f32 = -UPPER_BND;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Clip {
    Min,
    Max,
    None,
    Invisible,
}

/// ProcessPath.c `TESTANDCLIP` for floats: clips the point (a1, b1) of the segment to [min, max] in `a`.
fn test_and_clip(min: f32, max: f32, a1: &mut f32, b1: &mut f32, a2: f32, b2: f32) -> Clip {
    if *a1 < min || *a1 > max {
        let (res, t) = if *a1 < min {
            if a2 < min {
                return Clip::Invisible;
            }
            (Clip::Min, f64::from(min))
        } else {
            if a2 > max {
                return Clip::Invisible;
            }
            (Clip::Max, f64::from(max))
        };
        *b1 = (f64::from(*b1) + ((t - f64::from(*a1)) * f64::from(b2 - *b1)) / f64::from(a2 - *a1)) as f32;
        *a1 = t as f32;
        return res;
    }
    Clip::None
}

/// ProcessPath.c `CLIPCLAMP`: as [`test_and_clip`], a segment left of the box clamped onto its left side.
#[allow(clippy::too_many_arguments)]
fn clip_clamp(
    min: f32,
    max: f32,
    a1: &mut f32,
    b1: &mut f32,
    a2: &mut f32,
    b2: f32,
    a3: &mut f32,
    b3: &mut f32,
) -> Clip {
    *a3 = *a1;
    *b3 = *b1;
    let res = test_and_clip(min, max, a1, b1, *a2, b2);
    match res {
        Clip::Min | Clip::Max => {
            *a3 = *a1;
            res
        }
        Clip::Invisible if *a1 > max => Clip::Invisible,
        Clip::Invisible => {
            *a1 = min;
            *a2 = min;
            Clip::None
        }
        Clip::None => Clip::None,
    }
}

#[derive(Clone, Copy)]
struct Point {
    x: i32,
    y: i32,
    last: bool,
    prev: Option<usize>,
    next: Option<usize>,
    next_by_y: Option<usize>,
    edge: Option<usize>,
}

#[derive(Clone, Copy)]
struct Edge {
    x: i32,
    dx: i32,
    dir: i32,
    prev: Option<usize>,
    next: Option<usize>,
}

struct Filler {
    x_min: i32,
    x_max: i32,
    x_minf: f32,
    y_minf: f32,
    x_maxf: f32,
    y_maxf: f32,
    points: Vec<Point>,
    y_lo: i32,
    y_hi: i32,
}

impl Filler {
    fn add(&mut self, x: i32, y: i32) {
        if self.points.is_empty() {
            self.y_lo = y;
            self.y_hi = y;
        } else {
            self.y_lo = self.y_lo.min(y);
            self.y_hi = self.y_hi.max(y);
        }
        self.points.push(Point { x, y, last: false, prev: None, next: None, next_by_y: None, edge: None });
    }

    fn ended(&self) -> bool {
        self.points.last().is_none_or(|p| p.last)
    }

    fn end(&mut self) {
        if let Some(p) = self.points.last_mut() {
            p.last = true;
        }
    }

    /// ProcessPath.c `StoreFixedLine` unbounded, as a fill stores every line.
    fn store(&mut self, x1: i32, y1: i32, x2: i32, y2: i32, end: bool) {
        if self.ended() {
            self.add(x1, y1);
        }
        self.add(x2, y2);
        if end {
            self.end();
        }
    }

    /// ProcessPath.c `ProcessLine` in `PH_MODE_FILL_CLIP`.
    fn line(&mut self, c1: (f32, f32), c2: (f32, f32)) {
        let (mut x1, mut y1, mut x2, mut y2) = (c1.0, c1.1, c2.0, c2.1);
        let (mut x3, mut y3) = (0.0f32, 0.0f32);
        let (y_min, y_max, x_min, x_max) = (self.y_minf, self.y_maxf, self.x_minf, self.x_maxf);
        if test_and_clip(y_min, y_max, &mut y1, &mut x1, y2, x2) == Clip::Invisible {
            return;
        }
        let res = test_and_clip(y_min, y_max, &mut y2, &mut x2, y1, x1);
        if res == Clip::Invisible {
            return;
        }
        let mut last_clipped = matches!(res, Clip::Min | Clip::Max);
        let fixed = |v: f32| (v * MDP_MULT as f32) as i32;
        let res = clip_clamp(x_min, x_max, &mut x1, &mut y1, &mut x2, y2, &mut x3, &mut y3);
        let (fx1, fy1) = (fixed(x1), fixed(y1));
        if res == Clip::Min {
            self.store(fixed(x3), fixed(y3), fx1, fy1, last_clipped);
        } else if res == Clip::Invisible {
            return;
        }
        let res = clip_clamp(x_min, x_max, &mut x2, &mut y2, &mut x1, y1, &mut x3, &mut y3);
        last_clipped = last_clipped || res == Clip::Max;
        let (fx2, fy2) = (fixed(x2), fixed(y2));
        self.store(fx1, fy1, fx2, fy2, last_clipped);
        if res == Clip::Min {
            self.store(fx2, fy2, fixed(x3), fixed(y3), last_clipped);
        }
    }

    /// ProcessPath.c `FillPolygon` by the non-zero rule.
    fn polygon(&mut self, out: &mut Bits) -> Result<(), Fault> {
        let n = self.points.len();
        if n <= 1 {
            return Ok(());
        }
        let right = self.x_max - 1;
        let (y_lo, y_hi) = (self.y_lo, self.y_hi);
        let hash_size = (((y_hi - y_lo) >> MDP_PREC) + 4) as usize;
        let hash_offset = (y_lo - 1) & MDP_W_MASK;
        let mut hash: Vec<Option<usize>> = vec![None; hash_size];
        let pts = &mut self.points;
        for i in 0..n {
            let h = ((pts[i].y - hash_offset - 1) >> MDP_PREC) as usize;
            pts[i].next_by_y = hash[h];
            hash[h] = Some(i);
            pts[i].next = (i + 1 < n).then_some(i + 1);
            if i + 1 < n {
                pts[i + 1].prev = Some(i);
            }
            pts[i].edge = None;
        }
        pts[0].prev = None;
        let mut edges: Vec<Edge> = Vec::with_capacity(n);
        let mut active: Option<usize> = None;
        let mut y = hash_offset + MDP_MULT;
        let mut k = 0;
        while y <= y_hi && k < hash_size {
            let mut at = hash[k];
            while let Some(p) = at {
                if let Some(q) = pts[p].prev
                    && !pts[q].last
                {
                    if let Some(e) = pts[q].edge
                        && pts[q].y <= y
                    {
                        delete(&mut edges, &mut active, e);
                        pts[q].edge = None;
                    } else if pts[q].y > y {
                        insert(pts, &mut edges, &mut active, q, y);
                    }
                }
                if !pts[p].last
                    && let Some(q) = pts[p].next
                {
                    if let Some(e) = pts[p].edge
                        && pts[q].y <= y
                    {
                        delete(&mut edges, &mut active, e);
                        pts[p].edge = None;
                    } else if pts[q].y > y {
                        insert(pts, &mut edges, &mut active, p, y);
                    }
                }
                at = pts[p].next_by_y;
            }
            if active.is_some() {
                bubble_sort(&mut edges, &mut active);
                let mut prev = None;
                let mut cur = active;
                while let Some(e) = cur {
                    edges[e].prev = prev;
                    prev = Some(e);
                    cur = edges[e].next;
                }
                let mut xl = self.x_min;
                let mut counter = 0;
                let mut drawing = false;
                let mut cur = active;
                while let Some(e) = cur {
                    counter += edges[e].dir;
                    if counter != 0 && !drawing {
                        xl = (edges[e].x + MDP_MULT - 1) >> MDP_PREC;
                        drawing = true;
                    }
                    if counter == 0 && drawing {
                        let xr = (edges[e].x - 1) >> MDP_PREC;
                        if xl <= xr {
                            out.span(xl, xr + 1, y >> MDP_PREC)?;
                        }
                        drawing = false;
                    }
                    edges[e].x += edges[e].dx;
                    cur = edges[e].next;
                }
                if drawing && xl <= right {
                    out.span(xl, right + 1, y >> MDP_PREC)?;
                }
            }
            y += MDP_MULT;
            k += 1;
        }
        Ok(())
    }
}

/// ProcessPath.c `INSERT_ACTIVE`: the edge from point `p` to the next, entered at scanline `cy`, unless it is level.
fn insert(pts: &mut [Point], edges: &mut Vec<Edge>, head: &mut Option<usize>, p: usize, cy: i32) {
    let np = pts[p].next.expect("an edge's point has a next");
    if pts[p].y == pts[np].y {
        return;
    }
    let dx_total = pts[np].x - pts[p].x;
    let dy_total = pts[np].y - pts[p].y;
    let (dir, mut x, dy) =
        if pts[p].y < pts[np].y { (-1, pts[p].x, cy - pts[p].y) } else { (1, pts[np].x, cy - pts[np].y) };
    let dx = if dx_total.abs() > CALC_BND {
        x += ((f64::from(dx_total) * f64::from(dy)) / f64::from(dy_total)) as i32;
        ((f64::from(dx_total) * f64::from(MDP_MULT)) / f64::from(dy_total)) as i32
    } else {
        x += (dx_total * dy) / dy_total;
        dx_total.wrapping_shl(MDP_PREC as u32) / dy_total
    };
    let e = edges.len();
    edges.push(Edge { x, dx, dir, prev: None, next: *head });
    if let Some(h) = *head {
        edges[h].prev = Some(e);
    }
    *head = Some(e);
    pts[p].edge = Some(e);
}

/// ProcessPath.c `DELETE_ACTIVE`.
fn delete(edges: &mut [Edge], head: &mut Option<usize>, e: usize) {
    let (prev, next) = (edges[e].prev, edges[e].next);
    match prev {
        Some(p) => edges[p].next = next,
        None => *head = next,
    }
    if let Some(n) = next {
        edges[n].prev = prev;
    }
}

/// ProcessPath.c `LBUBBLE_SORT` of the active list by x, which also swaps equal keys.
fn bubble_sort(edges: &mut [Edge], list: &mut Option<usize>) {
    let next = |edges: &[Edge], e: Option<usize>| e.and_then(|e| edges[e].next);
    let mut s: Option<usize> = None;
    let mut was_swap = true;
    while s != next(edges, *list) && was_swap {
        let mut r = *list;
        let mut p = *list;
        let mut q = next(edges, p);
        was_swap = false;
        while p != s {
            let (pi, qi) = (p.expect("p"), q.expect("q"));
            if edges[pi].x >= edges[qi].x {
                was_swap = true;
                let temp = edges[qi].next;
                edges[qi].next = Some(pi);
                edges[pi].next = temp;
                if p == *list {
                    *list = q;
                } else {
                    edges[r.expect("r")].next = q;
                }
                r = q;
            } else {
                r = p;
                p = edges[pi].next;
            }
            q = next(edges, p);
            if q == s {
                s = p;
            }
        }
    }
}

/// `FillPath` (FillPath.c, ProcessPath.c `doFillPath`) of `path` onto `out`, its clip the whole picture, by the
/// path's non-zero rule and the default stroke control.
pub fn fill_path(out: &mut Bits, path: &[Seg]) -> Result<(), Fault> {
    let (x_min, y_min, x_max, y_max) = (0, 0, out.width, out.height);
    let mut f = Filler {
        x_min,
        x_max,
        x_minf: x_min as f32 - 0.5f32,
        y_minf: y_min as f32 - 0.5f32,
        x_maxf: x_max as f32 - 0.5f32 - EPSF,
        y_maxf: y_max as f32 - 0.5f32 - EPSF,
        points: Vec::new(),
        y_lo: 0,
        y_hi: 0,
    };
    let valid = |x: f32, y: f32| x < UPPER_BND && x > LOWER_BND && y < UPPER_BND && y > LOWER_BND;
    let mut t = (0.0f32, 0.0f32);
    let mut close = (0.0f32, 0.0f32);
    let mut started = false;
    let mut skip = false;
    for s in path {
        match *s {
            Seg::Move(x, y) => {
                if started && !skip {
                    if t != close {
                        f.line(t, close);
                    }
                    f.end();
                }
                t = (x as f32 + 0.0f32, y as f32 + 0.0f32);
                if valid(t.0, t.1) {
                    started = true;
                    skip = false;
                    close = t;
                } else {
                    skip = true;
                }
            }
            Seg::Line(x, y) => {
                let last = (x as f32 + 0.0f32, y as f32 + 0.0f32);
                if valid(last.0, last.1) {
                    if skip {
                        t = last;
                        close = last;
                        started = true;
                        skip = false;
                    } else {
                        f.line(t, last);
                        t = last;
                    }
                }
            }
            Seg::Close => {
                if started && !skip {
                    if t != close {
                        f.line(t, close);
                        t = close;
                    }
                    f.end();
                }
            }
        }
    }
    if started && !skip {
        if t != close {
            f.line(t, close);
        }
        f.end();
    }
    f.polygon(out)
}

// ---- ShapeSpanIterator (ShapeSpanIterator.c) -----------------------------------------------------------------------

const ERRSTEP_MAX: i32 = 0x7fff_ffff;

fn fract_to_jint(f: f64) -> i32 {
    (f * f64::from(ERRSTEP_MAX)) as i32
}

#[derive(Clone, Copy)]
struct Segment {
    curx: i32,
    cury: i32,
    lasty: i32,
    error: i32,
    bumpx: i32,
    bumperr: i32,
    wind: i32,
}

/// A `ShapeSpanIterator`, non-zero rule, fed a path and then filled into a picture as `FillSpans` fills it.
pub struct Spans {
    adjust: bool,
    lox: i32,
    loy: i32,
    hix: i32,
    hiy: i32,
    curx: f32,
    cury: f32,
    movx: f32,
    movy: f32,
    first: bool,
    path_lo: (f32, f32),
    path_hi: (f32, f32),
    segments: Vec<Segment>,
}

impl Spans {
    /// One whose output area is the whole of `out`, normalising each point with `adjust` (`getFillSSI`).
    pub fn new(out: &Bits, adjust: bool) -> Spans {
        Spans {
            adjust,
            lox: 0,
            loy: 0,
            hix: out.width,
            hiy: out.height,
            curx: 0.0,
            cury: 0.0,
            movx: 0.0,
            movy: 0.0,
            first: true,
            path_lo: (0.0, 0.0),
            path_hi: (0.0, 0.0),
            segments: Vec::new(),
        }
    }

    fn adjusted(&self, x: f32, y: f32) -> (f32, f32) {
        if self.adjust {
            let n = |v: f32| f64::from(v + 0.25f32).floor() as f32 + 0.25f32;
            (n(x), n(y))
        } else {
            (x, y)
        }
    }

    fn box_point(&mut self, x: f32, y: f32) {
        if self.first {
            self.path_lo = (x, y);
            self.path_hi = (x, y);
            self.first = false;
        } else {
            if self.path_lo.0 > x {
                self.path_lo.0 = x;
            }
            if self.path_lo.1 > y {
                self.path_lo.1 = y;
            }
            if self.path_hi.0 < x {
                self.path_hi.0 = x;
            }
            if self.path_hi.1 < y {
                self.path_hi.1 = y;
            }
        }
    }

    /// `HANDLEMOVETO`.
    pub fn move_to(&mut self, x: f32, y: f32) {
        self.close();
        let (x, y) = self.adjusted(x, y);
        self.movx = x;
        self.movy = y;
        self.box_point(x, y);
        self.curx = x;
        self.cury = y;
    }

    /// `HANDLELINETO`.
    pub fn line_to(&mut self, x: f32, y: f32) {
        let (x, y) = self.adjusted(x, y);
        self.subdivide_line(self.curx, self.cury, x, y);
        self.box_point(x, y);
        self.curx = x;
        self.cury = y;
    }

    /// `HANDLECLOSE`.
    pub fn close(&mut self) {
        if self.curx != self.movx || self.cury != self.movy {
            self.subdivide_line(self.curx, self.cury, self.movx, self.movy);
            self.curx = self.movx;
            self.cury = self.movy;
        }
    }

    /// Every segment of `path`, as `appendPath` hands them over, and the path's end.
    pub fn append(&mut self, path: &[Seg]) {
        for s in path {
            match *s {
                Seg::Move(x, y) => self.move_to(x as f32, y as f32),
                Seg::Line(x, y) => self.line_to(x as f32, y as f32),
                Seg::Close => self.close(),
            }
        }
        self.close();
    }

    fn subdivide_line(&mut self, x0: f32, y0: f32, x1: f32, y1: f32) {
        let (minx, maxx) = if x0 < x1 { (x0, x1) } else { (x1, x0) };
        let (miny, maxy) = if y0 < y1 { (y0, y1) } else { (y1, y0) };
        if maxy <= self.loy as f32 || miny >= self.hiy as f32 || minx >= self.hix as f32 {
            return;
        }
        if maxx <= self.lox as f32 {
            self.append_segment(maxx, y0, maxx, y1);
        } else {
            self.append_segment(x0, y0, x1, y1);
        }
    }

    /// `appendSegment`: the edge stepped from the first pixel-centre row it crosses.
    fn append_segment(&mut self, x0: f32, y0: f32, x1: f32, y1: f32) {
        let (mut x0, y0, x1, y1, wind) = if y0 > y1 { (x1, y1, x0, y0, -1) } else { (x0, y0, x1, y1, 1) };
        let istarty = f64::from(y0 - 0.5f32).ceil() as i32;
        let ilasty = f64::from(y1 - 0.5f32).ceil() as i32;
        if istarty >= ilasty || istarty >= self.hiy || ilasty <= self.loy {
            return;
        }
        let dx = x1 - x0;
        let dy = y1 - y0;
        let slope = dx / dy;
        let ystartbump = istarty as f32 + 0.5f32 - y0;
        x0 += ystartbump * dx / dy;
        let istartx = f64::from(x0 - 0.5f32).ceil() as i32;
        let bumpx = f64::from(slope).floor() as i32;
        let bumperr = fract_to_jint(f64::from(slope) - f64::from(slope).floor());
        let error = fract_to_jint(f64::from(x0 - (istartx as f32 - 0.5f32)));
        self.segments.push(Segment { curx: istartx, cury: istarty, lasty: ilasty, error, bumpx, bumperr, wind });
    }

    /// `FillSpans` of the spans: the output area narrowed to the path's box within the picture, then each span of
    /// `ShapeSINextSpan` whited.
    pub fn fill(mut self, out: &mut Bits) -> Result<(), Fault> {
        let bx0 = (f64::from(self.path_lo.0).floor() as i32).max(0);
        let by0 = (f64::from(self.path_lo.1).floor() as i32).max(0);
        let bx1 = (f64::from(self.path_hi.0).ceil() as i32).min(out.width);
        let by1 = (f64::from(self.path_hi.1).ceil() as i32).min(out.height);
        self.lox = self.lox.max(bx0);
        self.loy = self.loy.max(by0);
        self.hix = self.hix.min(bx1);
        self.hiy = self.hiy.min(by1);
        let segs = &mut self.segments;
        let mut table: Vec<usize> = (0..segs.len()).collect();
        table.sort_by(|&a, &b| {
            let (a, b) = (&segs[a], &segs[b]);
            (a.cury, a.curx, a.lasty).cmp(&(b.cury, b.curx, b.lasty))
        });
        let num = table.len();
        let mut cur = 0;
        while cur < num && segs[table[cur]].lasty <= self.loy {
            cur += 1;
        }
        let (mut lo, mut hi) = (cur, cur);
        let mut loy = self.loy - 1;
        while lo < num {
            if cur < hi {
                let x0 = segs[table[cur]].curx;
                if x0 >= self.hix {
                    cur = hi;
                    continue;
                }
                let x0 = x0.max(self.lox);
                let mut wind = segs[table[cur]].wind;
                cur += 1;
                let x1 = loop {
                    if cur >= hi {
                        break self.hix;
                    }
                    let s = &segs[table[cur]];
                    cur += 1;
                    wind += s.wind;
                    if wind == 0 {
                        break s.curx;
                    }
                };
                let x1 = x1.min(self.hix);
                if x1 <= x0 {
                    continue;
                }
                out.span(x0, x1, loy)?;
                continue;
            }
            loy += 1;
            if loy >= self.hiy {
                break;
            }
            let mut new = hi;
            cur = hi;
            while cur > lo {
                cur -= 1;
                let s = table[cur];
                if segs[s].lasty > loy {
                    new -= 1;
                    table[new] = s;
                }
            }
            lo = new;
            if lo == hi && lo < num {
                loy = loy.max(segs[table[lo]].cury);
            }
            while hi < num && segs[table[hi]].cury <= loy {
                hi += 1;
            }
            for c in lo..hi {
                let si = table[c];
                let s = &mut segs[si];
                let (mut x0, mut y0, mut err) = (s.curx, s.cury, s.error);
                y0 += 1;
                if y0 == loy {
                    x0 = x0.wrapping_add(s.bumpx);
                    err = err.wrapping_add(s.bumperr);
                    x0 -= err >> 31;
                    err &= ERRSTEP_MAX;
                } else {
                    let mut steps = i64::from(loy);
                    steps -= i64::from(y0 - 1);
                    y0 = loy;
                    x0 = x0.wrapping_add((steps * i64::from(s.bumpx)) as i32);
                    steps = i64::from(err) + steps * i64::from(s.bumperr);
                    x0 = x0.wrapping_add((steps >> 31) as i32);
                    err = (steps as i32) & ERRSTEP_MAX;
                }
                s.curx = x0;
                s.cury = y0;
                s.error = err;
                let mut new = c;
                while new > lo {
                    let other = table[new - 1];
                    if segs[other].curx <= x0 {
                        break;
                    }
                    table[new] = other;
                    new -= 1;
                }
                table[new] = si;
            }
            cur = lo;
        }
        Ok(())
    }
}

// ---- Marlin's stroker (DMarlinRenderingEngine.strokeTo, Stroker, ClosedPathDetector) ------------------------------

const CLOSE: u8 = 2;
const MOVE_TO: u8 = 0;
const DRAWING_OP_TO: u8 = 1;
const OUTCODE_TOP: i32 = 1;
const OUTCODE_BOTTOM: i32 = 2;
const OUTCODE_LEFT: i32 = 4;
const OUTCODE_RIGHT: i32 = 8;
/// `sun.java2d.renderer.clip.subdivider.minLength`'s default: shorter lines are not split at the clip.
const SPLIT_MIN_LENGTH: f64 = 100.0;

fn outcode(x: f64, y: f64, clip: &[f64; 4]) -> i32 {
    let mut code = if y < clip[0] {
        OUTCODE_TOP
    } else if y >= clip[1] {
        OUTCODE_BOTTOM
    } else {
        0
    };
    if x < clip[2] {
        code |= OUTCODE_LEFT;
    } else if x >= clip[3] {
        code |= OUTCODE_RIGHT;
    }
    code
}

/// Marlin's `Stroker` for lines, square caps and mitred joins, its output the spans.
struct Stroker<'a> {
    out: &'a mut Spans,
    w2: f64,
    miter_limit_sq: f64,
    prev: u8,
    sx0: f64,
    sy0: f64,
    sdx: f64,
    sdy: f64,
    cx0: f64,
    cy0: f64,
    cdx: f64,
    cdy: f64,
    smx: f64,
    smy: f64,
    cmx: f64,
    cmy: f64,
    reverse: Vec<(f64, f64)>,
    clip: [f64; 4],
    c_out: i32,
    s_out: i32,
    opened: bool,
    cap_start: bool,
    /// `RendererContext.closedPath`, which the closed path detector sets before each subpath reaches the stroker.
    closed_path: bool,
}

impl Stroker<'_> {
    fn emit_move(&mut self, x: f64, y: f64) {
        self.out.move_to(x as f32, y as f32);
    }

    fn emit_line(&mut self, x: f64, y: f64) {
        self.out.line_to(x as f32, y as f32);
    }

    fn emit_line_rev(&mut self, x: f64, y: f64, rev: bool) {
        if rev { self.reverse.push((x, y)) } else { self.emit_line(x, y) }
    }

    fn emit_reverse(&mut self) {
        while let Some((x, y)) = self.reverse.pop() {
            self.emit_line(x, y);
        }
    }

    fn emit_close(&mut self) {
        self.out.close();
    }

    fn move_to(&mut self, x0: f64, y0: f64) {
        self.inner_move(x0, y0, self.c_out);
        self.sx0 = x0;
        self.sy0 = y0;
        self.sdx = 1.0;
        self.sdy = 0.0;
        self.opened = false;
        self.cap_start = false;
        let code = outcode(x0, y0, &self.clip);
        self.c_out = code;
        self.s_out = code;
    }

    /// `_moveTo`, the subpath before it finished with `code` as its end's outcode.
    fn inner_move(&mut self, x0: f64, y0: f64, code: i32) {
        if self.prev == MOVE_TO {
            self.cx0 = x0;
            self.cy0 = y0;
        } else {
            if self.prev == DRAWING_OP_TO {
                self.finish(code);
            }
            self.prev = MOVE_TO;
            self.cx0 = x0;
            self.cy0 = y0;
            self.cdx = 1.0;
            self.cdy = 0.0;
        }
    }

    fn line_to(&mut self, x1: f64, y1: f64) -> Result<(), Fault> {
        let out0 = self.c_out;
        let out1 = outcode(x1, y1, &self.clip);
        if out0 | out1 != 0 {
            if out0 & out1 == 0 {
                if (x1 - self.cx0).abs() + (y1 - self.cy0).abs() > SPLIT_MIN_LENGTH {
                    return Err(Fault::not_built("Marlin's splitting of a long line at the clip"));
                }
            } else {
                self.c_out = out1;
                self.inner_move(x1, y1, out0);
                self.opened = true;
                return Ok(());
            }
        }
        self.c_out = out1;
        let mut dx = x1 - self.cx0;
        let dy = y1 - self.cy0;
        if dx == 0.0 && dy == 0.0 {
            if self.prev == DRAWING_OP_TO {
                return Ok(());
            }
            dx = 1.0;
        }
        let (mx, my) = offset(dx, dy, self.w2);
        self.draw_join(self.cdx, self.cdy, self.cx0, self.cy0, dx, dy, self.cmx, self.cmy, mx, my, out0);
        self.emit_line(self.cx0 + mx, self.cy0 + my);
        self.emit_line(x1 + mx, y1 + my);
        self.reverse.push((self.cx0 - mx, self.cy0 - my));
        self.reverse.push((x1 - mx, y1 - my));
        self.prev = DRAWING_OP_TO;
        self.cx0 = x1;
        self.cy0 = y1;
        self.cdx = dx;
        self.cdy = dy;
        self.cmx = mx;
        self.cmy = my;
        Ok(())
    }

    fn close_path(&mut self) -> Result<(), Fault> {
        if self.prev != DRAWING_OP_TO && !self.opened {
            if self.prev == CLOSE {
                return Ok(());
            }
            self.emit_move(self.cx0, self.cy0 - self.w2);
            self.sdx = 1.0;
            self.sdy = 0.0;
            self.cdx = 1.0;
            self.cdy = 0.0;
            self.smx = 0.0;
            self.smy = -self.w2;
            self.cmx = 0.0;
            self.cmy = -self.w2;
            self.finish(self.c_out);
            return Ok(());
        }
        if self.s_out & self.c_out == 0 {
            if self.cx0 != self.sx0 || self.cy0 != self.sy0 {
                self.line_to(self.sx0, self.sy0)?;
            }
            if self.s_out == 0 {
                let (sx0, sy0, smx, smy) = (self.sx0, self.sy0, self.smx, self.smy);
                self.draw_join(
                    self.cdx, self.cdy, self.cx0, self.cy0, self.sdx, self.sdy, self.cmx, self.cmy, smx, smy, 0,
                );
                self.emit_line(sx0 + smx, sy0 + smy);
                if self.opened {
                    self.emit_line(sx0 - smx, sy0 - smy);
                } else {
                    self.emit_move(sx0 - smx, sy0 - smy);
                }
            }
        }
        self.emit_reverse();
        self.prev = CLOSE;
        self.cx0 = self.sx0;
        self.cy0 = self.sy0;
        self.c_out = self.s_out;
        if self.opened {
            self.opened = false;
        } else {
            self.emit_close();
        }
        Ok(())
    }

    fn path_done(&mut self) {
        if self.prev == DRAWING_OP_TO {
            self.finish(self.c_out);
        }
        self.out.close();
        self.prev = CLOSE;
        self.opened = false;
        self.cap_start = false;
    }

    fn finish(&mut self, code: i32) {
        if self.closed_path {
            self.emit_reverse();
        } else {
            if code == 0 {
                let (cx0, cy0, cmx, cmy) = (self.cx0, self.cy0, self.cmx, self.cmy);
                self.emit_line(cx0 - cmy + cmx, cy0 + cmx + cmy);
                self.emit_line(cx0 - cmy - cmx, cy0 + cmx - cmy);
            }
            self.emit_reverse();
            if !self.cap_start {
                self.cap_start = true;
                if self.s_out == 0 {
                    let (sx0, sy0, smx, smy) = (self.sx0, self.sy0, self.smx, self.smy);
                    self.emit_line(sx0 + smy - smx, sy0 - smx - smy);
                    self.emit_line(sx0 + smy + smx, sy0 - smx + smy);
                }
            }
        }
        self.emit_close();
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_join(
        &mut self,
        pdx: f64,
        pdy: f64,
        x0: f64,
        y0: f64,
        dx: f64,
        dy: f64,
        omx: f64,
        omy: f64,
        mx: f64,
        my: f64,
        code: i32,
    ) {
        if self.prev != DRAWING_OP_TO {
            self.prev = DRAWING_OP_TO;
            self.emit_move(x0 + mx, y0 + my);
            if !self.opened {
                self.sdx = dx;
                self.sdy = dy;
                self.smx = mx;
                self.smy = my;
            }
        } else {
            let cw = pdx * dy <= pdy * dx;
            if code == 0 {
                self.draw_miter(pdx, pdy, x0, y0, dx, dy, omx, omy, mx, my, cw);
            }
            self.emit_line_rev(x0, y0, !cw);
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_miter(
        &mut self,
        pdx: f64,
        pdy: f64,
        x0: f64,
        y0: f64,
        dx: f64,
        dy: f64,
        mut omx: f64,
        mut omy: f64,
        mut mx: f64,
        mut my: f64,
        rev: bool,
    ) {
        if (mx == omx && my == omy) || (pdx == 0.0 && pdy == 0.0) || (dx == 0.0 && dy == 0.0) {
            return;
        }
        if rev {
            omx = -omx;
            omy = -omy;
            mx = -mx;
            my = -my;
        }
        let (mtx, mty) = miter(
            (x0 - pdx) + omx,
            (y0 - pdy) + omy,
            x0 + omx,
            y0 + omy,
            (dx + x0) + mx,
            (dy + y0) + my,
            x0 + mx,
            y0 + my,
        );
        let len_sq = (mtx - x0) * (mtx - x0) + (mty - y0) * (mty - y0);
        if len_sq < self.miter_limit_sq && len_sq >= 0.0 {
            self.emit_line_rev(mtx, mty, rev);
        }
    }
}

/// `Stroker.computeOffset`.
fn offset(lx: f64, ly: f64, w: f64) -> (f64, f64) {
    let len = lx * lx + ly * ly;
    if len == 0.0 {
        (0.0, 0.0)
    } else {
        let len = len.sqrt();
        ((ly * w) / len, -(lx * w) / len)
    }
}

/// `Stroker.computeMiter`.
#[allow(clippy::too_many_arguments)]
fn miter(x0: f64, y0: f64, x1: f64, y1: f64, x0p: f64, y0p: f64, x1p: f64, y1p: f64) -> (f64, f64) {
    let x10 = x1 - x0;
    let y10 = y1 - y0;
    let x10p = x1p - x0p;
    let y10p = y1p - y0p;
    let den = x10 * y10p - x10p * y10;
    let mut t = x10p * (y0 - y0p) - y10p * (x0 - x0p);
    t /= den;
    (x0 + t * x10, y0 + t * y10)
}

/// `LoopPipe.draw` of `path` with `new BasicStroke(width)` (square caps, mitred joins, limit 10) onto `out`:
/// `getStrokeSpans`' `strokeTo` with the picture as its clip, normalised to the nearest quarter (`NearestPixelQuarter`),
/// each closed subpath stroked without caps (`ClosedPathDetector`), the outline filled by its non-zero rule.
pub fn stroke(out: &mut Bits, path: &[Seg], width: f64) -> Result<(), Fault> {
    let mut spans = Spans::new(out, false);
    let w2 = width / 2.0;
    let miter_scaled = 10.0 * w2;
    let mut margin = w2 * std::f64::consts::SQRT_2;
    if margin < miter_scaled {
        margin = miter_scaled;
    }
    let (lox, loy, w, h) = (0.0f64, 0.0f64, f64::from(out.width), f64::from(out.height));
    let clip = [
        loy - 1e-3 + 0.25 - margin,
        loy + h + 1e-3 + 0.25 + margin,
        lox - 1e-3 + 0.25 - margin,
        lox + w + 1e-3 + 0.25 + margin,
    ];
    let mut s = Stroker {
        out: &mut spans,
        w2,
        miter_limit_sq: miter_scaled * miter_scaled,
        prev: CLOSE,
        sx0: 0.0,
        sy0: 0.0,
        sdx: 0.0,
        sdy: 0.0,
        cx0: 0.0,
        cy0: 0.0,
        cdx: 0.0,
        cdy: 0.0,
        smx: 0.0,
        smy: 0.0,
        cmx: 0.0,
        cmy: 0.0,
        reverse: Vec::new(),
        clip,
        c_out: 0,
        s_out: 0,
        opened: false,
        cap_start: false,
        closed_path: false,
    };
    let norm = |c: f64| (c + 0.25).floor() + 0.25;
    // The closed path detector holds a subpath's lines until its close or the next move.
    let mut held: Vec<(f64, f64)> = Vec::new();
    let flush = |s: &mut Stroker, held: &mut Vec<(f64, f64)>, closed: bool| -> Result<(), Fault> {
        s.closed_path = closed;
        for (x, y) in held.drain(..) {
            s.line_to(x, y)?;
        }
        Ok(())
    };
    let mut started = false;
    for seg in path {
        match *seg {
            Seg::Move(x, y) => {
                flush(&mut s, &mut held, false)?;
                s.move_to(norm(x), norm(y));
                started = true;
            }
            Seg::Line(x, y) => {
                if started {
                    held.push((norm(x), norm(y)));
                } else {
                    flush(&mut s, &mut held, false)?;
                    s.move_to(norm(x), norm(y));
                    started = true;
                }
            }
            Seg::Close => {
                if started {
                    flush(&mut s, &mut held, true)?;
                    s.close_path()?;
                }
            }
        }
    }
    flush(&mut s, &mut held, false)?;
    s.path_done();
    spans.fill(out)
}

// ---- drawLine (DrawLine.c, LineUtils.h) ----------------------------------------------------------------------------

/// `drawLine(x1, y1, x2, y2)` with the default stroke, both ends inside the picture, on a one-bit picture
/// (`TYPE_BYTE_BINARY`). A sloped line is stepped by AnyByteBinary.h's `DEFINE_BYTE_BINARY_SOLID_DRAWLINE` as one bit
/// offset from the start of its first row, a row a byte stride of bits: a pixel on a row above that one has a negative
/// offset, whose byte and bit `DeclareByteBinaryInitialLoadVars` take by C's division toward zero, so that it lands
/// past the byte's bits and is not drawn unless the offset is a whole byte's.
pub fn line(out: &mut Bits, x1: i32, y1: i32, x2: i32, y2: i32) -> Result<(), Fault> {
    let inside = |x: i32, y: i32| (0..out.width).contains(&x) && (0..out.height).contains(&y);
    if !inside(x1, y1) || !inside(x2, y2) {
        return Err(Fault::not_built("drawLine's clipping of a line that leaves the picture"));
    }
    if y1 == y2 {
        let (a, b) = if x1 < x2 { (x1, x2) } else { (x2, x1) };
        return out.span(a, b + 1, y1);
    }
    if x1 == x2 {
        let (a, b) = if y1 < y2 { (y1, y2) } else { (y2, y1) };
        for y in a..=b {
            out.set(x1, y, true);
        }
        return Ok(());
    }
    let (dx, dy) = (x2 - x1, y2 - y1);
    let (ax, ay) = (dx.abs(), dy.abs());
    let xmajor = ax >= ay;
    let (errmajor, errminor, steps) = if xmajor { (ay * 2, ax * 2, ax + 1) } else { (ax * 2, ay * 2, ay + 1) };
    let mut error = -(errminor / 2) + errmajor;
    let errminor = errminor - errmajor;
    let (sx, sy) = (dx.signum(), dy.signum());
    let stride = (out.width + 7) / 8 * 8;
    let (mut x, mut y) = (x1, y1);
    for _ in 0..steps {
        let offset = x + (y - y1) * stride;
        if offset >= 0 || offset % 8 == 0 {
            out.set(x, y, true);
        }
        if error < 0 {
            if xmajor {
                x += sx
            } else {
                y += sy
            }
            error += errmajor;
        } else {
            x += sx;
            y += sy;
            error -= errminor;
        }
    }
    Ok(())
}
