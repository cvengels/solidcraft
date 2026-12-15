//! Maths for a solid of flat faces unfolded into flat parts that print and fold back into it
//! (SolidCraft's Unfold for Printing, #13905): a face's plane and outline, how two faces meet at
//! an edge, the turn that lays a face flat about a bend, the smallest rectangle round a flat part
//! and whether two flat faces lie on each other, the plane two walls share at an edge (a mitre),
//! and the core and fingers of a joint that holds a fold. SolidCraft keeps the print's choices
//! (which edges bend, the wall, the joints, their defaults and refusal text), builds the walls
//! with its kernel and calls this for the quantities it needs.
//!
//! A face is its plane (its normal `x × y` points out of the material) and its corners, the outer
//! loop first. Every function takes plain values and returns a value, `None` or a typed refusal
//! on degenerate input (a zero direction, an empty loop, a number that is not finite); none
//! panics.
//!
//! Not upstream. Deviations: none (no upstream counterpart). No recursion.

use cad_values::{Loop2, Plane, Region2, Vec2, Vec3};

use crate::det;
use crate::prelude::*;

/// The normal of a face lying on `plane`, out of the material: `x × y`.
pub fn face_normal(plane: &Plane) -> Vec3 {
    plane.x.cross(plane.y)
}

/// `p` in `plane`'s own coordinates.
pub fn in_plane(plane: &Plane, p: Vec3) -> Vec2 {
    let d = p - plane.origin;
    Vec2::new(d.dot(plane.x), d.dot(plane.y))
}

/// How far `p` lies in front of `plane` (along its normal), and its foot in the plane.
pub fn off_plane(plane: &Plane, p: Vec3) -> (f64, Vec3) {
    let n = face_normal(plane);
    let off = (p - plane.origin).dot(n);
    (off, p - n * off)
}

/// Whether `q` lies inside `loops` (even-odd over all of them: inside the outer loop and outside
/// its holes).
pub fn inside_loops(loops: &[Vec<Vec2>], q: Vec2) -> bool {
    let mut inside = false;
    for lp in loops {
        let n = lp.len();
        for i in 0..n {
            let (Some(a), Some(b)) = (lp.get(i), lp.get((i + 1) % n)) else {
                continue;
            };
            if crosses_ray(*a, *b, q) {
                inside = !inside;
            }
        }
    }
    inside
}

/// Whether the segment `a`–`b` crosses the ray from `q` toward +x.
fn crosses_ray(a: Vec2, b: Vec2, q: Vec2) -> bool {
    (a.y > q.y) != (b.y > q.y) && q.x < a.x + (q.y - a.y) / (b.y - a.y) * (b.x - a.x)
}

/// Whether `p`, a point in `plane`, lies inside the face on it whose corners are `loops`.
pub fn face_contains(plane: &Plane, loops: &[Vec<Vec3>], p: Vec3) -> bool {
    let q = in_plane(plane, p);
    let mut inside = false;
    for lp in loops {
        let n = lp.len();
        for i in 0..n {
            let (Some(a), Some(b)) = (lp.get(i), lp.get((i + 1) % n)) else {
                continue;
            };
            if crosses_ray(in_plane(plane, *a), in_plane(plane, *b), q) {
                inside = !inside;
            }
        }
    }
    inside
}

/// How far `p` lies from the outline whose corners are `loops` (each loop closed).
pub fn outline_distance(loops: &[Vec<Vec3>], p: Vec3) -> f64 {
    let mut best = f64::INFINITY;
    for lp in loops {
        let n = lp.len();
        for i in 0..n {
            if let (Some(a), Some(b)) = (lp.get(i), lp.get((i + 1) % n)) {
                best = best.min(p.dist_to_segment(*a, *b));
            }
        }
    }
    best
}

/// How far `q` lies from the outline whose corners are `loops` (each loop closed), in the plane.
pub fn loops_distance(loops: &[Vec<Vec2>], q: Vec2) -> f64 {
    let mut best = f64::INFINITY;
    for lp in loops {
        let n = lp.len();
        for i in 0..n {
            let (Some(a), Some(b)) = (lp.get(i), lp.get((i + 1) % n)) else {
                continue;
            };
            let ab = *b - *a;
            let t = if ab.dot(ab) > 0.0 {
                ((q - *a).dot(ab) / ab.dot(ab)).clamp(0.0, 1.0)
            } else {
                0.0
            };
            best = best.min((q - (*a + ab * t)).len());
        }
    }
    best
}

