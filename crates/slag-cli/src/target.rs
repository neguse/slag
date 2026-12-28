//! What the command line says about one target.

use crate::args::{Bad, TAKEN_BACK, one_of};
use crate::outputs;
use slag::base::{Code, Text};
use slag::emit::spirv::HeapStride;
use slag::emit::text::Files;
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

const LINES: [(&str, (Lines, Files)); 5] = [
    ("none", (Lines::None, Files::Usual)),
    // slag writes no map, and `slangc` leaves the lines out of the code in this mode.
    ("source-map", (Lines::None, Files::Usual)),
    ("default", (Lines::Lines, Files::Usual)),
    ("standard", (Lines::Lines, Files::Names)),
    ("glsl", (Lines::Lines, Files::Numbers)),
];
const ARITHMETIC: [(&str, bool); 3] = [("default", false), ("fast", false), ("precise", true)];
/// What stands behind `-g`. Formats say nothing about how much there is, and SPIR-V and DXIL have only one each.
const DEBUG: [(&str, Option<Lines>); 15] = [
    ("", Some(Lines::Full)),
    ("0", Some(Lines::None)),
    ("none", Some(Lines::None)),
    ("1", Some(Lines::Lines)),
    ("minimal", Some(Lines::Lines)),
    ("2", Some(Lines::Full)),
    ("standard", Some(Lines::Full)),
    ("3", Some(Lines::Full)),
    ("maximal", Some(Lines::Full)),
    ("default-format", None),
    ("c7", None),
    ("pdb", None),
    ("stabs", None),
    ("coff", None),
    ("dwarf", None),
];

/// Everything after one `-target`.
#[derive(Clone, Debug)]
pub struct TargetArgs {
    /// The name on the command line, for messages.
    pub name: String,
    pub lang: Option<Lang>,
    pub form: Form,
    pub outputs: Vec<String>,
    /// The profiles that this target got, without those for all targets.
    pub profiles: Vec<String>,
    /// Why slag does not write this target. It is only said when the rest of the command line is right.
    pub refused: Option<String>,
    version: Option<(Lang, (u8, u8))>,
    lines: Option<Lines>,
    /// Entry points keep their names in SPIR-V, where they are called `main` otherwise.
    keep_names: bool,
    /// Where the second module goes that tells about the source.
    debug_output: Option<String>,
    options: CodeTarget,
}

