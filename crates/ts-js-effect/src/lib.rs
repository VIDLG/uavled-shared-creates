//! Reusable effect processing helpers.
//!
//! This crate contains:
//! - TypeScript type stripping
//! - Source preprocessing
//! - Effect validation and simulation helpers

pub mod sim;
pub mod ts;

/// Prepend an arbitrary library string to user source code.
pub fn with_lib(source: &str, library: &str) -> String {
    let mut combined = String::with_capacity(library.len() + source.len() + 2);
    combined.push_str(library);
    combined.push('\n');
    combined.push_str(source);
    combined
}

/// Process source: strip TS types if requested, prepend an optional library.
pub fn process_source(source: &str, strip_ts: bool, library: Option<&str>) -> String {
    let source = if strip_ts {
        ts::strip_types(source)
    } else {
        source.to_string()
    };
    if let Some(library) = library {
        with_lib(&source, library)
    } else {
        source
    }
}