/// A point well inside the face on `plane` with corners `loops`: of the middles of the triangles
/// of its outer loop's corners, the one inside the face farthest from its outline.
pub fn inner_point(plane: &Plane, loops: &[Vec<Vec3>]) -> Option<Vec3> {
    let lp = loops.first()?;
    let n = lp.len();
    let mut best: Option<(Vec3, f64)> = None;
    for i in 0..n {
        for j in 1..n.saturating_sub(1) {
            let (Some(a), Some(b), Some(c)) =
                (lp.get(i), lp.get((i + j) % n), lp.get((i + j + 1) % n))
            else {
                continue;
            };
            let p = (*a + *b + *c) * (1.0 / 3.0);
            if !face_contains(plane, loops, p) {
                continue;
            }
            let d = outline_distance(loops, p);
            if best.is_none_or(|(_, far)| d > far) {
                best = Some((p, d));
            }
        }
    }
    best.map(|(p, _)| p)
}

/// The face on `plane` with corners `loops` as a region in the plane: the loop of the largest
/// area its outline, the others its holes.
pub fn face_region(plane: &Plane, loops: &[Vec<Vec3>]) -> Region2 {
    let mut flat: Vec<(f64, Loop2)> = loops
        .iter()
        .map(|lp| {
            let pts: Vec<Vec2> = lp.iter().map(|p| in_plane(plane, *p)).collect();
            let n = pts.len();
            let area: f64 = (0..n)
                .filter_map(|i| Some(pts.get(i)?.cross(*pts.get((i + 1) % n)?)))
                .sum::<f64>()
                / 2.0;
            (area.abs(), Loop2::polygon(&pts))
        })
        .collect();
    flat.sort_by(|a, b| b.0.total_cmp(&a.0));
    let mut it = flat.into_iter().map(|(_, lp)| lp);
    Region2 {
        outer: it.next().unwrap_or_default(),
        holes: it.collect(),
    }
}

/// Whether `points` lie on one straight line, within `tol` of the segment from the first to the
/// last, which are more than `tol` apart.
pub fn on_one_line(points: &[Vec3], tol: f64) -> bool {
    let (Some(a), Some(b)) = (points.first(), points.last()) else {
        return false;
    };
    points.len() >= 2 && a.dist(*b) > tol && points.iter().all(|p| p.dist_to_segment(*a, *b) <= tol)
}

/// How the two faces at an edge meet.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum EdgeTurn {
    /// Round the outside of the body: a bend there folds by this angle (radians, the angle
    /// between the faces' outward normals), toward the material.
    Outside(f64),
    /// In an inside corner of the body.
    Inside,
    /// In one plane.
    Flat,
}

/// The unit direction of a straight edge from its first end to its second; none for one of no
/// length.
pub fn edge_direction(ends: (Vec3, Vec3)) -> Option<Vec3> {
    (ends.1 - ends.0).normalized()
}

/// The unit direction in a face with normal `normal`, square to its straight edge `ends`, from
/// the edge into the face. `contains` tells whether a point of the face's plane lies inside the
/// face. None for an edge of no length, or where the face lies on both sides of the edge or on
/// neither.
pub fn into_face(
    normal: Vec3,
    ends: (Vec3, Vec3),
    contains: impl Fn(Vec3) -> bool,
) -> Option<Vec3> {
    let along = ends.1 - ends.0;
    let side = normal.cross(along.normalized()?).normalized()?;
    let step = (along.len() * 1e-4).max(1e-7);
    let middle = (ends.0 + ends.1) * 0.5;
    match (
        contains(middle + side * step),
        contains(middle - side * step),
    ) {
        (true, false) => Some(side),
        (false, true) => Some(side * -1.0),
        _ => None,
    }
}

