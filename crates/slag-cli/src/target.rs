//! What the command line says about one target.

use crate::args::Bad;
use slag::base::Text;
use slag::emit::spirv::HeapStride;
use slag::ir::{BindClass, Cap, Lang, Platform, Rules, Stage};
use slag::layout::Shift;
use slag::{CodeTarget, Lines, Profile};

/// In which form the code is written.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Form {
    /// As devices take it.
    Code,
    /// SPIR-V as text.
    Assembly,
}

/// Everything after one `-target`.
#[derive(Clone, Debug)]
pub struct TargetArgs {
    pub lang: Option<Lang>,
    pub form: Form,
    pub outputs: Vec<String>,
    version: Option<(Lang, (u8, u8))>,
    lines: Option<Lines>,
    /// Entry points keep their names in SPIR-V, where they are called `main` otherwise.
    keep_names: bool,
    options: CodeTarget,
}

impl Default for TargetArgs {
    fn default() -> Self {
        TargetArgs {
            lang: None,
            form: Form::Code,
            outputs: Vec::new(),
            version: None,
            lines: None,
            keep_names: false,
            options: CodeTarget::new(Platform::new(Lang::Spirv)),
        }
    }
}

/// What a name after `-target` or the extension of an output file stands for.
pub fn form_of(name: &str) -> Option<(Lang, Form)> {
    Some(match name {
        "spirv" | "spv" => (Lang::Spirv, Form::Code),
        "spirv-asm" | "spirv-assembly" => (Lang::Spirv, Form::Assembly),
        "metal" => (Lang::Metal, Form::Code),
        "wgsl" => (Lang::Wgsl, Form::Code),
        "glsl" => (Lang::Glsl, Form::Code),
        "hlsl" => (Lang::Hlsl, Form::Code),
        "dxil" => (Lang::Dxil, Form::Code),
        "dxil-asm" | "dxil-assembly" => (Lang::Dxil, Form::Assembly),
        _ => return None,
    })
}

/// The newest version that the output may ask for when the command line names none.
///
/// The output asks for no more than it needs, so this refuses nothing that some device can run.
/// D3D has none, because even the newest shader model would change the registers of resources.
fn newest(lang: Lang) -> (u8, u8) {
    match lang {
        Lang::Spirv => (1, 6),
        Lang::Metal => (4, 0),
        Lang::Hlsl | Lang::Dxil => (0, 0),
        _ => Platform::new(lang).version,
    }
}

/// The language and the version that a profile or a capability names, such as `spirv_1_3` or `vs_6_0`.
fn version_of(name: &str) -> Option<(Lang, (u8, u8))> {
    let mut parts = name.trim_start_matches('_').split('_');
    let family = parts.next()?;
    let mut number = || parts.next()?.parse::<u16>().ok();
    let (first, second) = (number()?, number());
    Some(match family {
        "glsl" | "GLSL" => (Lang::Glsl, (first as u8 / 100, (first % 100) as u8)),
        "spirv" | "SPIRV" => (Lang::Spirv, (first as u8, second? as u8)),
        "metallib" | "METAL" => (Lang::Metal, (first as u8, second? as u8)),
        _ => (Lang::Hlsl, (first as u8, second? as u8)),
    })
}

/// The mistake of a name that is no profile and no capability.
fn unknown(name: &str) -> Bad {
    Bad::Wrong(14, format!("there is no profile or capability '{name}'"))
}

impl TargetArgs {
    /// Starts another target with the options that hold for all.
    pub fn with_name(&self, name: &str) -> Result<TargetArgs, Bad> {
        let (lang, form) =
            form_of(name).ok_or_else(|| Bad::Unsupported(format!("the target '{name}'")))?;
        Ok(TargetArgs {
            lang: Some(lang),
            form,
            ..self.clone()
        })
    }

    /// Follows `-profile`, whose value can go on with capabilities. Gives the stage in the name.
    pub fn set_profile(&mut self, value: &str) -> Result<Option<Stage>, Bad> {
        let (name, more) = value.split_once('+').unwrap_or((value, ""));
        let profile = Profile::named(name).ok_or_else(|| unknown(name))?;
        self.options.profile = Some(profile);
        self.options.library |= name.starts_with("lib_");
        self.version = version_of(name).or(self.version);
        self.add_capabilities(more)?;
        Ok(profile.stage)
    }

