//! Shows the code to the compilers that come after slag, when the command line asks for it.
//!
//! slag needs none of them to write code. A user who wants to know before the program runs whether they accept it can let `slagc` start them.

use crate::System;
use slag::ir::{Lang, Stage};

/// A program that can judge code, with the names under which it is found.
struct Judge {
    /// The names of the program, the usual one first.
    programs: &'static [&'static str],
    /// The options `-<compiler>-path` that can name its file or its folder.
    compilers: &'static [&'static str],
    /// The end of the name of the file, by which some of them know the language.
    ending: &'static str,
}

const SPIRV_VAL: Judge = Judge {
    programs: &["spirv-val"],
    compilers: &["spirv-dis", "spirv-opt", "glslang"],
    ending: "spv",
};
const GLSLANG: Judge = Judge {
    programs: &["glslang", "glslangValidator"],
    compilers: &["glslang"],
    ending: "glsl",
};
const DXC: Judge = Judge {
    programs: &["dxc"],
    compilers: &["dxc"],
    ending: "hlsl",
};
const FXC: Judge = Judge {
    programs: &["fxc"],
    compilers: &["fxc"],
    ending: "hlsl",
};
const DXV: Judge = Judge {
    programs: &["dxv"],
    compilers: &["dxc"],
    ending: "dxil",
};
const METAL: Judge = Judge {
    programs: &["metal"],
    compilers: &["metal"],
    ending: "metal",
};
const TINT: Judge = Judge {
    programs: &["tint"],
    compilers: &["tint"],
    ending: "wgsl",
};

/// Where programs write that nobody wants to read.
const NOWHERE: &str = if cfg!(windows) { "NUL" } else { "/dev/null" };

/// Code that is to be judged.
pub struct Sample<'a> {
    pub lang: Lang,
    /// The version of the language, as the profile gives it.
    pub version: (u8, u8),
    /// The stage and the name of the only entry point. `None` for a library.
    pub entry: Option<(Stage, &'a str)>,
    pub code: &'a [u8],
}

/// Why code cannot be recommended.
#[derive(Debug, PartialEq)]
pub enum Verdict {
    Good,
    /// What the program says about it.
    Bad(String),
    /// The program that would know is not there. This is how to give it.
    NoJudge(String),
}

/// Where a compiler of the command line is, as `-get-<compiler>-path` prints it.
pub fn find(name: &str, paths: &[(String, String)], system: &mut dyn System) -> Option<String> {
    let judges = [&GLSLANG, &DXC, &FXC, &METAL, &TINT];
    let judge = judges.into_iter().find(|j| j.compilers == [name]);
    let own = [name];
    locate(judge.map_or(&own, |j| j.programs), &[name], paths, system)
}

fn locate(
    programs: &[&str],
    compilers: &[&str],
    paths: &[(String, String)],
    system: &mut dyn System,
) -> Option<String> {
    // The last option counts, as everywhere.
    for (_, path) in paths
        .iter()
        .rev()
        .filter(|(c, _)| compilers.contains(&c.as_str()))
    {
        // It can be the program itself, or the folder with it.
        let named = |p: &&str| {
            let file = path.rsplit(['/', '\\']).next().unwrap_or(path);
            file.split('.').next() == Some(*p)
        };
        if programs.iter().any(&named)
            && let Some(found) = system.find_program(path)
        {
            return Some(found);
        }
        for p in programs {
            if let Some(found) = system.find_program(&format!("{path}/{p}")) {
                return Some(found);
            }
        }
    }
    programs.iter().find_map(|p| system.find_program(p))
}

/// The first letters of the profile of a stage in HLSL.
fn family(stage: Stage) -> &'static str {
    match stage {
        Stage::Vertex => "vs",
        Stage::Fragment => "ps",
        Stage::Geometry => "gs",
        Stage::Hull => "hs",
        Stage::Domain => "ds",
        Stage::Compute => "cs",
        Stage::Mesh => "ms",
        Stage::Amplification => "as",
        // The rest only exists in libraries.
        _ => "lib",
    }
}

/// The name of a stage for glslang.
fn glsl_stage(stage: Stage) -> &'static str {
    match stage {
        Stage::Vertex => "vert",
        Stage::Fragment => "frag",
        Stage::Geometry => "geom",
        Stage::Hull => "tesc",
        Stage::Domain => "tese",
        Stage::Mesh => "mesh",
        Stage::Amplification => "task",
        Stage::RayGeneration => "rgen",
        Stage::Intersection => "rint",
        Stage::AnyHit => "rahit",
        Stage::ClosestHit => "rchit",
        Stage::Miss => "rmiss",
        Stage::Callable => "rcall",
        _ => "comp",
    }
}

fn words(list: &[&str]) -> Vec<String> {
    list.iter().map(|w| w.to_string()).collect()
}

