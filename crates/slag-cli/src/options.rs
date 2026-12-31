//! Every option that `slangc` has and what `slagc` does with it, and the few that only `slagc` has.
//!
//! This one list is what the parser looks into for options that it does not follow, and what `-h` prints.
//! `docs/options.md` says the same in the language of the documents, and a test keeps the two together.

/// What an option of `slangc` does here.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Use {
    /// The parser has a case for it.
    Followed,
    /// It is taken, but changes nothing that anybody could see.
    Idle(&'static str),
    /// Something that the user asks for would be missing, so the command line cannot be followed.
    Refused(&'static str),
}

pub struct Opt {
    /// The first name is the usual one. `...` at the end of a name stands for a value without a space before it.
    pub names: &'static [&'static str],
    /// The values that follow, one word for each.
    pub values: &'static str,
    pub about: &'static str,
    pub usage: Use,
}

impl Opt {
    /// How many words behind the option belong to it.
    pub fn count(&self) -> usize {
        self.values.split_whitespace().count()
    }
    /// Whether a word of the command line is this option.
    fn is(&self, word: &str) -> bool {
        self.names.iter().any(|n| match n.strip_suffix("...") {
            Some(start) => word.starts_with(start),
            None => word == *n,
        })
    }
}

pub struct Group {
    pub name: &'static str,
    pub options: &'static [Opt],
}

const fn followed(
    names: &'static [&'static str],
    values: &'static str,
    about: &'static str,
) -> Opt {
    Opt {
        names,
        values,
        about,
        usage: Use::Followed,
    }
}
const fn idle(names: &'static [&'static str], values: &'static str, why: &'static str) -> Opt {
    Opt {
        names,
        values,
        about: "",
        usage: Use::Idle(why),
    }
}
const fn refused(names: &'static [&'static str], values: &'static str, why: &'static str) -> Opt {
    Opt {
        names,
        values,
        about: "",
        usage: Use::Refused(why),
    }
}

pub const NO_MODULES: &str =
    "slag neither reads nor writes '.slang-module' files; use the source files instead";
pub const NO_ARCHIVES: &str =
    "slag writes no archives and no folders; name one file for each target instead";
const NO_COVERAGE: &str = "slag does not count which lines run";
const NO_REPRO: &str =
    "slag does not record compilations; keep the command line and the sources instead";
const NO_DUMPS: &str = "it shows the inside of 'slangc', which slag does not have; '-mono-ir <path>' writes the program in the form that slag has";
const NO_LLVM: &str = "it is about code for CPUs, which slag does not write";
const NOTHING_TO_CHECK: &str =
    "it checks the inside of 'slangc'; slag always checks what it is going to write";