impl Default for TargetArgs {
    fn default() -> Self {
        TargetArgs {
            name: String::new(),
            lang: None,
            form: Form::Code,
            outputs: Vec::new(),
            profiles: Vec::new(),
            refused: None,
            version: None,
            lines: None,
            keep_names: false,
            debug_output: None,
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

/// What `slangc` also writes, by all its names.
const OTHERS: &str = "cuda cu cuh ptx torch torch-binding pytorch c cpp hpp c++ cxx h host-cpp host-hpp torch-cpp exe \
executable sharedlib sharedlibrary dll shader-sharedlib shader-sharedlibrary shader-dll host-callable callable \
shader-host-callable host-host-callable host-object object-code shader-object-code host-object-code llvm-ir \
llvm-shader-ir llvm-host-ir host-llvm-ir shader-llvm-ir dxbc dxbc-asm dxbc-assembly metallib metallib-asm \
metal-lib metal-lib-asm wgsl-spirv wgsl-spirv-asm wgsl-spirv-assembly none unknown hostvm host-vm slangvm slang-vm";

/// The language and the version that a profile or a capability names, such as `spirv_1_3`, `vs_6_0` or `glsl_vertex_450`.
fn version_of(name: &str) -> Option<(Lang, (u8, u8))> {
    let (family, rest) = name.trim_start_matches('_').split_once('_')?;
    if matches!(family, "glsl" | "GLSL") {
        let version = rest.rsplit('_').next()?;
        // One with fewer digits is the version of SPIR-V that is made from the text.
        let (major, minor) = version.split_at_checked(1).filter(|_| version.len() == 3)?;
        return Some((Lang::Glsl, (major.parse().ok()?, minor.parse().ok()?)));
    }
    let (major, minor) = rest.split_once('_')?;
    let lang = match family {
        "spirv" | "SPIRV" => Lang::Spirv,
        "metallib" | "METAL" => Lang::Metal,
        _ => Lang::Hlsl,
    };
    Some((lang, (major.parse().ok()?, minor.parse().ok()?)))
}

/// The mistake of a name that is no profile and no capability.
fn unknown(name: &str) -> Bad {
    let what = format!(
        "there is no profile or capability '{name}'; a profile has a name such as 'sm_6_6', 'glsl_460' or 'spirv_1_5'"
    );
    Bad::Wrong(14, what)
}

impl TargetArgs {
    /// Starts another target with the options that hold for all.
    pub fn with_name(&self, name: &str) -> Result<TargetArgs, Bad> {
        let found = form_of(name);
        let ours = "spirv, spirv-asm, metal, wgsl, glsl, hlsl, dxil and dxil-asm";
        if found.is_none() && !OTHERS.split_ascii_whitespace().any(|o| o == name) {
            let what = format!("there is no target '{name}'; slag writes {ours}");
            return Err(Bad::Wrong(13, what));
        }
        Ok(TargetArgs {
            // The ending of a file and the older names stand for the same target.
            name: match found {
                Some((Lang::Spirv, Form::Code)) => "spirv".into(),
                Some((Lang::Spirv, Form::Assembly)) => "spirv-asm".into(),
                Some((Lang::Dxil, Form::Assembly)) => "dxil-asm".into(),
                _ => name.into(),
            },
            lang: found.map(|f| f.0),
            form: found.map_or(Form::Code, |f| f.1),
            profiles: Vec::new(),
            refused: found.is_none().then(|| format!("it writes {ours}")),
            ..self.clone()
        })
    }

    /// Whether both write the same thing, whatever their names and options are.
    pub fn is_like(&self, other: &TargetArgs) -> bool {
        match (self.lang, other.lang) {
            (None, None) => self.name == other.name,
            (a, b) => (a, self.form) == (b, other.form),
        }
    }
    pub fn has_one_entry_per_file(&self) -> bool {
        outputs::holds_one_entry(&self.name)
    }
    pub fn has_other_profiles(&self) -> bool {
        self.profiles.iter().any(|p| *p != self.profiles[0])
    }
    /// Whether the code has to compute exactly as the source says.
    pub fn is_exact(&self) -> bool {
        self.options.is_exact
    }

    /// Follows `-profile`, whose value can go on with capabilities. Gives the stage in the name.
    pub fn set_profile(&mut self, value: &str) -> Result<Option<Stage>, Bad> {
        let (name, more) = value.split_once('+').unwrap_or((value, ""));
        let profile = Profile::named(name).ok_or_else(|| unknown(name))?;
        self.profiles.push(name.into());
        self.options.profile = Some(profile);
        self.options.library |= name.starts_with("lib_");
        self.version = version_of(name).or(self.version);
        self.add_capabilities(more)?;
        // Every stage is a capability too, as in `sm_6_6+fragment`.
        let stage = more.split('+').find_map(Stage::from_name);
        Ok(profile.stage.or(stage))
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
            // Upstream does not round up the size of a struct here, and hosts have learned where its code reads.
            "-fvk-use-dx-layout" => rules(Rules::D3dConstant, Rules::Scalar),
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
                let (lines, files) = one_of(option, &value()?, &LINES)?;
                (self.lines, self.options.files) = (Some(lines), files);
            }
            "-obfuscate" => self.options.hides_names = true,
            "-debug-info-include-source" => self.options.has_sources = true,
            "-separate-debug-info" => self.options.separates_debug = true,
            "-separate-debug-info-output" => self.debug_output = Some(value()?),
            "-fspv-reflect" => self.options.tells_types = true,
            "-preserve-params" => self.options.keeps_params = true,
            "-fvk-invert-y" => self.options.turns_y = true,
            "-fvk-use-dx-position-w" => self.options.inverts_w = true,
            "-no-mangle" => self.options.keeps_names = true,
            "-no-hlsl-binding" => self.options.layout.only_named = true,
            "-no-hlsl-pack-constant-buffer-elements" => self.options.spreads_buffers = true,
            // No arithmetic is ever changed here. Without `precise` only the next compiler may do it.
            "-fp-mode" | "-floating-point-mode" => {
                self.options.is_exact = one_of(option, &value()?, &ARITHMETIC)?;
            }
            "-capability" => self.add_capabilities(&value()?)?,
            "-whole-program" => self.options.library = true,
            // Everything that starts like this and is no option by itself is one of these.
            _ if option.starts_with("-g") => {
                if let Some(lines) = one_of("-g", &option[2..], &DEBUG)? {
                    self.options.lines = lines;
                }
            }
            _ => return Ok(false),
        }
        Ok(true)
    }

    /// Finds options about debug information that this target has no use for, and those that contradict each other.
    pub fn check_debug(&mut self, warnings: &mut Vec<(Code, String)>) -> Result<(), Bad> {
        let options = &mut self.options;
        let is_spirv = self.lang.unwrap_or(Lang::Spirv) == Lang::Spirv;
        if options.has_sources && !is_spirv {
            let what = "'-debug-info-include-source' changes only SPIR-V";
            warnings.push((Code::upstream(21), what.into()));
        } else if options.has_sources && options.lines == Lines::None {
            let what = "'-debug-info-include-source' needs debug information; add '-g1' or '-g2'";
            return Err(Bad::Wrong(57007, what.into()));
        }
        if options.separates_debug && !(is_spirv && self.form == Form::Code) {
            let what =
                "'-separate-debug-info' changes only binary SPIR-V, which '-target spirv' asks for";
            warnings.push((Code::upstream(18), what.into()));
            options.separates_debug = false;
            // The other targets on the command line may have use for the path.
            self.debug_output = None;
        }
        if options.hides_names && options.lines != Lines::None {
            let what =
                "'-obfuscate' leaves out all debug information, because it would show the source";
            warnings.push((TAKEN_BACK, what.into()));
        }
        match (&self.debug_output, options.separates_debug) {
            (Some(_), false) => {
                let what = "'-separate-debug-info-output' does nothing without '-separate-debug-info'; add it";
                Err(Bad::Wrong(110, what.into()))
            }
            (None, true) if self.outputs.iter().all(|o| o == "-") => {
                let what = "'-separate-debug-info' needs a file to write to; add '-o <path>' or '-separate-debug-info-output <path>'";
                Err(Bad::Wrong(109, what.into()))
            }
            (Some(path), true) if self.outputs.contains(path) => {
                let what = format!(
                    "'-separate-debug-info-output' and '-o' both write '{path}'; give them different paths"
                );
                Err(Bad::Wrong(111, what))
            }
            (Some(_), true) if self.outputs.len() > 1 => {
                let what = "'-separate-debug-info-output' names one file for the code of several entry points; leave it out to have one beside each '-o'";
                Err(Bad::Wrong(114, what.into()))
            }
            _ => Ok(()),
        }
    }

    /// Where the second module for a code goes. Without a name it is beside the code.
    pub fn debug_path(&self, code: &str) -> String {
        if let Some(path) = &self.debug_output {
            return path.clone();
        }
        let start = code.rfind(['/', '\\']).map_or(0, |i| i + 1);
        let end = code[start..].rfind('.').map_or(code.len(), |i| start + i);
        format!("{}.dbg.spv", &code[..end])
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
            _ => (0, 0),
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
        assert_eq!(version("metal"), (0, 0));
        assert_eq!(version("hlsl"), (0, 0));
    }

    #[test]
    fn names_say_versions() {
        let versions = [
            ("spirv_1_3", Some((Lang::Spirv, (1, 3)))),
            ("SPIRV_1_6", Some((Lang::Spirv, (1, 6)))),
            ("metallib_3_2", Some((Lang::Metal, (3, 2)))),
            ("sm_6_10", Some((Lang::Hlsl, (6, 10)))),
            ("lib_6_6", Some((Lang::Hlsl, (6, 6)))),
            ("glsl_150", Some((Lang::Glsl, (1, 50)))),
            ("glsl_460", Some((Lang::Glsl, (4, 60)))),
            ("_GLSL_450", Some((Lang::Glsl, (4, 50)))),
            ("glsl_vertex_450", Some((Lang::Glsl, (4, 50)))),
            // This is the version of the SPIR-V that is made from the text.
            ("glsl_spirv_1_4", None),
            ("SPV_KHR_ray_tracing", None),
            ("wgsl", None),
        ];
        for (name, version) in versions {
            assert_eq!(version_of(name), version, "{name}");
        }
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