    fn add_capabilities(&mut self, names: &str) -> Result<(), Bad> {
        for name in names.split('+').filter(|n| !n.is_empty()) {
            let cap = Cap::find(name).ok_or_else(|| unknown(name))?;
            self.options.capabilities.push(cap);
            // A later version replaces the one of the profile, because the target has both.
            if let (Some((l, new)), Some((of, old))) = (version_of(name), self.version)
                && l == of
            {
                self.version = Some((l, new.max(old)));
            }
        }
        Ok(())
    }

    /// Follows an option about one target. Returns `false` for an option that is not one of these.
    pub fn follow(
        &mut self,
        option: &str,
        mut value: impl FnMut() -> Result<String, Bad>,
    ) -> Result<bool, Bad> {
        let platform = &mut self.options.layout.platform;
        let mut rules = |constant, storage| {
            platform.constant_rules = Some(constant);
            platform.storage_rules = Some(storage);
        };
        match option {
            "-fvk-use-scalar-layout" | "-force-glsl-scalar-layout" => {
                rules(Rules::Scalar, Rules::Scalar)
            }
            "-fvk-use-dx-layout" => rules(Rules::D3dConstant, Rules::D3dStructured),
            "-fvk-use-c-layout" => rules(Rules::C, Rules::C),
            "-fvk-use-gl-layout" => platform.storage_rules = Some(Rules::Std430),
            "-fvk-use-entrypoint-name" => self.keep_names = true,
            "-fvk-b-shift" | "-fvk-t-shift" | "-fvk-s-shift" | "-fvk-u-shift" => {
                let class = match option.as_bytes()[5] {
                    b'b' => BindClass::ConstantRegister,
                    b't' => BindClass::ResourceRegister,
                    b's' => BindClass::SamplerRegister,
                    _ => BindClass::UnorderedRegister,
                };
                let by = value()?;
                let by = by.parse().map_err(|_| not_a_number(option, &by))?;
                let set = match value()?.as_str() {
                    "all" => None,
                    n => Some(number(option, n)?),
                };
                self.options.layout.shifts.push(Shift { class, set, by });
            }
            "-fvk-bind-globals" => {
                let index = number(option, &value()?)?;
                let set = number(option, &value()?)?;
                self.options.layout.globals = Some((index, set));
            }
            "-bindless-space-index" => {
                self.options.layout.bindless_set = Some(number(option, &value()?)?);
            }
            "-spirv-resource-heap-stride"
            | "-spirv-sampler-heap-stride"
            | "-spirv-unified-descriptor-heap-stride" => {
                let strides = &mut self.options.heap_strides;
                match option {
                    "-spirv-resource-heap-stride" => {
                        let stride = stride(option, &value()?)?;
                        // No bytes at all leave the choice to the others.
                        let is_unified = strides.resource == HeapStride::Largest;
                        if is_unified && stride != HeapStride::Size {
                            return Err(two_strides());
                        }
                        if !is_unified {
                            strides.resource = stride;
                        }
                    }
                    "-spirv-sampler-heap-stride" => {
                        strides.sampler = stride(option, &value()?)?;
                    }
                    _ if matches!(strides.resource, HeapStride::Bytes(_)) => {
                        return Err(two_strides());
                    }
                    _ => strides.resource = HeapStride::Largest,
                }
            }
            "-line-directive-mode" => {
                let mode = value()?;
                self.lines = Some(match mode.as_str() {
                    "none" => Lines::None,
                    "default" | "standard" => Lines::Lines,
                    _ => {
                        return Err(Bad::Unsupported(format!(
                            "the line directive mode '{mode}'"
                        )));
                    }
                });
            }
            "-fp-mode" | "-floating-point-mode" => {
                let mode = value()?;
                self.options.is_exact = match mode.as_str() {
                    "precise" => true,
                    // No arithmetic is ever changed here. These two only allow the next compiler to do it.
                    "default" | "fast" => false,
                    _ => {
                        return Err(Bad::Wrong(
                            62,
                            format!(
                                "'{option}' is 'default', 'fast' or 'precise', but not '{mode}'"
                            ),
                        ));
                    }
                };
            }
            "-capability" => self.add_capabilities(&value()?)?,
            "-whole-program" => self.options.library = true,
            "-g0" => self.options.lines = Lines::None,
            "-g1" => self.options.lines = Lines::Lines,
            "-g" | "-g2" | "-g3" => self.options.lines = Lines::Full,
            _ => return Ok(false),
        }
        Ok(true)
    }

    /// The rules for types in raw buffers when the interpreter runs the program.
    pub fn raw_rules(&self) -> Rules {
        match self.options.layout.platform.storage_rules {
            Some(Rules::Std430) => Rules::Std430,
            _ => Rules::Scalar,
        }
    }