/// How two faces meet at an edge: `into` is the unit direction into the first face from the
/// edge ([`into_face`]), `na` and `nb` the two faces' normals. Round the outside of the body the
/// first face runs on behind the second's plane; in an inside corner, in front of it.
pub fn edge_turn(into: Vec3, na: Vec3, nb: Vec3) -> EdgeTurn {
    let lean = into.dot(nb);
    if lean < -1e-9 {
        EdgeTurn::Outside(det::acos(na.dot(nb).clamp(-1.0, 1.0)))
    } else if lean > 1e-9 {
        EdgeTurn::Inside
    } else {
        EdgeTurn::Flat
    }
}

/// The angle that turns a face with normal `from` about the unit `axis` until its normal is `to`
/// (right-handed about `axis`).
pub fn hinge_angle(axis: Vec3, from: Vec3, to: Vec3) -> f64 {
    det::atan2(axis.dot(from.cross(to)), from.dot(to))
}

/// The axis and angle that turn a face with normal `from` until its normal is `to`: about their
/// common square, or half a turn about `fallback` where they point opposite ways. No turn (about
/// +z) where they point the same way.
pub fn turn_onto(from: Vec3, to: Vec3, fallback: Vec3) -> (Vec3, f64) {
    let axis = from.cross(to);
    match axis.normalized() {
        Some(unit) => (unit, det::atan2(axis.len(), from.dot(to))),
        None if from.dot(to) < 0.0 => (fallback, std::f64::consts::PI),
        None => (Vec3::Z, 0.0),
    }
}

/// The move along the unit `normal` that brings `p` into the plane through `origin` square to it.
pub fn onto_plane(origin: Vec3, normal: Vec3, p: Vec3) -> Vec3 {
    normal * (origin - p).dot(normal)
}

/// The convex hull of `pts`, counter-clockwise (Andrew's monotone chain). Fewer than three
/// distinct points come back as they are, sorted.
pub fn convex_hull(mut pts: Vec<Vec2>) -> Vec<Vec2> {
    pts.sort_by(|a, b| a.x.total_cmp(&b.x).then(a.y.total_cmp(&b.y)));
    pts.dedup_by(|a, b| (a.x - b.x).abs() < 1e-12 && (a.y - b.y).abs() < 1e-12);
    if pts.len() < 3 {
        return pts;
    }
    let turn = |o: Vec2, a: Vec2, b: Vec2| (a - o).cross(b - o);
    let mut out: Vec<Vec2> = Vec::with_capacity(pts.len() * 2);
    for pass in 0..2 {
        let start = out.len();
        let run: Box<dyn Iterator<Item = &Vec2>> = if pass == 0 {
            Box::new(pts.iter())
        } else {
            Box::new(pts.iter().rev())
        };
        for p in run {
            while out.len() >= start + 2 {
                let (Some(a), Some(b)) = (out.get(out.len() - 2), out.last()) else {
                    break;
                };
                if turn(*a, *b, *p) > 1e-12 {
                    break;
                }
                out.pop();
            }
            out.push(*p);
        }
        out.pop();
    }
    out
}

/// A rectangle round a set of points in a plane.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MinRect {
    /// Its longer side.
    pub long: f64,
    /// Its shorter side.
    pub short: f64,
    /// Its corners, in order round it.
    pub corners: [Vec2; 4],
}

/// The rectangles round `pts` that lie along an edge of their hull: the smallest rectangle round
/// a set of points always lies along one, so these are all that need trying.
fn hull_rects(pts: &[Vec2]) -> Vec<MinRect> {
    let h = convex_hull(pts.to_vec());
    let n = h.len();
    let mut out = Vec::with_capacity(n.max(1));
    for i in 0..n.max(1) {
        // Along hull edge i (a single point or two: along x).
        let along = match (h.get(i), h.get((i + 1) % n.max(1))) {
            (Some(a), Some(b)) => (*b - *a).normalized().unwrap_or(Vec2::new(1.0, 0.0)),
            _ => Vec2::new(1.0, 0.0),
        };
        let across = Vec2::new(-along.y, along.x);
        let (mut u0, mut u1, mut v0, mut v1) = (
            f64::INFINITY,
            f64::NEG_INFINITY,
            f64::INFINITY,
            f64::NEG_INFINITY,
        );
        for p in &h {
            let (u, v) = (p.dot(along), p.dot(across));
            (u0, u1, v0, v1) = (u0.min(u), u1.max(u), v0.min(v), v1.max(v));
        }
        if !(u1 >= u0 && v1 >= v0) {
            continue;
        }
        let at = |u: f64, v: f64| along * u + across * v;
        let (w, d) = (u1 - u0, v1 - v0);
        out.push(MinRect {
            long: w.max(d),
            short: w.min(d),
            corners: [at(u0, v0), at(u1, v0), at(u1, v1), at(u0, v1)],
        });
    }
    out
}

