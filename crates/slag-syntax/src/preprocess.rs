//! Directives and macros.

use crate::Context;
use crate::token::Tokens;
use slag_base::{SourceId, Stop};

/// Answers `#include`. The session implements this on top of the sources that the host has provided.
pub trait Files {
    /// Finds a file. `None` means that the host has said that it does not exist.
    fn include(
        &mut self,
        path: &str,
        quoted: bool,
        from: SourceId,
        cx: &mut Context,
    ) -> Result<Option<SourceId>, Stop>;
    /// The same file reached through two paths has one identity, which `#pragma once` compares.
    fn identity(&self, source: SourceId) -> u64;
}

/// Follows the directives of a file and of everything it includes, and expands macros.
///
/// `defines` are the macros that the host sets, in order.
pub fn preprocess(
    source: SourceId,
    defines: &[(&str, &str)],
    files: &mut dyn Files,
    cx: &mut Context,
) -> Result<Tokens, Stop> {
    let _ = (source, defines, files, cx);
    todo!()
}
