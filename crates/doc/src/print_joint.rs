//! The measures of a foldable 3D print's joints: its film and clearance, a press fit's nub, the
//! filament and its channel, and where the core of a joint on a bend lies. Unfold for Printing
//! ([`crate::print_unfold_walls`]) makes its joints to these.

use cad_geom::print_unfold::FoldCoreRefused;
pub use cad_geom::print_unfold::{FOLD_JOINT_ANGLES, FOLD_REACH, FoldCore, PressFit, PrintFold};

/// The default film under a bend (mm): two or three printed layers.
pub const DEFAULT_FILM: f64 = 0.4;

/// The default clearance of a foldable print (mm): walls that print side by side stay this far
/// apart, so they don't fuse (a PLA test print at 0.1 mm joined them a little).
pub const DEFAULT_PRINT_CLEARANCE: f64 = 0.15;

/// The narrowest a finger round a bend is made (mm): a test print's 3 mm fingers were frail.
pub const MIN_FINGER_WIDTH: f64 = 5.0;

/// A loose piece of a foldable print smaller than this is a crumb its cuts left, and is dropped (mm³).
pub const CRUMB: f64 = 5.0;

/// The default wall round the channel or the nub of a joint on a bend, inside its fingers (mm):
/// two lines of a 0.4 mm nozzle.
pub const DEFAULT_JOINT_WALL: f64 = 0.8;

/// The default filament diameter (mm).
pub const DEFAULT_FILAMENT: f64 = 1.75;

/// The default play of a filament channel (mm): test prints took the filament at no play, and in
/// places at 0.05 mm, only with a lot of force.
pub const DEFAULT_CHANNEL_TOLERANCE: f64 = 0.1;

/// The core of a joint on a bend ([`cad_geom::print_unfold::fold_core`]), refused in words.
pub fn fold_core(t: f64, angle: f64, pf: PrintFold, half: f64, round: bool, wall: f64) -> std::result::Result<FoldCore, String> {
    let (lo, hi) = FOLD_JOINT_ANGLES;
    cad_geom::print_unfold::fold_core(t, angle, pf, half, round, wall).map_err(|why| match why {
        FoldCoreRefused::Angle(deg) => format!("it needs a fold of {lo}° to {hi}°, not {deg:.1}°"),
        FoldCoreRefused::Wall => "the wall round its channel or nub must be more than 0 and at most 20 mm".into(),
        FoldCoreRefused::Size => "its channel or nub must be more than 0 and at most 40 mm across".into(),
        FoldCoreRefused::Reach => format!("its fingers would reach more than {FOLD_REACH:.0} mm round the bend"),
        FoldCoreRefused::NubRoom(deg) => {
            format!("at a fold of {deg:.1}° its fingers have no room for a nub clear of the next finger in the flat")
        }
    })
}