impl MinRect {
    /// The rectangle of the least area round `pts`; none for no points.
    pub fn of(pts: &[Vec2]) -> Option<MinRect> {
        hull_rects(pts)
            .into_iter()
            .min_by(|a, b| (a.long * a.short).total_cmp(&(b.long * b.short)))
    }

    /// The rectangle of the least area round `pts` that fits a bed `width` by `depth` either way
    /// round, when one does: the smallest rectangle is not always the one that fits (a long thin
    /// bed).
    pub fn fitting(pts: &[Vec2], width: f64, depth: f64) -> Option<MinRect> {
        let (long, short) = (width.max(depth), width.min(depth));
        hull_rects(pts)
            .into_iter()
            .filter(|r| r.long <= long + 1e-9 && r.short <= short + 1e-9)
            .min_by(|a, b| (a.long * a.short).total_cmp(&(b.long * b.short)))
    }
}

/// Whether segments `a` and `b` cross at a point inside both (touching ends do not count).
/// `tol` is relative to the longer one.
pub fn segments_cross(a: (Vec2, Vec2), b: (Vec2, Vec2), tol: f64) -> bool {
    let side = |p: Vec2, q: Vec2, r: Vec2| (q - p).cross(r - p);
    let (d1, d2) = (side(a.0, a.1, b.0), side(a.0, a.1, b.1));
    let (d3, d4) = (side(b.0, b.1, a.0), side(b.0, b.1, a.1));
    let scale = (a.1 - a.0).len().max((b.1 - b.0).len()).max(1e-9);
    let t = tol * scale;
    ((d1 > t && d2 < -t) || (d1 < -t && d2 > t)) && ((d3 > t && d4 < -t) || (d3 < -t && d4 > t))
}

/// Whether two flat faces (their loops of corners) lie on each other: an edge of one crosses an
/// edge of the other, or a corner or an edge's middle of one lies inside the other, more than
/// `near` from its outline. Faces that only share an edge (two faces at a bend) do not.
pub fn faces_overlap(a: &[Vec<Vec2>], b: &[Vec<Vec2>], near: f64) -> bool {
    let segs = |loops: &[Vec<Vec2>]| -> Vec<(Vec2, Vec2)> {
        loops
            .iter()
            .flat_map(|lp| {
                (0..lp.len())
                    .filter_map(|i| Some((*lp.get(i)?, *lp.get((i + 1) % lp.len())?)))
                    .collect::<Vec<_>>()
            })
            .collect()
    };
    let (sa, sb) = (segs(a), segs(b));
    if sa
        .iter()
        .any(|x| sb.iter().any(|y| segments_cross(*x, *y, 1e-9)))
    {
        return true;
    }
    let deep = |pts: &[(Vec2, Vec2)], loops: &[Vec<Vec2>]| {
        pts.iter()
            .flat_map(|(p, q)| [*p, (*p + *q) * 0.5])
            .any(|p| inside_loops(loops, p) && loops_distance(loops, p) > near)
    };
    deep(&sa, b) || deep(&sb, a)
}

/// The direction and length of a flat edge from `p` to `q`; none for one of no length.
pub fn flat_edge(p: Vec2, q: Vec2) -> Option<(Vec2, f64)> {
    let d = q - p;
    Some((d.normalized()?, d.len()))
}

/// Where a point lies against a line through `origin` along the unit `along`: how far along it
/// its foot is, and how far from the line it lies.
pub fn along_line(origin: Vec3, along: Vec3, p: Vec3) -> (f64, f64) {
    let at = (p - origin).dot(along);
    (at, (p - (origin + along * at)).len())
}

/// Whether `along × into` points the way of `normal`: which side of a face's plane is out of the
/// body, in the frame of an edge running `along` and the direction `into` the face from it.
pub fn turns_out(along: Vec3, into: Vec3, normal: Vec3) -> bool {
    along.cross(into).dot(normal) > 0.0
}