/// The program that knows the language, and its arguments before the file.
fn judge_of(s: &Sample) -> (&'static Judge, Vec<String>) {
    let (stage, name) = s.entry.map_or((None, ""), |(s, n)| (Some(s), n));
    match s.lang {
        Lang::Spirv => (&SPIRV_VAL, words(&["--scalar-block-layout"])),
        Lang::Glsl => {
            let stage = stage.map_or("comp", glsl_stage);
            // Only with `-V` does it know the words of Vulkan, and then it always writes a file.
            let args = [
                "-V",
                "--target-env",
                "vulkan1.3",
                "-S",
                stage,
                "-o",
                NOWHERE,
            ];
            (&GLSLANG, words(&args))
        }
        Lang::Dxil => (&DXV, Vec::new()),
        Lang::Metal => (&METAL, words(&["-x", "metal", "-fsyntax-only"])),
        // Tint has to be told what to write, even when nobody wants to have it.
        Lang::Wgsl => (&TINT, words(&["--format", "wgsl"])),
        _ => {
            let family = stage.map_or("lib", family);
            // DXC knows nothing before 6.0, and FXC nothing from there on.
            let is_old = s.version.0 != 0 && s.version.0 < 6 && family != "lib";
            let (major, minor) = match s.version {
                (0, _) if stage == Some(Stage::Node) => (6, 8),
                (0, _) => (6, 6),
                v => v,
            };
            let mut args = match is_old {
                true => words(&["/nologo", "/T", &format!("{family}_{major}_{minor}")]),
                false => words(&["-T", &format!("{family}_{major}_{minor}")]),
            };
            if family != "lib" {
                args.extend(words(&[if is_old { "/E" } else { "-E" }, name]));
            }
            if !is_old && (major, minor) >= (6, 2) {
                args.push("-enable-16bit-types".into());
            }
            (if is_old { &FXC } else { &DXC }, args)
        }
    }
}

/// Lets the compiler for the language look at the code.
pub fn judge(s: &Sample, paths: &[(String, String)], system: &mut dyn System) -> Verdict {
    let (judge, args) = judge_of(s);
    let Some(program) = locate(judge.programs, judge.compilers, paths, system) else {
        let (program, option) = (judge.programs[0], judge.compilers[0]);
        return Verdict::NoJudge(format!(
            "cannot check the code for {}, because there is no '{program}'; put it on the PATH, or name its folder with '-{option}-path'",
            s.lang.title()
        ));
    };
    match system.show_to(&program, &args, judge.ending, s.code) {
        Some((true, _)) => Verdict::Good,
        Some((false, text)) => {
            let text = text.trim_end();
            Verdict::Bad(format!("'{program}' does not accept the code:\n{text}"))
        }
        None => Verdict::NoJudge(format!("cannot start '{program}'")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A computer on which only some programs exist.
    #[derive(Default)]
    struct Shelf {
        programs: Vec<&'static str>,
        /// The arguments of the last start.
        shown: Vec<String>,
    }

    impl System for Shelf {
        fn read(&mut self, _: &str) -> Option<Vec<u8>> {
            None
        }
        fn identity(&mut self, _: &str) -> String {
            String::new()
        }
        fn write(&mut self, _: &str, _: &[u8]) -> bool {
            false
        }
        fn print(&mut self, _: &[u8]) {}
        fn print_error(&mut self, _: &str) {}
        fn find_program(&mut self, path: &str) -> Option<String> {
            self.programs.contains(&path).then(|| path.into())
        }
        fn show_to(
            &mut self,
            program: &str,
            args: &[String],
            ending: &str,
            code: &[u8],
        ) -> Option<(bool, String)> {
            self.shown = [&[program.into()], args, &[ending.into()]].concat();
            Some((code != b"bad", "line 1: no".into()))
        }
    }

    fn sample(lang: Lang, version: (u8, u8), code: &[u8]) -> Sample<'_> {
        Sample {
            lang,
            version,
            entry: Some((Stage::Fragment, "f")),
            code,
        }
    }

    #[test]
    fn the_language_and_its_version_choose_the_program() {
        let mut shelf = Shelf {
            programs: vec!["fxc", "dxc", "spirv-val", "glslang", "tint"],
            ..Shelf::default()
        };
        let mut shown = |lang, version| {
            assert_eq!(
                judge(&sample(lang, version, b"good"), &[], &mut shelf),
                Verdict::Good
            );
            shelf.shown.join(" ")
        };
        assert_eq!(shown(Lang::Hlsl, (6, 0)), "dxc -T ps_6_0 -E f hlsl");
        assert_eq!(shown(Lang::Hlsl, (5, 1)), "fxc /nologo /T ps_5_1 /E f hlsl");
        assert_eq!(
            shown(Lang::Spirv, (1, 5)),
            "spirv-val --scalar-block-layout spv"
        );
        assert_eq!(
            shown(Lang::Glsl, (4, 50)),
            format!("glslang -V --target-env vulkan1.3 -S frag -o {NOWHERE} glsl")
        );
        assert_eq!(shown(Lang::Wgsl, (0, 0)), "tint --format wgsl wgsl");
    }

    #[test]
    fn bad_code_and_a_missing_program_are_told_apart() {
        let mut shelf = Shelf {
            programs: vec!["/sdk/bin/spirv-val"],
            ..Shelf::default()
        };
        let bad = sample(Lang::Spirv, (1, 5), b"bad");
        let verdict = judge(&bad, &[], &mut shelf);
        assert!(matches!(verdict, Verdict::NoJudge(why) if why.contains("-spirv-dis-path")));
        let paths = [("glslang".to_string(), "/sdk/bin".to_string())];
        let verdict = judge(&bad, &paths, &mut shelf);
        assert!(matches!(verdict, Verdict::Bad(why) if why.contains("line 1: no")));
    }
}
