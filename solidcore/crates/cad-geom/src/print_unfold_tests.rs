//! The unfolded print maths' tests ([`crate::print_unfold`]): analytic values for each function,
//! and degenerate input (no points, a zero direction, a fold out of range) that returns without
//! panicking.

use std::f64::consts::{FRAC_PI_2, PI};

use crate::prelude::*;
use crate::print_unfold::*;
use cad_values::{Plane, Vec2, Vec3};

fn v2(x: f64, y: f64) -> Vec2 {
    Vec2::new(x, y)
}

fn v3(x: f64, y: f64, z: f64) -> Vec3 {
    Vec3::new(x, y, z)
}

fn near(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-9
}

fn near3(a: Vec3, b: Vec3) -> bool {
    a.dist(b) < 1e-9
}

/// The top face of a 10 x 10 box standing on z = 0, 10 high, with a 2 x 2 hole in its middle.
fn top() -> (Plane, Vec<Vec<Vec3>>) {
    let plane = Plane {
        origin: v3(0.0, 0.0, 10.0),
        x: Vec3::X,
        y: Vec3::Y,
    };
    let outer = vec![
        v3(0.0, 0.0, 10.0),
        v3(10.0, 0.0, 10.0),
        v3(10.0, 10.0, 10.0),
        v3(0.0, 10.0, 10.0),
    ];
    let hole = vec![
        v3(4.0, 4.0, 10.0),
        v3(4.0, 6.0, 10.0),
        v3(6.0, 6.0, 10.0),
        v3(6.0, 4.0, 10.0),
    ];
    (plane, vec![outer, hole])
}

#[test]
fn a_face_holds_what_is_inside_its_outline_and_outside_its_holes() {
    let (plane, loops) = top();
    assert!(near3(face_normal(&plane), Vec3::Z));
    assert_eq!(in_plane(&plane, v3(3.0, 7.0, 10.0)), v2(3.0, 7.0));
    assert!(face_contains(&plane, &loops, v3(2.0, 2.0, 10.0)));
    assert!(
        !face_contains(&plane, &loops, v3(5.0, 5.0, 10.0)),
        "in the hole"
    );
    assert!(!face_contains(&plane, &loops, v3(12.0, 5.0, 10.0)));
    assert!(near(outline_distance(&loops, v3(2.0, 5.0, 10.0)), 2.0));
    assert!(
        near(outline_distance(&loops, v3(5.0, 5.0, 10.0)), 1.0),
        "the hole is the nearest outline"
    );
    let (off, foot) = off_plane(&plane, v3(1.0, 2.0, 13.0));
    assert!(near(off, 3.0) && near3(foot, v3(1.0, 2.0, 10.0)));
}

#[test]
fn a_faces_region_has_its_largest_loop_as_its_outline() {
    let (plane, mut loops) = top();
    loops.reverse();
    let region = face_region(&plane, &loops);
    assert_eq!(region.holes.len(), 1);
    assert!(near(region.outer.signed_area().abs(), 100.0));
    let inner = inner_point(&plane, &loops[1..]).expect("a point inside the outer loop");
    assert!(face_contains(&plane, &loops[1..], inner));
    assert_eq!(inner_point(&plane, &[]), None);
}

#[test]
fn points_on_one_line_are_told_from_a_bent_run() {
    let line = [v3(0.0, 0.0, 0.0), v3(1.0, 1.0, 0.0), v3(3.0, 3.0, 0.0)];
    assert!(on_one_line(&line, 1e-9));
    assert!(!on_one_line(
        &[v3(0.0, 0.0, 0.0), v3(1.0, 1.2, 0.0), v3(3.0, 3.0, 0.0)],
        1e-9
    ));
    assert!(
        !on_one_line(&[v3(1.0, 1.0, 1.0)], 1e-9),
        "one point is no line"
    );
    assert!(!on_one_line(&[], 1e-9));
}

