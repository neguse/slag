//! What a target of a request has, as capabilities.

use crate::{CodeTarget, Request, Target};
use slag_base::{Diag, List, Span, Text, text};
use slag_ir::{Cap, Lang, Need, Offer, Platform, Rule, Stage};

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
    /// The profile that stands for a version of a language, if there is a name for it.
    pub fn of_version(lang: Lang, (major, minor): (u8, u8)) -> Option<Profile> {
        Profile::named(&match lang {
            Lang::Spirv => text!("spirv_{major}_{minor}"),
            Lang::Glsl => text!("glsl_{major}{minor:02}"),
            Lang::Hlsl | Lang::Dxil => text!("sm_{major}_{minor}"),
            Lang::Metal => text!("metallib_{major}_{minor}"),
            Lang::Wgsl | Lang::Interp => return None,
        })
    }
}

fn glsl_stage(name: &str) -> Option<Stage> {
    match name {
        "tess_control" => Some(Stage::Hull),
        "tess_eval" => Some(Stage::Domain),
        _ => Stage::from_name(name),
    }
}

/// The versions of a language from old to new, by the names of their features.
fn versions(lang: Lang) -> &'static [&'static str] {
    match lang {
        Lang::Spirv => &[
            "_spirv_1_0",
            "_spirv_1_1",
            "_spirv_1_2",
            "_spirv_1_3",
            "_spirv_1_4",
            "_spirv_1_5",
            "_spirv_1_6",
        ],
        Lang::Glsl => &[
            "_GLSL_130",
            "_GLSL_140",
            "_GLSL_150",
            "_GLSL_330",
            "_GLSL_400",
            "_GLSL_410",
            "_GLSL_420",
            "_GLSL_430",
            "_GLSL_440",
            "_GLSL_450",
            "_GLSL_460",
        ],
        Lang::Hlsl | Lang::Dxil => &[
            "_sm_4_0", "_sm_4_1", "_sm_5_0", "_sm_5_1", "_sm_6_0", "_sm_6_1", "_sm_6_2", "_sm_6_3",
            "_sm_6_4", "_sm_6_5", "_sm_6_6", "_sm_6_7", "_sm_6_8", "_sm_6_9", "_sm_6_10",
        ],
        Lang::Metal => &[
            "metallib_2_3",
            "metallib_2_4",
            "metallib_3_0",
            "metallib_3_1",
            "metallib_3_2",
            "metallib_4_0",
        ],
        Lang::Wgsl | Lang::Interp => &[],
    }
}

/// The newest version that a need mentions, and its place among the versions.
fn version_in(need: &Need, lang: Lang) -> Option<(usize, Cap)> {
    let all = versions(lang).iter().enumerate().rev();
    let mut all = all.filter_map(|(i, v)| Some((i, Cap::find(v)?)));
    all.find(|&(_, v)| need.mentions(v))
}

impl CodeTarget {
    pub(crate) fn offer(&self, request: &Request) -> Offer {
        Offer {
            has: self.offers(),
            rule: match self.is_limited(request.restrict_capabilities) {
                _ if request.ignore_capabilities => Rule::Any,
                true => Rule::Limit,
                false => Rule::Open,
            },
            platform: self.layout.platform,
            stands_for: None,
        }
    }
}

impl Target {
    pub(crate) fn offer(&self, request: &Request) -> Offer {
        match self {
            Target::Code(t) => t.offer(request),
            // The interpreter runs what is written for any target, except where the program itself chooses.
            _ => Offer {
                has: Need::of_lang(Lang::Interp),
                rule: Rule::Any,
                platform: Platform::new(Lang::Interp),
                stands_for: match self {
                    Target::Interpreter(t) => t.stands_for(),
                    _ => None,
                },
            },
        }
    }
}

/// The capabilities of SPIR-V that every device with Vulkan has, so nobody has to ask for them.
const EVERYWHERE: [&str; 2] = ["spvImageQuery", "spvDerivativeControl"];