pub const GROUPS: &[Group] = &[
    Group {
        name: "General",
        options: &[
            followed(
                &["-D..."],
                "",
                "Define a macro: '-D<name>[=<value>]' or '-D <name>[=<value>]'.",
            ),
            followed(
                &["-I..."],
                "",
                "Look for included and imported files in this folder, too: '-I<path>' or '-I <path>'.",
            ),
            followed(
                &["-entry"],
                "<name>",
                "Compile this function. Without any, all functions with a '[shader]' attribute are compiled.",
            ),
            followed(
                &["-stage"],
                "<stage>",
                "The stage of the '-entry' before it, unless the function has an attribute for it.",
            ),
            followed(
                &["-specialize"],
                "<type>",
                "A generic argument for the '-entry' before it. Write ' , ' between several.",
            ),
            followed(
                &["-target"],
                "<target>",
                "What to write: spirv, spirv-asm, metal, wgsl, glsl, hlsl, dxil or dxil-asm.",
            ),
            followed(
                &["-profile"],
                "<profile>[+<capability>...]",
                "What the target has, such as spirv_1_3, sm_6_6, cs_6_0 or glsl_450.",
            ),
            followed(
                &["-o"],
                "<path>",
                "Write the output into this file. The ending chooses the target if there is no '-target'. '-' prints it.",
            ),
            followed(
                &["-lang"],
                "<language>",
                "The language of the files after it: slang, hlsl or glsl, or mono-ir for what '-mono-ir' has written.",
            ),
            followed(
                &["-std"],
                "<version>",
                "The version of the language for sources that do not name one: 2018, 2025, 2026 or latest.",
            ),
            followed(
                &["-module-name"],
                "<name>",
                "The name of the module that all Slang files of the command line make together.",
            ),
            followed(
                &["-matrix-layout-column-major"],
                "",
                "Matrices lie in memory column after column, unless their type says otherwise. This is the default.",
            ),
            followed(
                &["-matrix-layout-row-major"],
                "",
                "Matrices lie in memory row after row, unless their type says otherwise.",
            ),
            followed(
                &["-bitfield-packing-rules"],
                "<rules>",
                "How fields of some bits share memory: default, msvc or legacy-msb-first-msvc.",
            ),
            followed(
                &["-msvc-style-bitfield-packing"],
                "",
                "The old name of '-bitfield-packing-rules legacy-msb-first-msvc'.",
            ),
            followed(
                &["-conformance"],
                "<type>:<interface>[=<number>]",
                "Values of this interface can have this type, although the program never makes one.",
            ),
            followed(
                &["-unscoped-enum"],
                "",
                "The cases of an 'enum' can be used without its name. 'enum class' stays as it is.",
            ),
            followed(
                &["-zero-initialize"],
                "",
                "Variables without an initial value start with zeros, or with what their type says about its fields.",
            ),
            followed(
                &["-disable-short-circuit"],
                "",
                "'&&' and '||' compute both sides.",
            ),
            followed(
                &["-restrictive-capability-check"],
                "",
                "What the target does not have is a mistake, also when the profile is for another target.",
            ),
            followed(
                &["-ignore-capabilities"],
                "",
                "Say nothing about what the target does not have.",
            ),
            followed(
                &["-preserve-params"],
                "",
                "Declare all parameters in the output, also those that the shader does not use.",
            ),
            followed(
                &["-reflection-json"],
                "<path>",
                "Write the parameters and where they are bound into this file. '-' prints them.",
            ),
            followed(
                &["-depfile"],
                "<path>",
                "Write a rule for 'make' with all files that the output depends on. '-' prints it.",
            ),
            followed(
                &["-warnings-as-errors"],
                "all|<id>[,<id>...]",
                "These warnings count as errors.",
            ),
            followed(
                &["-warnings-disable"],
                "<id>[,<id>...]",
                "Do not print these warnings. An <id> is a number or a name.",
            ),
            followed(
                &["-notes-disable"],
                "<id>[,<id>...]",
                "Do not print these notes.",
            ),
            followed(
                &["-Wall", "-Wextra", "-Wpedantic"],
                "",
                "Print the warnings of this group, too. '-Wextra' is always on.",
            ),
            followed(
                &["-W..."],
                "",
                "Print this warning, also when its group is off or an option before has disabled it: '-W<id>'.",
            ),
            followed(&["-Wno-..."], "", "Do not print this warning: '-Wno-<id>'."),
            followed(
                &["-dump-warning-diagnostics"],
                "",
                "Print the numbers and names of all warnings.",
            ),
            followed(
                &["-disable-non-essential-validations"],
                "",
                "Do not warn about variables without a value, functions that can end without one, and shifts by too much.",
            ),
            followed(
                &["-report-checkpoint-intermediates"],
                "",
                "Print which values the derivatives of a function keep from its first run.",
            ),
            followed(
                &["-report-dynamic-dispatch-sites"],
                "",
                "Print the calls that choose between several types when the program runs.",
            ),
            followed(
                &["-validate-with-downstream-compiler"],
                "",
                "Let the compiler for the target check the output: spirv-val, glslang, dxc, fxc, metal or tint, from the PATH or from '-<compiler>-path'.",
            ),
            followed(
                &["-source-embed-style"],
                "<style>",
                "Write the output as a C array: none, default, text, binary-text, u8, u16, u32 or u64.",
            ),
            followed(&["-source-embed-name"], "<name>", "The name of that array."),
            followed(
                &["-source-embed-language"],
                "<language>",
                "The language of that array: c or cpp, which look the same.",
            ),
            followed(&["-v", "-version"], "", "Print the version of slag."),
            followed(
                &["-h", "-help", "--help"],
                "[<group>]",
                "Print the options, or those of one group.",
            ),
            followed(
                &["--"],
                "",
                "Everything after it is a file. '-' reads the source from the standard input and needs a '-lang'.",
            ),
            idle(&["-help-style"], "<style>", "the help has only one form"),
            idle(
                &["-emit-ir"],
                "",
                "it adds to files that slag refuses to write",
            ),
            idle(
                &["-minimum-slang-optimization"],
                "",
                "slag has only one way of making code",
            ),
            idle(
                &["-skip-spirv-validation"],
                "",
                "nothing validates the output unless '-validate-with-downstream-compiler' asks for it",
            ),
            idle(
                &["-report-downstream-time"],
                "",
                "slag calls no other compiler to make the output",
            ),
            idle(
                &["-report-perf-benchmark", "-report-detailed-perf-benchmark"],
                "",
                "it is about the time that the steps of 'slangc' take",
            ),
            idle(
                &["-disable-source-map"],
                "",
                "slag never writes a source map",
            ),
            refused(
                &[
                    "-trace-coverage",
                    "-trace-function-coverage",
                    "-trace-branch-coverage",
                    "-trace-coverage-boolean",
                ],
                "",
                NO_COVERAGE,
            ),
            refused(&["-trace-coverage-binding"], "<index> <space>", NO_COVERAGE),
            refused(&["-trace-coverage-bindless-index"], "<index>", NO_COVERAGE),
            refused(&["-trace-coverage-reserved-space"], "<space>", NO_COVERAGE),
            refused(&["-trace-coverage-counter-width"], "<bits>", NO_COVERAGE),
            refused(&["-coverage-manifest-output"], "<path>", NO_COVERAGE),
        ],
    },
    Group {
        name: "Target",
        options: &[
            followed(
                &["-capability"],
                "<capability>[+<capability>...]",
                "The target has this, too.",
            ),
            followed(
                &["-g..."],
                "",
                "Tell in the output about the source: '-g0' nothing, '-g1' files and lines, '-g2', '-g3' or '-g' also texts, functions and variables. '-gdwarf', '-gpdb' and other formats change nothing.",
            ),
            followed(
                &["-debug-info-include-source"],
                "",
                "Put the texts of the files into the SPIR-V of '-g1', too.",
            ),
            followed(
                &["-separate-debug-info"],
                "",
                "Write what '-g' adds to SPIR-V into a file of its own, whose name ends with '.dbg.spv'.",
            ),
            followed(
                &["-separate-debug-info-output"],
                "<path>",
                "The name of that file. '-' prints it.",
            ),
            followed(
                &["-obfuscate"],
                "",
                "Leave the names, files and lines of the source out of the output.",
            ),
            followed(
                &["-line-directive-mode"],
                "<mode>",
                "How to write '#line': none, default, standard, glsl (with numbers for the files) or source-map (none, as slag writes no map).",
            ),
            followed(
                &["-fp-mode", "-floating-point-mode"],
                "<mode>",
                "Whether the next compiler may change arithmetic: default, fast or precise.",
            ),
            followed(
                &[
                    "-denorm-mode-fp16",
                    "-denorm-mode-fp32",
                    "-denorm-mode-fp64",
                ],
                "<mode>",
                "What SPIR-V asks for about very small numbers: any, preserve or ftz. In DXIL there is only the one for 32 bits.",
            ),
            followed(
                &[
                    "-fvk-b-shift",
                    "-fvk-t-shift",
                    "-fvk-s-shift",
                    "-fvk-u-shift",
                ],
                "<n> <space>",
                "Add a number to the bindings that come from registers of this kind. The space can be 'all'.",
            ),
            followed(
                &["-fvk-bind-globals"],
                "<n> <set>",
                "Bind the buffer with the loose parameters there.",
            ),
            followed(
                &["-fvk-invert-y"],
                "",
                "Negate the y of the position that a shader gives in SPIR-V and GLSL.",
            ),
            followed(
                &["-fvk-use-dx-position-w"],
                "",
                "Give fragment shaders in SPIR-V and GLSL the w of the position as Direct3D has it.",
            ),
            followed(
                &["-fvk-use-entrypoint-name"],
                "",
                "Keep the name of the entry point in SPIR-V instead of 'main'.",
            ),
            followed(
                &["-fvk-use-scalar-layout", "-force-glsl-scalar-layout"],
                "",
                "Buffers are laid out without padding.",
            ),
            followed(
                &["-fvk-use-dx-layout"],
                "",
                "Buffers are laid out as in Direct3D.",
            ),
            followed(&["-fvk-use-c-layout"], "", "Buffers are laid out as in C."),
            followed(
                &["-fvk-use-gl-layout"],
                "",
                "Raw buffers are laid out as std430.",
            ),
            followed(
                &["-fspv-reflect"],
                "",
                "Say in SPIR-V which types of HLSL the parameters have.",
            ),
            followed(
                &["-default-image-format-unknown"],
                "",
                "Images for which the source gives no format get none in the output.",
            ),
            followed(
                &["-bindless-space-index"],
                "<set>",
                "Put the descriptors of handles into this set.",
            ),
            followed(
                &["-spirv-resource-heap-stride", "-spirv-sampler-heap-stride"],
                "<bytes>",
                "How far apart the descriptors in the heap are.",
            ),
            followed(
                &["-spirv-unified-descriptor-heap-stride"],
                "",
                "All resources in the heap are as far apart as the largest of them needs.",
            ),
            followed(
                &["-enable-effect-annotations"],
                "",
                "Read the '<...>' of HLSL effects behind variables, and leave it out.",
            ),
            idle(
                &["-incomplete-library"],
                "",
                "slag only writes whole programs, and says which function has no body",
            ),
            idle(
                &["-O..."],
                "",
                "the output is always small enough for the next compiler, which optimizes it: '-O0' to '-O3'",
            ),
            idle(
                &["-emit-spirv-directly", "-emit-spirv-via-glsl"],
                "",
                "slag always writes SPIR-V by itself",
            ),
            idle(
                &["-disable-dynamic-dispatch", "-disable-specialization"],
                "",
                "slag chooses by itself where the program has to decide while it runs",
            ),
            idle(
                &["-spirv-core-grammar"],
                "<path>",
                "slag knows the instructions by itself, and says which ones it does not know",
            ),
            idle(&["-emit-cpu-via-cpp", "-emit-cpu-via-llvm"], "", NO_LLVM),
            idle(&["-llvm-target-triple"], "<triple>", NO_LLVM),
            idle(&["-llvm-cpu"], "<name>", NO_LLVM),
            idle(&["-llvm-features"], "<list>", NO_LLVM),
        ],
    },
    Group {
        name: "Downstream",
        options: &[
            followed(
                &["-<compiler>-path"],
                "<path>",
                "Where '-validate-with-downstream-compiler' finds this compiler.",
            ),
            followed(
                &["-get-<compiler>-path"],
                "",
                "Print where it finds this compiler.",
            ),
            idle(
                &["-X..."],
                "<option>",
                "slag calls no other compiler to make the output: '-X<compiler> <option>' or '-X<compiler>... <options> -X.'. A warning says so where that compiler would have made it",
            ),
            idle(
                &["-default-downstream-compiler"],
                "<language> <compiler>",
                "slag calls no other compiler to make the output",
            ),
            refused(
                &["-pass-through"],
                "<compiler>",
                "it gives the input to another compiler; call that one",
            ),
        ],
    },
    Group {
        name: "Debugging",
        options: &[
            followed(
                &["-E", "-output-preprocessor"],
                "",
                "Print the source as the preprocessor leaves it, and stop.",
            ),
            followed(
                &["-no-codegen", "-skip-codegen"],
                "",
                "Check the program and lay out its parameters, but write no code.",
            ),
            followed(
                &["-mono-ir"],
                "<path>",
                "Write the program as the back half of the compiler gets it for the only target. '-' prints it. An input file with the ending '.mono-ir' goes on from there. 'slangc' does not have this option.",
            ),
            followed(
                &["-output-includes"],
                "",
                "Print the files that are read, each below the one that includes it.",
            ),
            idle(
                &["-verbose-paths"],
                "",
                "messages name files by the way in which they were found, as those of 'slangc' do",
            ),
            idle(
                &[
                    "-validate-ir",
                    "-validate-ir-detailed",
                    "-verify-debug-serial-ir",
                ],
                "",
                NOTHING_TO_CHECK,
            ),
            refused(
                &[
                    "-dump-ast",
                    "-dump-ir",
                    "-dump-ir-ids",
                    "-dump-intermediates",
                ],
                "",
                NO_DUMPS,
            ),
            refused(&["-dump-ir-before", "-dump-ir-after"], "<passes>", NO_DUMPS),
            refused(&["-dump-intermediate-prefix"], "<prefix>", NO_DUMPS),
            refused(&["-dump-module"], "<path>", NO_DUMPS),
            refused(&["-get-module-info"], "<path>", NO_MODULES),
            refused(&["-get-supported-module-versions"], "", NO_MODULES),
        ],
    },
    Group {
        name: "Experimental",
        options: &[
            refused(
                &["-heterogeneous"],
                "",
                "slag writes no code for the CPU, and 'slangc' itself only has it in its help",
            ),
            followed(
                &["-Gec"],
                "",
                "HLSL files may assign to global parameters. Each run of a shader changes a copy of its own.",
            ),
            followed(
                &["-fhlsl-methods-mutating-by-default"],
                "",
                "Methods in HLSL files may change their object.",
            ),
            followed(
                &["-allow-glsl"],
                "",
                "The old way to say that every file is GLSL. Write '-lang glsl' instead.",
            ),
            followed(
                &["-experimental-feature"],
                "",
                "Allow modules and forms of the language that may still change.",
            ),
            followed(
                &["-enable-experimental-dynamic-dispatch"],
                "",
                "Allow 'dyn' and 'some' where version 2025 of the language did.",
            ),
            followed(
                &["-validate-uniformity"],
                "",
                "Report values that differ between threads where all have to be the same.",
            ),
            followed(
                &["-no-mangle"],
                "",
                "Parameters, and the members of constant buffers, keep their names in the output where its language allows them.",
            ),
            followed(
                &["-no-hlsl-binding"],
                "",
                "Write registers into HLSL only where the source gives them.",
            ),
            followed(
                &["-no-hlsl-pack-constant-buffer-elements"],
                "",
                "Write the members of constant buffers into HLSL without a struct around them.",
            ),
            followed(
                &["-enable-machine-readable-diagnostics"],
                "",
                "Print messages as lines with fields that tabs separate.",
            ),
            followed(
                &["-diagnostic-format"],
                "<format>",
                "Print messages as usual with 'default', or with 'vs' as Visual Studio reads them.",
            ),
            followed(
                &["-diagnostic-color"],
                "<when>",
                "Print messages in color: always, never or auto, which looks for a terminal.",
            ),
            idle(
                &["-enable-experimental-rich-diagnostics"],
                "",
                "messages always show the lines of the source",
            ),
            idle(
                &["-file-system"],
                "<type>",
                "all ways to read files find the same ones: default, load-file or os",
            ),
            idle(&["-enable-experimental-passes"], "", "there are none"),
            idle(
                &["-embed-downstream-ir"],
                "",
                "it adds to files that slag refuses to write",
            ),
        ],
    },
    Group {
        name: "Internal",
        options: &[
            followed(
                &["-whole-program"],
                "",
                "One output for all entry points. For DXIL this is a library.",
            ),
            idle(
                &["-loop-inversion"],
                "",
                "the next compiler chooses the form of loops",
            ),
            idle(
                &["-ir-compression"],
                "<type>",
                "it is about files that slag refuses to write",
            ),
            idle(
                &["-archive-type"],
                "<type>",
                "it is about files that slag refuses to write",
            ),
            refused(&["-r"], "<path>", NO_MODULES),
            refused(
                &["-load-core-module"],
                "<path>",
                "slag brings its library with it and cannot use another one",
            ),
            refused(
                &[
                    "-save-core-module",
                    "-save-core-module-bin-source",
                    "-save-glsl-module-bin-source",
                ],
                "<path>",
                "slag brings its library with it and has no file for it",
            ),
            refused(
                &["-compile-core-module", "-doc"],
                "",
                "slag brings its library with it and never compiles it",
            ),
            refused(
                &["-track-liveness"],
                "",
                "slag does not mark in the output how long a variable is used",
            ),
        ],
    },
    Group {
        name: "Interpreter",
        options: &[
            followed(
                &["-run-main"],
                "",
                "Run 'main', or the '-entry', once. 'slangc' does not have this option.",
            ),
            followed(
                &["-run"],
                "<path>",
                "Run the job that this file describes. 'slangc' does not have this option.",
            ),
        ],
    },
    Group {
        name: "Repro",
        options: &[
            refused(
                &[
                    "-dump-repro",
                    "-extract-repro",
                    "-load-repro",
                    "-load-repro-directory",
                    "-repro-file-system",
                    "-repro-fallback-directory",
                ],
                "<path>",
                NO_REPRO,
            ),
            refused(&["-dump-repro-on-error"], "", NO_REPRO),
        ],
    },
    Group {
        name: "Deprecated",
        options: &[idle(
            &["-parameter-blocks-use-register-spaces"],
            "",
            "parameter blocks have spaces of their own wherever the target has them",
        )],
    },
];