#[test]
fn two_faces_at_an_edge_meet_outside_inside_or_flat() {
    // The top of the box and its front face (y = 0, normal -y) meet at the edge along x at y = 0.
    let (plane, loops) = top();
    let ends = (v3(0.0, 0.0, 10.0), v3(10.0, 0.0, 10.0));
    let into = into_face(Vec3::Z, ends, |p| face_contains(&plane, &loops, p))
        .expect("the top lies on one side");
    assert!(near3(into, Vec3::Y));
    match edge_turn(into, Vec3::Z, v3(0.0, -1.0, 0.0)) {
        EdgeTurn::Outside(angle) => assert!(near(angle, FRAC_PI_2)),
        other => panic!("a box's edge is round the outside, not {other:?}"),
    }
    // The same face met by a wall standing on it (normal +y): an inside corner.
    assert_eq!(edge_turn(into, Vec3::Z, Vec3::Y), EdgeTurn::Inside);
    assert_eq!(edge_turn(into, Vec3::Z, Vec3::Z), EdgeTurn::Flat);
    assert_eq!(
        into_face(Vec3::Z, (ends.0, ends.0), |_| true),
        None,
        "an edge of no length"
    );
    assert_eq!(edge_direction(ends), Some(Vec3::X));
    assert_eq!(edge_direction((ends.0, ends.0)), None);
}

#[test]
fn a_face_turns_flat_about_its_hinge() {
    // The front face turned about the edge along +x until it faces up.
    let angle = hinge_angle(Vec3::X, v3(0.0, -1.0, 0.0), Vec3::Z);
    assert!(near(angle, -FRAC_PI_2));
    let (axis, angle) = turn_onto(Vec3::X, Vec3::Z, Vec3::Y);
    assert!(near3(axis, v3(0.0, -1.0, 0.0)) && near(angle, FRAC_PI_2));
    let (axis, angle) = turn_onto(Vec3::Z, v3(0.0, 0.0, -1.0), Vec3::X);
    assert!(
        near3(axis, Vec3::X) && near(angle, PI),
        "opposite normals turn half a turn about the fallback"
    );
    assert_eq!(turn_onto(Vec3::Z, Vec3::Z, Vec3::X), (Vec3::Z, 0.0));
    assert!(near3(
        onto_plane(v3(0.0, 0.0, 5.0), Vec3::Z, v3(3.0, 4.0, 2.0)),
        v3(0.0, 0.0, 3.0)
    ));
}

#[test]
fn the_smallest_rectangle_round_a_turned_square_lies_along_it() {
    let s = std::f64::consts::FRAC_1_SQRT_2 * 10.0;
    let diamond = [
        v2(0.0, 0.0),
        v2(s, s),
        v2(0.0, 2.0 * s),
        v2(-s, s),
        v2(0.0, s),
    ];
    assert_eq!(
        convex_hull(diamond.to_vec()).len(),
        4,
        "the point inside is no corner"
    );
    let r = MinRect::of(&diamond).expect("a rectangle");
    assert!(near(r.long, 10.0) && near(r.short, 10.0));
    assert_eq!(MinRect::of(&[]), None);
    let one = MinRect::of(&[v2(2.0, 3.0)]).expect("a point is a rectangle of no size");
    assert!(near(one.long, 0.0));
}

#[test]
fn a_long_part_fits_a_bed_along_its_diagonal_only_when_it_must() {
    // A 30 x 4 strip fits a 31 x 31 bed straight; on a 20 x 31 bed only lengthwise along 31.
    let strip = [v2(0.0, 0.0), v2(30.0, 0.0), v2(30.0, 4.0), v2(0.0, 4.0)];
    let r = MinRect::fitting(&strip, 20.0, 31.0).expect("it fits along the long side");
    assert!(near(r.long, 30.0) && near(r.short, 4.0));
    assert_eq!(MinRect::fitting(&strip, 20.0, 25.0), None);
}

#[test]
fn faces_that_only_share_an_edge_do_not_overlap() {
    let a = vec![vec![
        v2(0.0, 0.0),
        v2(10.0, 0.0),
        v2(10.0, 10.0),
        v2(0.0, 10.0),
    ]];
    let beside = vec![vec![
        v2(10.0, 0.0),
        v2(20.0, 0.0),
        v2(20.0, 10.0),
        v2(10.0, 10.0),
    ]];
    let over = vec![vec![
        v2(5.0, 5.0),
        v2(15.0, 5.0),
        v2(15.0, 15.0),
        v2(5.0, 15.0),
    ]];
    let inside = vec![vec![v2(2.0, 2.0), v2(4.0, 2.0), v2(4.0, 4.0), v2(2.0, 4.0)]];
    assert!(!faces_overlap(&a, &beside, 0.01));
    assert!(faces_overlap(&a, &over, 0.01));
    assert!(
        faces_overlap(&a, &inside, 0.01),
        "a face wholly inside another lies on it"
    );
    assert!(segments_cross(
        (v2(0.0, 0.0), v2(2.0, 2.0)),
        (v2(0.0, 2.0), v2(2.0, 0.0)),
        1e-9
    ));
    assert!(
        !segments_cross(
            (v2(0.0, 0.0), v2(2.0, 0.0)),
            (v2(2.0, 0.0), v2(2.0, 2.0)),
            1e-9
        ),
        "touching ends"
    );
}

