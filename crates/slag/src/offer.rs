//! What a target of a request has, as capabilities.

use crate::{CodeTarget, Target};
use slag_ir::{Cap, Lang, Need};

impl Target {
    /// What `__target_switch` chooses by.
    pub(crate) fn offers(&self) -> Need {
        match self {
            Target::Code(t) => t.offers(),
            _ => Need::of_lang(Lang::Interp),
        }
    }
}

impl CodeTarget {
    /// The language, with what the profile and the capabilities add to it.
    ///
    /// What they say about other languages is left out, because one command line can have targets of several languages.
    pub fn offers(&self) -> Need {
        let lang = self.layout.platform.lang;
        let base = match lang {
            Lang::Spirv => Need::named("spirv_1_0"),
            l => Need::of_lang(l),
        };
        let profile = self.profile.map(Cap::need).unwrap_or_default();
        let mut out = match base.and(&profile) {
            both if !both.is_impossible() && !profile.is_empty() => both,
            _ if lang == Lang::Spirv => Need::named("spirv_1_5"),
            _ => base,
        };
        for c in &self.capabilities {
            if lang == Lang::Glsl {
                out = out.and(&spirv_of_glsl(*c));
            }
            let both = out.and(&c.need());
            if !both.is_impossible() {
                out = both;
            }
        }
        out
    }
}

/// GLSL has names of its own for the versions of SPIR-V that it is compiled to.
fn spirv_of_glsl(c: Cap) -> Need {
    let of_c = c.need();
    let versions = [
        ("spirv_1_0", "glsl_spirv_1_0"),
        ("spirv_1_1", "glsl_spirv_1_1"),
        ("spirv_1_2", "glsl_spirv_1_2"),
        ("spirv_1_3", "glsl_spirv_1_3"),
        ("spirv_1_4", "glsl_spirv_1_4"),
        ("spirv_1_5", "glsl_spirv_1_5"),
        ("spirv_1_6", "glsl_spirv_1_6"),
    ];
    let newest = versions
        .iter()
        .rev()
        .find(|(v, _)| of_c.covers_some(&Need::named(v)));
    newest.map(|(_, v)| Need::named(v)).unwrap_or_default()
}
