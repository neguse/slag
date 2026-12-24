//! Words that say where the host binds something, on values that the host does not bind.

use slag_base::{Diag, Diags, Span, text};
use slag_ir::{At, Note};

/// Warns about places in front of a parameter that the hardware or the stage before provides.
///
/// Layout warns about parameters that the host sets, because it depends on the target what has a place there.
pub(crate) fn warn(note: &Note, name: &str, span: Span, diags: &mut Diags) {
    for p in &note.places {
        let what = match p.at {
            At::Binding { .. } => "vk::binding",
            At::Register { .. } => "register",
            At::PushConstant => "vk::push_constant",
            At::Offset(_) => "packoffset",
            _ => continue,
        };
        let message = text!("'{what}' has no effect on the entry point parameter '{name}'");
        diags.push(
            Diag::warning(38010, span, message)
                .note(p.span, text!("'{what}' is written here"))
                .help("remove it, because the host does not set this value"),
        );
    }
}
