//! Renders a results record as RESULTS.md: the figures are gathered and checked by `figures`, and the text
//! is in `markdown::text`.

pub(crate) mod text;

use super::figures::Figures;
use super::record::ResultsRecord;
use text::document;

/// Renders RESULTS.md, or says which figure is missing or which sentence the figures no longer support.
pub fn render(record: &ResultsRecord) -> Result<String, String> {
    let figures = Figures::gather(record)?;
    figures.check()?;
    Ok(document(&figures))
}
