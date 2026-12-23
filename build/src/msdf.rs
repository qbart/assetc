//! Multi-channel signed distance fields of glyph outlines, after Chlumsky's msdfgen; see
//! docs/features/fonts.md#msdf.

/// A point or vector in pixels, y up.
pub type P = [f32; 2];

/// Straight segments per curve when measuring distances.
pub const CURVE_SEGMENTS: usize = 16;

fn sub(a: P, b: P) -> P {
    [a[0] - b[0], a[1] - b[1]]
}
fn dot(a: P, b: P) -> f32 {
    a[0] * b[0] + a[1] * b[1]
}
fn cross(a: P, b: P) -> f32 {
    a[0] * b[1] - a[1] * b[0]
}
fn length(a: P) -> f32 {
    dot(a, a).sqrt()
}
fn normalize(a: P) -> P {
    let l = length(a);
    if l > 0.0 {
        [a[0] / l, a[1] / l]
    } else {
        [0.0, 0.0]
    }
}
fn lerp(a: P, b: P, t: f32) -> P {
    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t]
}

/// One edge of a contour: a line, quadratic or cubic Bézier curve, by its control points.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Edge {
    Line(P, P),
    Quad(P, P, P),
    Cubic(P, P, P, P),
}

impl Edge {
    pub fn start(&self) -> P {
        match *self {
            Self::Line(a, _) | Self::Quad(a, ..) | Self::Cubic(a, ..) => a,
        }
    }

    pub fn end(&self) -> P {
        match *self {
            Self::Line(_, b) | Self::Quad(_, _, b) | Self::Cubic(.., b) => b,
        }
    }

    /// All control points the same: nothing to draw.
    pub fn is_degenerate(&self) -> bool {
        match *self {
            Self::Line(a, b) => a == b,
            Self::Quad(a, b, c) => a == b && b == c,
            Self::Cubic(a, b, c, d) => a == b && b == c && c == d,
        }
    }

    pub fn point(&self, t: f32) -> P {
        match *self {
            Self::Line(a, b) => lerp(a, b, t),
            Self::Quad(a, b, c) => lerp(lerp(a, b, t), lerp(b, c, t), t),
            Self::Cubic(a, b, c, d) => {
                let (ab, bc, cd) = (lerp(a, b, t), lerp(b, c, t), lerp(c, d, t));
                lerp(lerp(ab, bc, t), lerp(bc, cd, t), t)
            }
        }
    }

    /// The direction of travel at `t` (not normalized); at an end where control points
    /// coincide, toward the next distinct one.
    pub fn direction(&self, t: f32) -> P {
        let d = match *self {
            Self::Line(a, b) => sub(b, a),
            Self::Quad(a, b, c) => lerp(sub(b, a), sub(c, b), t),
            Self::Cubic(a, b, c, d) => {
                let (ab, bc, cd) = (sub(b, a), sub(c, b), sub(d, c));
                lerp(lerp(ab, bc, t), lerp(bc, cd, t), t)
            }
        };
        if d != [0.0, 0.0] {
            return d;
        }
        match *self {
            Self::Line(a, b) => sub(b, a),
            Self::Quad(a, _, c) => sub(c, a),
            Self::Cubic(a, _, c, d) if t <= 0.5 => {
                if c != a {
                    sub(c, a)
                } else {
                    sub(d, a)
                }
            }
            Self::Cubic(a, b, _, d) => {
                if d != b {
                    sub(d, b)
                } else {
                    sub(d, a)
                }
            }
        }
    }

    /// The edge from `t0` to `t1` along it.
    fn part(&self, t0: f32, t1: f32) -> Self {
        // A Bézier's piece between t0 and t1 is again one, its control points the blossom.
        let at = |ts: &[f32]| -> P {
            let mut points: Vec<P> = match *self {
                Self::Line(a, b) => vec![a, b],
                Self::Quad(a, b, c) => vec![a, b, c],
                Self::Cubic(a, b, c, d) => vec![a, b, c, d],
            };
            for &t in ts {
                points = points.windows(2).map(|w| lerp(w[0], w[1], t)).collect();
            }
            points[0]
        };
        match self {
            Self::Line(..) => Self::Line(at(&[t0]), at(&[t1])),
            Self::Quad(..) => Self::Quad(at(&[t0, t0]), at(&[t0, t1]), at(&[t1, t1])),
            Self::Cubic(..) => Self::Cubic(
                at(&[t0, t0, t0]),
                at(&[t0, t0, t1]),
                at(&[t0, t1, t1]),
                at(&[t1, t1, t1]),
            ),
        }
    }