#[test]
fn a_box_edges_mitre_runs_halfway_between_its_faces() {
    // The top (normal +z) at its edge with the front (normal -y): into the top is +y.
    let m = mitre(Vec3::X, Vec3::Z, v3(0.0, -1.0, 0.0), Vec3::Y).expect("a mitre");
    let h = std::f64::consts::FRAC_1_SQRT_2;
    assert!(near3(m.inward, v3(0.0, h, -h)));
    assert!(m.across.dot(Vec3::Y) <= 0.0, "it points away from the top");
    assert!(near(mitre_depth(3.0, FRAC_PI_2), 3.0 * 2f64.sqrt()));
    assert_eq!(
        mitre(Vec3::X, Vec3::Z, v3(0.0, 0.0, -1.0), Vec3::Y),
        None,
        "opposite faces share no mitre"
    );
    assert!(turns_out(Vec3::X, Vec3::Y, Vec3::Z));
    assert!(!turns_out(Vec3::X, Vec3::Y, v3(0.0, 0.0, -1.0)));
}

#[test]
fn points_round_an_edge_lie_on_their_cylinder() {
    let pts = sector_points(Vec3::ZERO, Vec3::X, 0.0, 2.0, Vec3::Y, Vec3::Z, 4.0);
    assert_eq!(pts.len(), 3 * 25);
    for p in &pts {
        let (at, off) = along_line(Vec3::ZERO, Vec3::X, *p);
        assert!((-1e-9..=2.0 + 1e-9).contains(&at));
        assert!(near(off, 0.0) || near(off, 2.0) || near(off, 4.0));
    }
    let (dir, len) = flat_edge(v2(1.0, 1.0), v2(4.0, 5.0)).expect("an edge");
    assert!(near(len, 5.0) && near(dir.x, 0.6));
    assert_eq!(flat_edge(v2(1.0, 1.0), v2(1.0, 1.0)), None);
}

#[test]
fn a_fold_core_lies_on_the_bisector_inside_its_fingers() {
    let pf = PrintFold {
        film: 0.4,
        clearance: 0.15,
    };
    let c =
        fold_core(3.0, FRAC_PI_2, pf, 0.925, false, 0.8).expect("a square fold takes a channel");
    // On the line halfway between the faces: as far into the first face as up from its skin.
    assert!(near(-c.nub.x, c.nub.y));
    assert!(near(c.nub.len(), c.d));
    assert!(c.r > c.d + 0.925 && c.r <= FOLD_REACH);
    let ball = PressFit {
        radius: 1.0,
        height: 0.5,
    }
    .ball();
    assert!(near(ball, 1.25));
}

#[test]
fn a_fold_out_of_range_or_too_big_a_core_is_refused() {
    let pf = PrintFold {
        film: 0.4,
        clearance: 0.15,
    };
    assert!(
        matches!(fold_core(3.0, 10f64.to_radians(), pf, 1.0, true, 0.8), Err(FoldCoreRefused::Angle(a)) if near(a, 10.0))
    );
    assert!(matches!(
        fold_core(3.0, f64::NAN, pf, 1.0, true, 0.8),
        Err(FoldCoreRefused::Angle(_))
    ));
    assert_eq!(
        fold_core(3.0, FRAC_PI_2, pf, 1.0, true, 0.0),
        Err(FoldCoreRefused::Wall)
    );
    assert_eq!(
        fold_core(3.0, FRAC_PI_2, pf, 0.0, true, 0.8),
        Err(FoldCoreRefused::Size)
    );
    assert_eq!(
        fold_core(3.0, FRAC_PI_2, pf, 20.0, false, 20.0),
        Err(FoldCoreRefused::Reach)
    );
}