/// The plane two walls share at an edge round the outside of the body, halfway between their
/// faces: through the edge (along `along`), and the line that runs from it into the material at
/// the same angle to both faces.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mitre {
    /// Square to the mitre plane, pointing away from the face it was made for.
    pub across: Vec3,
    /// In the mitre plane, square to the edge: `inward`, or its opposite with `flipped`.
    pub up: Vec3,
    /// From the edge into the material, at the same angle to both faces.
    pub inward: Vec3,
    /// Whether `up` points out of the material (so `across` keeps its side).
    pub flipped: bool,
}

/// The mitre of a face with normal `n` at an edge running `along` (unit), where it meets a face
/// with normal `n_other`; `into` is the unit direction into the face from the edge. None where
/// the faces are in one plane or the edge has no direction.
pub fn mitre(along: Vec3, n: Vec3, n_other: Vec3, into: Vec3) -> Option<Mitre> {
    let inward = ((n + n_other) * -1.0).normalized()?;
    let across = along.cross(inward);
    if across.dot(into) > 0.0 {
        Some(Mitre {
            across: across * -1.0,
            up: inward * -1.0,
            inward,
            flipped: true,
        })
    } else {
        Some(Mitre {
            across,
            up: inward,
            inward,
            flipped: false,
        })
    }
}

/// How far into the material from an edge that turns by `angle` a wall `wall` thick reaches on
/// the mitre plane ([`mitre`]).
pub fn mitre_depth(wall: f64, angle: f64) -> f64 {
    wall / det::cos(angle / 2.0)
}

/// The points of a cylinder round an edge, to look for what stands in it: along the edge from
/// `start` (along the unit `along`) between `lo` and `hi`, at each millimetre, on the edge itself
/// and at twelve directions round it (in the plane of the unit `u` and `v`) at `r` and `r / 2`.
pub fn sector_points(
    start: Vec3,
    along: Vec3,
    lo: f64,
    hi: f64,
    u: Vec3,
    v: Vec3,
    r: f64,
) -> Vec<Vec3> {
    let steps = (hi - lo).ceil().clamp(1.0, 100_000.0) as usize;
    let mut points = Vec::with_capacity((steps + 1) * 25);
    for i in 0..=steps {
        let on = start + along * (lo + (hi - lo) * i as f64 / steps as f64);
        points.push(on);
        for k in 0..12 {
            let (sin, cos) = det::sin_cos(f64::from(k) * std::f64::consts::PI / 6.0);
            let out_by = u * cos + v * sin;
            points.push(on + out_by * r);
            points.push(on + out_by * (r / 2.0));
        }
    }
    points
}

/// The film a bend turns on and the clearance between two walls that meet.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PrintFold {
    /// The film left under each bend.
    pub film: f64,
    /// How far two walls stay apart once folded.
    pub clearance: f64,
}

/// A press fit's nub: a cap of a ball, `radius` round on the finger's end face and `height` high.
/// The dimple it snaps into is the same cap.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PressFit {
    /// Its radius on the finger's end face.
    pub radius: f64,
    /// How far it stands out of the end face.
    pub height: f64,
}

impl PressFit {
    /// The radius of the ball the nub is a cap of.
    pub fn ball(&self) -> f64 {
        (self.radius * self.radius + self.height * self.height) / (2.0 * self.height)
    }
}

/// Where a joint on a bend runs: its core `d` from the bend's edge (on the outer skin) along the
/// line halfway between the two faces, inside the body; its fingers a sector `r` round the edge.
/// A press fit's nub sits at `nub` on the first face's fingers (from the edge into that face,
/// negative, and up from its outer skin): on the core, or where the core is no place for it,
/// nearer that face's wall ([`fold_core`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FoldCore {
    /// How far the core lies from the bend's edge, on the line halfway between the faces.
    pub d: f64,
    /// The radius of the sector of the fingers round the edge.
    pub r: f64,
    /// Where a press fit's nub sits, in the first face's frame at the edge.
    pub nub: Vec2,
}

/// The folds a joint on a bend takes (degrees).
pub const FOLD_JOINT_ANGLES: (f64, f64) = (30.0, 150.0);