    /// Points along it: both ends of a line, `CURVE_SEGMENTS + 1` along a curve.
    pub fn flatten(&self) -> Vec<P> {
        match self {
            Self::Line(a, b) => vec![*a, *b],
            _ => (0..=CURVE_SEGMENTS)
                .map(|k| self.point(k as f32 / CURVE_SEGMENTS as f32))
                .collect(),
        }
    }
}

/// Channels an edge's distance is written to: bits 1 R, 2 G, 4 B.
type Color = u8;
const RED: Color = 1;
const GREEN: Color = 2;
const BLUE: Color = 4;
const YELLOW: Color = RED | GREEN;
const MAGENTA: Color = RED | BLUE;
const CYAN: Color = GREEN | BLUE;
const WHITE: Color = RED | GREEN | BLUE;

/// The next color of a run: cyan, magenta, yellow, cyan. With `banned`, a color sharing only
/// one channel with it gives the remaining one (msdfgen's `switchColor`).
fn switch_color(color: Color, banned: Color) -> Color {
    let combined = color & banned;
    if matches!(combined, RED | GREEN | BLUE) {
        return combined ^ WHITE;
    }
    if color == WHITE || color == 0 {
        return CYAN;
    }
    let shifted = color << 1;
    (shifted | shifted >> 3) & WHITE
}

/// Whether the joint from direction `a` into `b` (normalized) is a corner.
fn is_corner(a: P, b: P) -> bool {
    dot(a, b) <= 0.0 || cross(a, b).abs() > 3f32.sin()
}

/// The run of `i` among `n` edges of a teardrop: 0, 1 or 2 (msdfgen's symmetrical
/// trichotomy).
fn trichotomy(i: usize, n: usize) -> usize {
    let x = 3.0 + 2.875 * i as f64 / (n - 1) as f64 - 1.4375 + 0.5;
    (x.floor() as i64 - 2).clamp(0, 2) as usize
}

/// A contour's edges with their colors; see docs/features/fonts.md#msdf (corners, coloring).
pub fn color_contour(edges: &[Edge]) -> Vec<(Edge, Color)> {
    let n = edges.len();
    if n == 0 {
        return Vec::new();
    }
    let mut corners = Vec::new();
    let mut previous = normalize(edges[n - 1].direction(1.0));
    for (i, edge) in edges.iter().enumerate() {
        if is_corner(previous, normalize(edge.direction(0.0))) {
            corners.push(i);
        }
        previous = normalize(edge.direction(1.0));
    }
    match corners.len() {
        0 => edges.iter().map(|&e| (e, WHITE)).collect(),
        1 => {
            // A teardrop: three runs from the corner, splitting edges into thirds when there
            // are fewer than three.
            let corner = corners[0];
            let ordered = (0..n).map(|i| edges[(corner + i) % n]);
            let parts: Vec<Edge> = if n < 3 {
                ordered
                    .flat_map(|e| {
                        [
                            e.part(0.0, 1.0 / 3.0),
                            e.part(1.0 / 3.0, 2.0 / 3.0),
                            e.part(2.0 / 3.0, 1.0),
                        ]
                    })
                    .collect()
            } else {
                ordered.collect()
            };
            let colors = [MAGENTA, WHITE, YELLOW];
            let m = parts.len();
            parts
                .into_iter()
                .enumerate()
                .map(|(i, e)| (e, colors[trichotomy(i, m)]))
                .collect()
        }
        count => {
            let mut out = vec![(edges[0], WHITE); n];
            let start = corners[0];
            let mut spline = 0;
            let mut color = switch_color(WHITE, 0);
            let first = color;
            for i in 0..n {
                let index = (start + i) % n;
                if spline + 1 < count && corners[spline + 1] == index {
                    spline += 1;
                    let banned = if spline == count - 1 { first } else { 0 };
                    color = switch_color(color, banned);
                }
                out[index] = (edges[index], color);
            }
            out
        }
    }
}

