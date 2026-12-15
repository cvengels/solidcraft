//! The question an unfolded print asks when the body it came from changed (not upstream, #13905).

use crate::dialogs_print_unfold::Changed;

/// Show the question; the answer once there is one.
pub(crate) fn ask(ctx: &egui::Context) -> Option<Changed> {
    let (closed, action) = crate::ui_kit::Confirm::new(
        egui::Id::unique("sc_print_unfold_changed"),
        "status_warning",
        solidcraft_ui_text::tr("ui.print_unfold_changed_title"),
    )
    .tone(crate::ui_kit::Tone::Warning)
    .actions(solidcraft_ui_text::tr("ui.print_unfold_discard"), solidcraft_ui_text::tr("ui.print_unfold_undo_change"), None)
    .show(ctx, true, |ui| {
        crate::ui_kit::text(ui, solidcraft_ui_text::tr("ui.print_unfold_changed"), crate::ui_kit::Text::Report("print_unfold_changed", false));
    });
    match action {
        crate::ui_kit::Action::Ok => Some(Changed::Discard),
        crate::ui_kit::Action::Cancel => Some(Changed::Undo),
        _ if closed => Some(Changed::Undo),
        _ => None,
    }
}