/// The most fingers round a bend reach from its edge (mm).
pub const FOLD_REACH: f64 = 100.0;

/// Why a fold has no core for a joint ([`fold_core`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum FoldCoreRefused {
    /// The fold is not in [`FOLD_JOINT_ANGLES`] (its angle, degrees).
    Angle(f64),
    /// The wall round the core is not more than 0 and at most 20 mm.
    Wall,
    /// The core is not more than 0 and at most 40 mm across.
    Size,
    /// The fingers would reach more than [`FOLD_REACH`] round the bend.
    Reach,
    /// At this fold (degrees) the fingers have no room for a nub clear of the next finger in
    /// the flat.
    NubRoom(f64),
}

/// The core of a joint on a bend folded by `angle` (radians) in a wall `t` thick: a channel
/// (square, `half` its side each way, lined up with the wall of the finger it runs in) or a nub
/// (`round`, `half` its radius), `wall` from the face's outer skin and, with the film and the
/// clearance besides, from the other face's. The fingers are a sector round the edge large enough
/// for the core with its wall and for the corner where the two walls overlap once folded.
pub fn fold_core(
    t: f64,
    angle: f64,
    pf: PrintFold,
    half: f64,
    round: bool,
    wall: f64,
) -> Result<FoldCore, FoldCoreRefused> {
    let angle = angle.abs();
    let (lo, hi) = FOLD_JOINT_ANGLES;
    if !(angle.is_finite() && angle >= lo.to_radians() - 1e-6 && angle <= hi.to_radians() + 1e-6) {
        return Err(FoldCoreRefused::Angle(angle.to_degrees()));
    }
    if !(wall.is_finite() && wall > 0.0 && wall <= 20.0) {
        return Err(FoldCoreRefused::Wall);
    }
    if !(half.is_finite() && half > 0.0 && half <= 20.0) {
        return Err(FoldCoreRefused::Size);
    }
    let (sin, cos) = det::sin_cos(angle);
    let (s2, c2) = det::sin_cos(angle / 2.0);
    let m = pf.film + pf.clearance;
    // How far the core's outline reaches toward the other face's outer skin.
    let reach = if round {
        half
    } else {
        half * (sin + cos.abs())
    };
    let d = ((reach + m + wall) / c2).max((half + wall) / c2);
    let far = if round {
        d + half
    } else {
        det::hypot(d * s2 + half, d * c2 + half)
    };
    // The corner both walls fill once folded, and the line beside the other's film at the inner skin.
    let keep_top = (t * cos - m) / sin;
    let corner = (t / c2).max(t / sin).max(det::hypot(keep_top, t));
    let over = (t * 0.05).max(1e-3);
    let r = (far + wall).max(corner + 0.05).max(t + over + 0.05);
    if !(d.is_finite() && r.is_finite() && r <= FOLD_REACH) {
        return Err(FoldCoreRefused::Reach);
    }
    // A nub stands out of its finger's end face into the next finger's stretch of the bend. In
    // the flat that finger is the other face's, mirrored across the edge: it lies where
    // `x·sin + z·cos` is at least `m`, and the nub must print clear of it. At a small fold it
    // covers the core; the nub then goes as low as its wall lets it once folded (the other
    // face's finger starts `m` above this one's outer skin), and as far toward this face's wall
    // as clears the other's finger in the flat.
    let core = Vec2::new(-d * s2, d * c2);
    let gap = pf.clearance.max(0.05);
    let clear_of_mirror = |p: Vec2| p.x * sin + p.y * cos <= m - half - gap + 1e-9;
    let nub = if !round || clear_of_mirror(core) {
        core
    } else {
        let z = m + half + wall;
        let low = Vec2::new((m - half - gap - z * cos) / sin, z);
        if !(low.x * sin - low.y * cos <= -m - half) {
            return Err(FoldCoreRefused::NubRoom(angle.to_degrees()));
        }
        low
    };
    // The fingers reach round the nub with its wall too.
    let r = r.max(nub.len() + half + wall);
    if !(r <= FOLD_REACH) {
        return Err(FoldCoreRefused::Reach);
    }
    Ok(FoldCore { d, r, nub })
}
