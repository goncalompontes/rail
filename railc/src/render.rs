//! Render rail-core [`Diagnostic`] values as ariadne `Report`s.
//!
//! Converts the library-side diagnostic representation into rich terminal
//! output using ariadne's built-in rendering.

use ariadne::{Label, Report, ReportKind, Source};
use rail_core::shared::diagnostic::Diagnostic;

/// Render a list of [`Diagnostic`] values to stderr as ariadne reports.
///
/// Each diagnostic is rendered as a separate error report with a source
/// label pointing to the relevant span.
pub fn render_diagnostics(source: &str, diagnostics: &[Diagnostic]) {
    // Source implements Cache<()> directly in ariadne 0.4.
    // We need &mut because Cache::fetch takes &mut self.
    let mut cache = Source::from(source);

    for diag in diagnostics {
        // The report is anchored at the start of the diagnostic span.
        let report = Report::build(ReportKind::Error, (), diag.span.start)
            .with_message(&diag.message)
            .with_label(Label::new(diag.span.clone()))
            .finish();
        let _ = report.write(&mut cache, &mut std::io::stderr());
    }
}
