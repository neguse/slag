//! What a target of a request has, as capabilities.

use crate::{CodeTarget, Target};
use slag_base::text;
use slag_ir::{Cap, Lang, Need, Offer, Rule, Stage};

/// What a name such as `spirv_1_3`, `sm_6_0` or `cs_6_0` says about a target.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Profile {
    /// The version and everything that comes with it, for each language that has something like it.
    pub cap: Cap,
    /// Only entry points of this stage are meant to be compiled.
    pub stage: Option<Stage>,
}

impl Profile {
    pub fn named(name: &str) -> Option<Profile> {
        let (family, version) = name.split_once('_')?;
        let stage = match family {
            "vs" => Some(Stage::Vertex),
            "ps" => Some(Stage::Fragment),
            "gs" => Some(Stage::Geometry),
            "hs" => Some(Stage::Hull),
            "ds" => Some(Stage::Domain),
            "cs" => Some(Stage::Compute),
            "ms" => Some(Stage::Mesh),
            "as" => Some(Stage::Amplification),
            _ => None,
        };
        let of_direct3d = |v: &str| Cap::find(&text!("sm_{v}"));
        let (cap, stage) = match family {
            "sm" | "lib" => (of_direct3d(version)?, None),
            "glsl" => match version.rsplit_once('_') {
                // Such as `glsl_vertex_450`, where the version can be missing.
                Some((stage, v)) if v.starts_with(|c: char| c.is_ascii_digit()) => {
                    (Cap::find(&text!("GLSL_{v}"))?, Some(glsl_stage(stage)?))
                }
                _ if version.starts_with(|c: char| c.is_ascii_digit()) => {
                    (Cap::find(&text!("GLSL_{version}"))?, None)
                }
                _ => (Cap::find("GLSL_450")?, Some(glsl_stage(version)?)),
            },
            "metallib" | "spirv" => (Cap::find(name)?, None),
            _ => (of_direct3d(version)?, Some(stage?)),
        };
        Some(Profile { cap, stage })
    }
}

fn glsl_stage(name: &str) -> Option<Stage> {
    match name {
        "tess_control" => Some(Stage::Hull),
        "tess_eval" => Some(Stage::Domain),
        _ => Stage::from_name(name),
    }
}

impl Target {
    /// `is_open` says that nobody wants to hear about capabilities.
    pub(crate) fn offer(&self, is_open: bool) -> Offer {
        match self {
            Target::Code(t) => Offer {
                has: t.offers(),
                rule: match t.profile.is_some() || !t.capabilities.is_empty() {
                    _ if is_open => Rule::Any,
                    true => Rule::Limit,
                    false => Rule::Open,
                },
            },
            // The interpreter runs what is written for any target, except where the program itself chooses.
            _ => Offer {
                has: Need::of_lang(Lang::Interp),
                rule: Rule::Any,
            },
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
        let profile = self.profile.map(|p| p.cap.need()).unwrap_or_default();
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
