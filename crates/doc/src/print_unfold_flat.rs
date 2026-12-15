//! Unfold for Printing, laid flat: every face of the pattern turned about its bends onto the
//! plane of the base face ([`FlatLayout`]), the pattern split into parts at the bends chosen for
//! it, each part beside the last, and the smallest rectangle round each part, to tell whether it
//! fits a printer's bed ([`MinRect`]).
//!
//! A face hangs on its parent by a bend: turned about that edge until its normal is its
//! parent's, it lies in its parent's plane on the other side of the edge, so the whole pattern
//! lies in the base face's plane with every outer face the same way up. A bend that is split
//! starts a part of its own there: the face across it is laid out as if it had folded, then its
//! part is moved clear of the others. The two faces at a cut, and at a split, each keep the edge:
//! the pair is found again by the edge's index.
//!
//! A carved-out group is a part of its own too: its first face is turned onto the base face's
//! plane the same way up, and the group's other faces about their bends from there.

use cad_geom::print_unfold as geom;
use cad_values::{Vec2, Vec3};

use crate::print_unfold::{UnfoldGraph, UnfoldLayout};
use crate::{DocError, IDENTITY, Mat, Result, apply_point, mat_mul, rigid};

/// The gap left between two parts of a split pattern (mm).
pub const PART_GAP: f64 = 10.0;

/// The smallest rectangle round a set of points in a plane.
pub use cad_geom::print_unfold::MinRect;

/// A part of the flat pattern: faces that hang together by bends that are not split.
#[derive(Clone, Debug)]
pub struct FlatPart {
    /// The face the part starts at: the base face, the first face of a carved-out group, or the
    /// face across a split bend.
    pub root: usize,
    /// The carved-out group its faces are in.
    pub group: Option<usize>,
    pub faces: Vec<usize>,
    /// The smallest rectangle round it.
    pub rect: Option<MinRect>,
    /// Pairs of its faces that lie on each other in the flat.
    pub overlaps: Vec<(usize, usize)>,
}

/// The pattern laid flat.
#[derive(Clone, Debug)]
pub struct FlatLayout {
    /// Per face: the move that takes it from the body onto the flat.
    pub moves: Vec<Mat>,
    /// Per face: the part it is in.
    pub part: Vec<usize>,
    pub parts: Vec<FlatPart>,
}