/// Non-zero winding of the closed polylines `lines` around `p`.
fn winding(lines: &[[P; 2]], p: P) -> i32 {
    let mut winding = 0;
    for &[a, b] in lines {
        let c = cross(sub(b, a), sub(p, a));
        if a[1] <= p[1] && b[1] > p[1] && c > 0.0 {
            winding += 1;
        } else if b[1] <= p[1] && a[1] > p[1] && c < 0.0 {
            winding -= 1;
        }
    }
    winding
}

/// Distance from `p` to the polylines `lines`.
fn nearest(lines: &[[P; 2]], p: P) -> f32 {
    lines
        .iter()
        .map(|&[a, b]| {
            let d = sub(b, a);
            let l = dot(d, d);
            let t = if l > 0.0 {
                (dot(sub(p, a), d) / l).clamp(0.0, 1.0)
            } else {
                0.0
            };
            let e = sub(lerp(a, b, t), p);
            dot(e, e)
        })
        .fold(f32::MAX, f32::min)
        .sqrt()
}

/// The true signed distance (positive inside) from `p` to the outline drawn by `lines`.
pub fn signed_distance(lines: &[[P; 2]], p: P) -> f32 {
    let d = nearest(lines, p);
    if winding(lines, p) != 0 { d } else { -d }
}

/// An edge ready to measure: its color, polyline and which side of it is inside.
struct Measured {
    edge: Edge,
    color: Color,
    points: Vec<P>,
    inside_left: bool,
}

/// One edge's nearest point to a texel: true distance, how parallel the edge runs to the
/// line toward the texel there (for ties), and the signed pseudo-distance.
struct Near {
    distance: f32,
    parallel: f32,
    pseudo: f32,
}

impl Measured {
    fn near(&self, p: P) -> Near {
        let segments = self.points.len() - 1;
        let (mut best, mut at) = (f32::MAX, (0, 0.0));
        for (k, w) in self.points.windows(2).enumerate() {
            let d = sub(w[1], w[0]);
            let l = dot(d, d);
            let t = if l > 0.0 {
                (dot(sub(p, w[0]), d) / l).clamp(0.0, 1.0)
            } else {
                0.0
            };
            let e = sub(lerp(w[0], w[1], t), p);
            let d2 = dot(e, e);
            if d2 < best {
                (best, at) = (d2, (k, t));
            }
        }
        let t = (at.0 as f32 + at.1) / segments as f32;
        let q = lerp(self.points[at.0], self.points[at.0 + 1], at.1);
        let distance = best.sqrt();
        let end = (t <= 0.0 || t >= 1.0).then_some(t.clamp(0.0, 1.0));
        let direction = normalize(self.edge.direction(end.unwrap_or(t)));
        let toward = sub(p, q);
        let side = cross(direction, toward);
        // Past an end: the distance to the tangent line extended there.
        let magnitude = if end.is_some() { side.abs() } else { distance };
        let inside = (side > 0.0) == self.inside_left;
        Near {
            distance,
            parallel: dot(direction, normalize(toward)).abs(),
            pseudo: if inside { magnitude } else { -magnitude },
        }
    }
}

/// A distance in pixels as a texel value: `spread` pixels from the edge reach 0 or 255.
fn encode(distance: f32, spread: f32, on_edge: f32) -> u8 {
    (on_edge + distance * on_edge / spread)
        .round()
        .clamp(0.0, 255.0) as u8
}