    /// The target of the request. `separate` says whether the command line names the entry points.
    pub fn target(&self, separate: bool) -> CodeTarget {
        let mut t = self.options.clone();
        let lang = self.lang.unwrap_or(Lang::Spirv);
        let platform = &mut t.layout.platform;
        platform.lang = lang;
        // A profile for another family, such as `ps_6_0` for SPIR-V, says nothing about this version.
        platform.version = match self.version {
            Some((l, v)) if l == lang || l.is_d3d() && lang.is_d3d() => v,
            _ => newest(lang),
        };
        t.separate = match lang {
            // A GLSL file has one `main`.
            Lang::Glsl => true,
            // Pipelines take shaders with one entry point, so a library is only made if somebody asks for it.
            Lang::Dxil => !t.library && (separate || self.outputs.is_empty()),
            _ => separate,
        };
        if lang == Lang::Glsl || lang == Lang::Spirv && separate && !self.keep_names {
            t.entry_name = Some(Text::from("main"));
        }
        if !matches!(lang, Lang::Spirv | Lang::Dxil) {
            t.lines = self.lines.unwrap_or(Lines::Lines);
        }
        t
    }
}

/// The bytes from one descriptor to the next one. None of them mean that the size of the descriptors decides.
fn stride(option: &str, text: &str) -> Result<HeapStride, Bad> {
    match text.parse() {
        Ok(0) => Ok(HeapStride::Size),
        Ok(n) => Ok(HeapStride::Bytes(n)),
        Err(_) => Err(Bad::Wrong(
            37,
            format!("'{option}' needs a number that is not negative, instead of '{text}'"),
        )),
    }
}

fn two_strides() -> Bad {
    Bad::Wrong(
        57006,
        "'-spirv-resource-heap-stride' and '-spirv-unified-descriptor-heap-stride' both say how far apart resources are; give only one of them".into(),
    )
}

fn number(option: &str, text: &str) -> Result<u32, Bad> {
    text.parse().map_err(|_| not_a_number(option, text))
}
fn not_a_number(option: &str, text: &str) -> Bad {
    Bad::Wrong(3, format!("'{option}' needs a number instead of '{text}'"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_profile_only_sets_the_version_of_its_language() {
        let mut all = TargetArgs::default();
        all.set_profile("spirv_1_3").unwrap();
        let version = |name: &str| {
            let t = all.with_name(name).unwrap().target(true);
            t.layout.platform.version
        };
        assert_eq!(version("spirv"), (1, 3));
        assert_eq!(version("metal"), newest(Lang::Metal));
        assert_eq!(version("hlsl"), newest(Lang::Hlsl));
    }

    #[test]
    fn entry_points_are_called_main_only_where_nobody_asks_for_them() {
        let mut t = TargetArgs::default().with_name("spirv").unwrap();
        assert_eq!(t.target(false).entry_name, None);
        assert_eq!(t.target(true).entry_name.as_deref(), Some("main"));
        t.follow("-fvk-use-entrypoint-name", || unreachable!())
            .unwrap();
        assert_eq!(t.target(true).entry_name, None);
    }

    #[test]
    fn resources_in_the_heap_have_one_stride() {
        let follow = |options: &[(&str, &str)]| {
            let mut t = TargetArgs::default().with_name("spirv").unwrap();
            for (option, value) in options {
                t.follow(option, || Ok(value.to_string()))?;
            }
            Ok(t.target(false).heap_strides)
        };
        let (bytes, unified) = (
            "-spirv-resource-heap-stride",
            "-spirv-unified-descriptor-heap-stride",
        );
        let strides = follow(&[(bytes, "32"), ("-spirv-sampler-heap-stride", "64")]).unwrap();
        assert_eq!(strides.resource, HeapStride::Bytes(32));
        assert_eq!(strides.sampler, HeapStride::Bytes(64));
        // No bytes leave the choice to the other option.
        for options in [[(bytes, "0"), (unified, "")], [(unified, ""), (bytes, "0")]] {
            assert_eq!(follow(&options).unwrap().resource, HeapStride::Largest);
        }
        for options in [[(bytes, "8"), (unified, "")], [(unified, ""), (bytes, "8")]] {
            assert!(matches!(follow(&options), Err(Bad::Wrong(57006, _))));
        }
        assert!(matches!(follow(&[(bytes, "-8")]), Err(Bad::Wrong(37, _))));
    }
}