impl UnfoldGraph {
    /// The pattern `layout` laid flat on the base face's plane, split at the bends `splits`
    /// (edges that are bends of the layout), each part [`PART_GAP`] beside the last.
    pub fn flat(&self, layout: &UnfoldLayout, splits: &[usize]) -> Result<FlatLayout> {
        if !layout.complete() {
            return Err(DocError::Invalid("the pattern can't be laid flat before every face hangs on it".into()));
        }
        let n = self.faces.len();
        // Faces in the order they hang: a face after the face it hangs on.
        let mut order = vec![layout.base];
        order.extend(layout.roots.iter().copied().filter(|f| *f != layout.base));
        let mut at = 0;
        while let Some(&f) = order.get(at) {
            at += 1;
            for (g, p) in layout.parent.iter().enumerate() {
                if p.is_some_and(|(parent, _)| parent == f) && !order.contains(&g) {
                    order.push(g);
                }
            }
        }
        if order.len() != n {
            return Err(DocError::Invalid("the pattern's faces do not all hang from the base face".into()));
        }
        let mut moves = vec![IDENTITY; n];
        let mut part = vec![0usize; n];
        let mut roots = vec![layout.base];
        // A group's first face, turned onto the base face's plane the same way up.
        if let Some(base) = self.faces.get(layout.base) {
            let down = base.normal();
            for f in &layout.roots {
                let Some(face) = self.faces.get(*f) else { continue };
                let (axis, angle) = geom::turn_onto(face.normal(), down, face.plane.x);
                let turn = rigid(Vec3::ZERO, face.plane.origin, axis, angle);
                let lift = geom::onto_plane(base.plane.origin, down, apply_point(&turn, face.plane.origin));
                if let (Some(slot), Some(p)) = (moves.get_mut(*f), part.get_mut(*f)) {
                    *slot = mat_mul(&rigid(lift, Vec3::ZERO, Vec3::Z, 0.0), &turn);
                    roots.push(*f);
                    *p = roots.len() - 1;
                }
            }
        }
        for &f in order.iter().skip(1) {
            let Some((parent, e)) = layout.parent.get(f).copied().flatten() else { continue };
            let (Some(edge), Some(face), Some(on)) = (self.edges.get(e), self.faces.get(f), self.faces.get(parent)) else { continue };
            let Some(axis) = edge.direction() else { continue };
            let angle = geom::hinge_angle(axis, face.normal(), on.normal());
            let turn = rigid(Vec3::ZERO, edge.ends.0, axis, angle);
            let (Some(above), Some(slot)) = (moves.get(parent).copied(), moves.get_mut(f)) else { continue };
            *slot = mat_mul(&above, &turn);
            let own = if splits.contains(&e) {
                roots.push(f);
                roots.len() - 1
            } else {
                part.get(parent).copied().unwrap_or(0)
            };
            if let Some(p) = part.get_mut(f) {
                *p = own;
            }
        }
        let flat_loops = |f: usize, moves: &[Mat]| -> Vec<Vec<Vec2>> {
            let (Some(face), Some(m)) = (self.faces.get(f), moves.get(f)) else { return Vec::new() };
            face.loops.iter().map(|lp| lp.iter().map(|p| apply_point(m, *p)).map(|p| Vec2::new(p.x, p.y)).collect()).collect()
        };
        // Each part after the first beside the one before it, their lower edges level.
        let bounds = |faces: &[usize], moves: &[Mat]| -> Option<(Vec2, Vec2)> {
            let mut b = cad_geom::Aabb2::EMPTY;
            faces.iter().flat_map(|f| flat_loops(*f, moves)).flatten().for_each(|p| b.add(p));
            (!b.is_empty()).then_some((b.min, b.max))
        };
        let members = |k: usize| -> Vec<usize> { (0..n).filter(|f| part.get(*f) == Some(&k)).collect() };
        let mut right: Option<(f64, f64)> = None;
        for k in 0..roots.len() {
            let faces = members(k);
            let Some((lo, hi)) = bounds(&faces, &moves) else { continue };
            let width = cad_geom::Aabb2 { min: lo, max: hi }.size().x;
            if let Some((x, y)) = right {
                let shift = rigid(Vec3::new(x + PART_GAP - lo.x, y - lo.y, 0.0), Vec3::ZERO, Vec3::Z, 0.0);
                for f in &faces {
                    if let Some(m) = moves.get_mut(*f) {
                        *m = mat_mul(&shift, m);
                    }
                }
                right = Some((x + PART_GAP + width, y));
            } else {
                right = Some((hi.x, lo.y));
            }
        }
        let parts = roots
            .iter()
            .enumerate()
            .map(|(k, root)| {
                let faces = members(k);
                let loops: Vec<Vec<Vec<Vec2>>> = faces.iter().map(|f| flat_loops(*f, &moves)).collect();
                let pts: Vec<Vec2> = loops.iter().flatten().flatten().copied().collect();
                let mut overlaps = Vec::new();
                for i in 0..faces.len() {
                    for j in i + 1..faces.len() {
                        if let (Some(a), Some(b), Some(fa), Some(fb)) = (loops.get(i), loops.get(j), faces.get(i), faces.get(j))
                            && geom::faces_overlap(a, b, self.near)
                        {
                            overlaps.push((*fa, *fb));
                        }
                    }
                }
                FlatPart { root: *root, group: layout.group.get(*root).copied().flatten(), faces, rect: MinRect::of(&pts), overlaps }
            })
            .collect();
        Ok(FlatLayout { moves, part, parts })
    }
}

impl FlatLayout {
    /// Every face as a flat sheet of its own where the layout puts it: the surface model, flat.
    pub fn patches(&self, graph: &UnfoldGraph) -> Result<Vec<solidcraft_kernel::Body>> {
        graph
            .faces
            .iter()
            .zip(&self.moves)
            .map(|(f, m)| {
                let plane = cad_values::Plane {
                    origin: apply_point(m, f.plane.origin),
                    x: crate::apply_vector(m, f.plane.x),
                    y: crate::apply_vector(m, f.plane.y),
                };
                Ok(solidcraft_kernel::patch_region(&plane, &f.region())?)
            })
            .collect()
    }

    /// The corners of the faces of part `k`, flat.
    pub fn points(&self, graph: &UnfoldGraph, k: usize) -> Vec<Vec2> {
        let Some(part) = self.parts.get(k) else { return Vec::new() };
        part.faces
            .iter()
            .filter_map(|f| Some((graph.faces.get(*f)?, self.moves.get(*f)?)))
            .flat_map(|(face, m)| face.loops.iter().flatten().map(|p| apply_point(m, *p)).map(|p| Vec2::new(p.x, p.y)).collect::<Vec<_>>())
            .collect()
    }
}