/// Finds what `slangc` has under this name.
pub fn find(word: &str) -> Option<&'static Opt> {
    let all = || GROUPS.iter().flat_map(|g| g.options);
    // `-output-includes` is no `-o...`, so whole names go first.
    let whole = all().find(|o| o.names.contains(&word));
    whole.or_else(|| all().find(|o| o.is(word)))
}

const USAGE: &str = "\
Usage: slagc [options...] [--] <files>

Exit codes:
  0    Everything went well.
  1    The command line is wrong, or a program that was run ended early.
  2    The program has mistakes.
  77   The program or the command line needs something that slag does not have.
  101  slag has a defect.

Groups of options, for '-h <group>': ";

/// The text for `-h`, for all groups or for one of them. `None` when there is no such group.
pub fn help(group: Option<&str>) -> Option<String> {
    let names: Vec<&str> = GROUPS.iter().map(|g| g.name).collect();
    let mut out = match group {
        None => format!("{USAGE}{}\n", names.join(", ")),
        Some("help-category") => names.join("\n") + "\n",
        Some(_) => String::new(),
    };
    for g in GROUPS {
        if group.is_some_and(|name| !name.eq_ignore_ascii_case(g.name)) {
            continue;
        }
        out += &format!("\n{}\n", g.name);
        for o in g.options {
            let names = o.names.join(", ").replace("...", "");
            out += format!("  {names} {}", o.values).trim_end();
            out += "\n      ";
            out += &match o.usage {
                Use::Followed => o.about.to_string(),
                Use::Idle(why) => format!("Changes nothing: {why}."),
                Use::Refused(why) => format!("Not possible: {why}."),
            };
            out += "\n";
        }
    }
    (!out.is_empty()).then_some(out)
}