/// The RGBA MSDF of one glyph, `width` × `height` texels, rows top to bottom; texel
/// `(column, row)` is centered at `(x0 + column + 0.5, -(y0 + row + 0.5))` in the contours'
/// space. See docs/features/fonts.md#msdf.
pub fn glyph(
    contours: &[Vec<Edge>],
    (x0, y0, width, height): (i32, i32, usize, usize),
    spread: f32,
    on_edge: f32,
) -> Vec<[u8; 4]> {
    let lines: Vec<[P; 2]> = contours
        .iter()
        .flatten()
        .flat_map(|e| {
            let points = e.flatten();
            points.windows(2).map(|w| [w[0], w[1]]).collect::<Vec<_>>()
        })
        .collect();
    // Colored edges that are part of the outline, with their inside side.
    let edges: Vec<Measured> = contours
        .iter()
        .flat_map(|c| color_contour(c))
        .filter_map(|(edge, color)| {
            let m = edge.point(0.5);
            let d = normalize(edge.direction(0.5));
            let normal = [-d[1], d[0]];
            let probe = |s: f32| winding(&lines, [m[0] + normal[0] * s, m[1] + normal[1] * s]) != 0;
            let (left, right) = (probe(1.0 / 64.0), probe(-1.0 / 64.0));
            (left != right).then(|| Measured {
                edge,
                color,
                points: edge.flatten(),
                inside_left: left,
            })
        })
        .collect();

    let mut texels = Vec::with_capacity(width * height);
    let mut nears = Vec::with_capacity(edges.len());
    for row in 0..height {
        for column in 0..width {
            let p = [
                x0 as f32 + column as f32 + 0.5,
                -(y0 as f32 + row as f32 + 0.5),
            ];
            let truth = signed_distance(&lines, p);
            nears.clear();
            nears.extend(edges.iter().map(|e| e.near(p)));
            let channel = |bit: Color| {
                let mut best: Option<&Near> = None;
                for (e, n) in edges.iter().zip(&nears) {
                    if e.color & bit == 0 {
                        continue;
                    }
                    best = match best {
                        Some(b)
                            if b.distance < n.distance - 1e-4
                                || (n.distance - b.distance).abs() <= 1e-4
                                    && b.parallel <= n.parallel =>
                        {
                            Some(b)
                        }
                        _ => Some(n),
                    };
                }
                encode(best.map_or(truth, |n| n.pseudo), spread, on_edge)
            };
            texels.push([
                channel(RED),
                channel(GREEN),
                channel(BLUE),
                encode(truth, spread, on_edge),
            ]);
        }
    }
    correct_clashes(
        &mut texels,
        width,
        height,
        1.001 * on_edge / (255.0 * spread),
    );
    // Sign correction: the median falls back to the true distance where they disagree.
    for t in &mut texels {
        if (median(*t) >= 128) != (t[3] >= 128) {
            *t = [t[3], t[3], t[3], t[3]];
        }
    }
    texels
}

fn median([r, g, b, _]: [u8; 4]) -> u8 {
    r.max(g).min(r.min(g).max(b))
}

/// Whether texel `a` clashes with its neighbor `b` (msdfgen's legacy `detectClash`), values
/// normalized to 0–1.
fn clashes(a: [u8; 4], b: [u8; 4], threshold: f32) -> bool {
    let n = |v: u8| v as f32 / 255.0;
    let (mut a, mut b) = ([n(a[0]), n(a[1]), n(a[2])], [n(b[0]), n(b[1]), n(b[2])]);
    // Pairs ordered from the largest difference to the smallest.
    if (b[0] - a[0]).abs() < (b[1] - a[1]).abs() {
        a.swap(0, 1);
        b.swap(0, 1);
    }
    if (b[1] - a[1]).abs() < (b[2] - a[2]).abs() {
        a.swap(1, 2);
        b.swap(1, 2);
        if (b[0] - a[0]).abs() < (b[1] - a[1]).abs() {
            a.swap(0, 1);
            b.swap(0, 1);
        }
    }
    (b[1] - a[1]).abs() >= threshold
        && !(b[0] == b[1] && b[0] == b[2])
        && (a[2] - 0.5).abs() >= (b[2] - 0.5).abs()
}

