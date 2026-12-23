//! Text to tokens.

use crate::Context;
use crate::token::Tokens;
use slag_base::SourceId;

/// Reads all tokens of a file. Directives are not interpreted here; they are ordinary tokens with [`crate::token::flags::LINE_START`].
pub fn lex(source: SourceId, cx: &mut Context) -> Tokens {
    let _ = (source, cx);
    todo!()
}