impl CodeTarget {
    /// The profile that the host names, or else the one for the version that it chose.
    fn own_profile(&self) -> Option<Profile> {
        let platform = &self.layout.platform;
        let by_version = || Profile::of_version(platform.lang, platform.version);
        self.profile.or_else(by_version)
    }
    /// Whether the profile or a capability says what this target has.
    ///
    /// A profile for another language does not, although it also stands for features of this one: `sm_6_0` is what many command lines have for SPIR-V.
    /// With `strictly`, it counts as well.
    fn is_limited(&self, strictly: bool) -> bool {
        let lang = self.layout.platform.lang;
        let own = Need::of_lang(lang);
        let says = |c: Cap| match c.language() {
            Some(l) => Need::of_lang(l) == own,
            None => {
                let need = c.need();
                !own.excludes(&need) && !own.covers_some(&need)
            }
        };
        let mut all = self
            .own_profile()
            .into_iter()
            .map(|p| p.cap)
            .chain(self.capabilities.iter().copied());
        all.any(|c| strictly || says(c))
    }
    /// What is wrong with the version that the host names, or with a capability that needs a later one.
    ///
    /// Taking the later version would break the promise of the profile, and leaving out the capability would break that of the capability.
    pub fn conflict(&self) -> Option<Diag> {
        let platform = &self.layout.platform;
        let (lang, version) = (platform.lang, platform.version);
        if version != (0, 0) && Profile::of_version(lang, version).is_none() {
            return Some(unknown_version(platform));
        }
        let profile = self.own_profile()?.cap;
        if Need::of_lang(profile.language()?) != Need::of_lang(lang) {
            return None;
        }
        let has = Need::of_lang(lang).and(&profile.need());
        let (limit, _) = version_in(&has, lang)?;
        self.capabilities.iter().find_map(|c| {
            let (newest, version) = version_in(&has.and(&c.need()), lang)?;
            if newest <= limit {
                return None;
            }
            let (name, version) = (c.public_name(), version.profile_name());
            let d = Diag::error(
                46,
                Span::NONE,
                text!(
                    "the capability '{name}' needs the profile '{version}' or a later one, and the target has '{}'",
                    profile.profile_name()
                ),
            );
            Some(d.help(text!("choose the profile '{version}', or leave out '{name}'")))
        })
    }
    /// The language, with what the profile and the capabilities add to it.
    ///
    /// What they say about other languages is left out, because one command line can have targets of several languages.
    pub fn offers(&self) -> Need {
        let lang = self.layout.platform.lang;
        let base = match lang {
            Lang::Spirv => EVERYWHERE
                .iter()
                .fold(Need::named("spirv_1_0"), |all, c| all.and(&Need::named(c))),
            l => Need::of_lang(l),
        };
        let profile = self.own_profile().map(|p| p.cap.need());
        let profile = profile.unwrap_or_default();
        let mut out = match base.and(&profile) {
            both if !both.is_impossible() && !profile.is_empty() => both,
            _ if lang == Lang::Spirv => Need::named("spirv_1_5"),
            // A capability alone, such as an extension, says nothing against the version that the output names by itself.
            _ if lang == Lang::Glsl && self.names_no_version() => Need::named("GLSL_450"),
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
    /// Whether there are capabilities, but none that needs a version of the language.
    fn names_no_version(&self) -> bool {
        let lang = self.layout.platform.lang;
        let names = |c: &Cap| version_in(&c.need(), lang).is_some();
        !self.capabilities.is_empty() && !self.capabilities.iter().any(names)
    }
}

/// Nobody could say what such a version lacks, so nothing would be refused because of it.
fn unknown_version(platform: &Platform) -> Diag {
    let (name, version) = (platform.family(), platform.written(platform.version));
    let known: List<Text> = versions(platform.lang)
        .iter()
        .map(|v| platform.written(number(v)))
        .collect();
    let what = text!("slag does not know {name} {version}");
    Diag::error(14, Span::NONE, what).help(match known.split_first() {
        Some((first, others)) => {
            let mut all = first.clone();
            for v in others {
                all.push_str(&text!(", {v}"));
            }
            text!("choose one of the versions {all}, or none if any of them will do")
        }
        None => text!("{name} has no versions, so leave it out"),
    })
}

/// The version in a name such as `_spirv_1_3` or `_GLSL_450`.
fn number(name: &str) -> (u8, u8) {
    let digits = name.trim_start_matches(|c: char| !c.is_ascii_digit());
    let part = |s: &str| s.parse().unwrap_or(0);
    match digits.split_once('_') {
        Some((major, minor)) => (part(major), part(minor)),
        None => (part(&digits[..1]), part(&digits[1..])),
    }
}

/// GLSL has names of its own for the versions of SPIR-V that it is compiled to.
fn spirv_of_glsl(c: Cap) -> Need {
    let newest = version_in(&c.need(), Lang::Spirv);
    newest
        .map(|(_, v)| Need::named(&text!("glsl{}", v.name())))
        .unwrap_or_default()
}