/// Sets R, G and B of every texel clashing with a neighbor to their median; all are found
/// first, then changed.
fn correct_clashes(texels: &mut [[u8; 4]], width: usize, height: usize, threshold: f32) {
    let at = |x: usize, y: usize| texels[y * width + x];
    let mut found = Vec::new();
    for y in 0..height {
        for x in 0..width {
            let t = at(x, y);
            let clash = (x > 0 && clashes(t, at(x - 1, y), threshold))
                || (x + 1 < width && clashes(t, at(x + 1, y), threshold))
                || (y > 0 && clashes(t, at(x, y - 1), threshold))
                || (y + 1 < height && clashes(t, at(x, y + 1), threshold));
            if clash {
                found.push(y * width + x);
            }
        }
    }
    for i in found {
        let m = median(texels[i]);
        texels[i] = [m, m, m, texels[i][3]];
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn square(size: f32) -> Vec<Edge> {
        let [a, b, c, d] = [[0.0, 0.0], [size, 0.0], [size, size], [0.0, size]];
        // Counter-clockwise, as TrueType outer contours are not: winding sign does not matter.
        vec![
            Edge::Line(a, b),
            Edge::Line(b, c),
            Edge::Line(c, d),
            Edge::Line(d, a),
        ]
    }

    #[test]
    fn colors_cycle_and_differ_at_the_first_corner() {
        let colored = color_contour(&square(10.0));
        let colors: Vec<Color> = colored.iter().map(|c| c.1).collect();
        assert_eq!(colors, [CYAN, MAGENTA, YELLOW, MAGENTA]);
        // Three corners: the last run would repeat cyan; it differs from both neighbors.
        let triangle = vec![
            Edge::Line([0.0, 0.0], [10.0, 0.0]),
            Edge::Line([10.0, 0.0], [0.0, 10.0]),
            Edge::Line([0.0, 10.0], [0.0, 0.0]),
        ];
        let colors: Vec<Color> = color_contour(&triangle).iter().map(|c| c.1).collect();
        assert_eq!(colors, [CYAN, MAGENTA, YELLOW]);
        // Smooth: white.
        let circle = vec![
            Edge::Quad([1.0, 0.0], [1.0, 1.0], [0.0, 1.0]),
            Edge::Quad([0.0, 1.0], [-1.0, 1.0], [-1.0, 0.0]),
            Edge::Quad([-1.0, 0.0], [-1.0, -1.0], [0.0, -1.0]),
            Edge::Quad([0.0, -1.0], [1.0, -1.0], [1.0, 0.0]),
        ];
        assert!(color_contour(&circle).iter().all(|c| c.1 == WHITE));
    }

    #[test]
    fn a_teardrop_splits_into_three_runs() {
        // One corner at the origin: a single curve leaving and coming back.
        let drop = vec![Edge::Cubic(
            [0.0, 0.0],
            [10.0, 10.0],
            [-10.0, 10.0],
            [0.0, 0.0],
        )];
        let colored = color_contour(&drop);
        let colors: Vec<Color> = colored.iter().map(|c| c.1).collect();
        assert_eq!(colors, [MAGENTA, WHITE, YELLOW]);
        assert_eq!(colored[0].0.start(), [0.0, 0.0]);
        assert_eq!(colored[2].0.end(), [0.0, 0.0]);
        let joint = colored[0].0.end();
        let again = colored[1].0.start();
        assert!((joint[0] - again[0]).abs() < 1e-5 && (joint[1] - again[1]).abs() < 1e-5);
    }

    #[test]
    fn corners_stay_sharp_in_the_median() {
        // A 20 px square, 6 px spread: the texel just outside a corner, diagonally, is
        // outside in the median, as the true distance says.
        let texels = glyph(&[square(20.0)], (-6, -26, 32, 32), 6.0, 128.0);
        let at = |x: f32, y: f32| {
            let (column, row) = ((x + 6.0 - 0.5) as usize, (-y - -26.0 - 0.5) as usize);
            texels[row * 32 + column]
        };
        // Inside near the corner and in the middle; outside past the corner.
        assert!(median(at(19.5, 19.5)) > 128);
        assert!(median(at(10.5, 10.5)) > 128);
        assert!(median(at(20.5, 20.5)) < 128);
        // Along an edge, the median is the true distance.
        let mid = at(10.5, 18.5);
        assert!((median(mid) as i32 - mid[3] as i32).abs() <= 1);
        // The corner's own texel: the median keeps the corner, A rounds it.
        let corner = at(20.5, 20.5);
        assert!(median(corner) >= corner[3]);
    }

    #[test]
    fn overlapping_edges_are_left_out() {
        // Two squares overlapping: the inner halves of their edges are inside the other.
        let mut b = square(10.0);
        for e in &mut b {
            if let Edge::Line(p, q) = e {
                *p = [p[0] + 5.0, p[1]];
                *q = [q[0] + 5.0, q[1]];
            }
        }
        let texels = glyph(&[square(10.0), b], (-6, -16, 27, 22), 6.0, 128.0);
        // Where the squares overlap is inside, on R, G, B and A.
        let center = texels[(16 - 5) * 27 + (6 + 7)];
        assert!(median(center) > 128 && center[3] > 128);
    }
}
