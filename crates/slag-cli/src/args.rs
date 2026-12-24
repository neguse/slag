//! The options of the command line, which have the names that `slangc` gives them.

use crate::foreign;
use crate::names::numbers;
use crate::target::{TargetArgs, form_of};
use slag::base::{List, Text};
use slag::ir::{Major, Stage};
use slag::{ConformanceRequest, EntryRequest, Language, ModuleRequest, Packing, Request, Target};

/// What to do after the program has been compiled.
#[derive(Clone, Debug, PartialEq)]
pub enum Action {
    /// Write the code for all targets.
    Write,
    /// Run `main`, or the entry point after `-entry`, once.
    RunMain,
    /// Run what this file describes.
    RunJob(String),
}

#[derive(Clone, Debug)]
pub struct Args {
    pub request: Request,
    pub action: Action,
    /// Print messages for programs instead of for people.
    pub rows: bool,
    /// One for each target of the request, unless something is run.
    pub targets: Vec<TargetArgs>,
    /// Where to write what the host can ask about the program.
    pub reflection: Option<String>,
    /// What looks like a mistake on the command line, with the numbers of `slangc`.
    pub warnings: Vec<(u32, String)>,
}

/// Why the command line cannot be followed.
#[derive(Clone, Debug, PartialEq)]
pub enum Bad {
    /// It makes no sense, with the number that `slangc` gives this mistake.
    Wrong(u32, String),
    /// `slangc` knows the option, and `slagc` does not follow it yet.
    Unsupported(String),
}

/// The rules by which fields of some bits share memory.
const PACKINGS: [(&str, Packing); 3] = [
    ("default", Packing::Dense),
    ("msvc", Packing::Msvc),
    ("legacy-msb-first-msvc", Packing::MsvcFromTop),
];
/// The name for the third of them from before they had names. `slangc` warns about it.
pub const OLD_PACKING: &str = "-msvc-style-bitfield-packing";
/// Options that change nothing about what is correct, each with the number of its values.
const IGNORED: &[(&str, usize)] = &[
    ("-O", 0),
    ("-gnone", 0),
    ("-O0", 0),
    ("-O1", 0),
    ("-O2", 0),
    ("-O3", 0),
    ("-validate-ir", 0),
    ("-validate-ir-detailed", 0),
    ("-emit-spirv-directly", 0),
    ("-enable-experimental-passes", 0),
    ("-disable-non-essential-validations", 0),
    ("-no-mangle", 0),
    ("-diagnostic-color", 1),
    ("-report-downstream-time", 0),
    ("-minimum-slang-optimization", 0),
    ("-loop-inversion", 0),
    ("-skip-spirv-validation", 0),
];

/// The number of the module of an entry point before the file of one was given.
const NO_MODULE: u32 = u32::MAX;

/// Asks for messages that programs read.
pub const ROWS: &str = "-enable-machine-readable-diagnostics";

fn language(name: &str) -> Option<Language> {
    Some(match name {
        "slang" => Language::Slang,
        "hlsl" => Language::Hlsl,
        "glsl" => Language::Glsl,
        _ => return None,
    })
}

fn language_name(l: Language) -> &'static str {
    match l {
        Language::Slang => "slang",
        Language::Hlsl => "hlsl",
        Language::Glsl => "glsl",
    }
}

/// Gives a stage to the last entry point, or to the one that is not named yet. Returns what is wrong when it has another one.
fn set_stage(
    entries: &mut List<EntryRequest>,
    first: &mut Option<Stage>,
    s: Stage,
) -> Option<String> {
    let (name, stage) = match entries.last_mut() {
        Some(e) => (e.name.to_string(), &mut e.stage),
        None => ("main".into(), first),
    };
    let old = *stage.get_or_insert(s);
    (old != s).then(|| {
        let (a, b) = (old.name(), s.name());
        format!("the entry point '{name}' gets the stages '{a}' and '{b}'; keep the '-stage' or the '-profile' that is right")
    })
}

/// The stage that the name of a GLSL file stands for.
fn stage_of_file(path: &str) -> Option<Stage> {
    let (_, ending) = path.rsplit_once('.')?;
    Some(match ending {
        "vert" => Stage::Vertex,
        "frag" => Stage::Fragment,
        "geom" => Stage::Geometry,
        "tesc" => Stage::Hull,
        "tese" => Stage::Domain,
        "comp" => Stage::Compute,
        "mesh" => Stage::Mesh,
        "task" => Stage::Amplification,
        "rgen" => Stage::RayGeneration,
        "rint" => Stage::Intersection,
        "rahit" => Stage::AnyHit,
        "rchit" => Stage::ClosestHit,
        "rmiss" => Stage::Miss,
        "rcall" => Stage::Callable,
        _ => return None,
    })
}

/// The version that `-std` names, by number or by the letters that `slangc` also takes.
fn version(name: &str) -> Option<u32> {
    Some(match name {
        "default" | "legacy" | "2018" => 2018,
        "2025" => 2025,
        "2026" | "202b" => 2026,
        "2027" | "202c" => 2027,
        "latest" => 2026,
        _ => return None,
    })
}

fn word(items: &str) -> Text {
    Text::from(items)
}

/// Reads `Type:Interface=number`. The names can have `::` in them.
fn conformance(text: &str) -> Option<ConformanceRequest> {
    let (names, number) = match text.split_once('=') {
        Some((names, n)) => (names, Some(n.trim().parse().ok()?)),
        None => (text, None),
    };
    let is_single =
        |&(i, _): &(usize, &str)| !names[..i].ends_with(':') && !names[i + 1..].starts_with(':');
    let (at, _) = names.match_indices(':').find(is_single)?;
    Some(ConformanceRequest {
        module: 0,
        ty: word(names[..at].trim()),
        interface: word(names[at + 1..].trim()),
        number,
    })
}

pub fn parse(args: &[String]) -> Result<Args, Bad> {
    let args = &foreign::left_out(args)?;
    let mut out = Args {
        request: Request {
            // As `slangc` has it, unlike its library.
            major: Major::Column,
            ..Request::default()
        },
        action: Action::Write,
        rows: false,
        targets: Vec::new(),
        reflection: None,
        warnings: Vec::new(),
    };
    // What stands before the first `-target` holds for all of them.
    let mut common = TargetArgs::default();
    let mut only_layout = false;
    let mut packing: Option<Packing> = None;
    let mut old_packing = false;
    // Every file that is not Slang is a module of its own. All Slang files together are one.
    let mut slang: Option<usize> = None;
    let mut current: Option<Language> = None;
    let mut all_glsl = false;
    // The module of the file before an `-entry`.
    let mut unit: Option<usize> = None;
    // The stage before the first `-entry`.
    let mut stage = None;
    // The first function that gets two stages. What is wrong with all of the options together is said before it.
    let mut two_stages = None;
    let mut entries: List<EntryRequest> = List::new();
    let mut it = args.iter().peekable();
    while let Some(a) = it.next() {
        let mut value = || {
            it.next()
                .cloned()
                .ok_or(Bad::Wrong(100001, format!("'{a}' needs a value")))
        };
        if let Some(&(_, n)) = IGNORED.iter().find(|(name, _)| name == a) {
            for _ in 0..n {
                value()?;
            }
            continue;
        }
        if out
            .targets
            .last_mut()
            .unwrap_or(&mut common)
            .follow(a, &mut value)?
        {
            continue;
        }
        match a.as_str() {
            "-target" => out.targets.push(common.with_name(&value()?)?),
            "-ignore-capabilities" => out.request.ignore_capabilities = true,
            "-disable-short-circuit" => out.request.evaluate_both = true,
            "-restrictive-capability-check" => out.request.restrict_capabilities = true,
            "-experimental-feature" => out.request.experimental = true,
            "-no-codegen" => only_layout = true,
            "-entry" => entries.push(EntryRequest {
                module: unit.map_or(NO_MODULE, |m| m as u32),
                name: word(&value()?),
                stage,
                arguments: List::new(),
            }),
            "-specialize" => {
                let mut names = List::from([word(&value()?)]);
                while it.peek().is_some_and(|a| *a == ",") {
                    it.next();
                    names.push(word(&it.next().cloned().unwrap_or_default()));
                }
                let last = entries.last_mut().ok_or(Bad::Wrong(
                    38025,
                    format!(
                        "'-specialize {}' stands before the '-entry' to which it belongs",
                        names[0]
                    ),
                ))?;
                last.arguments.append(&mut names);
            }
            "-stage" => {
                let name = value()?;
                let s = Stage::from_name(&name)
                    .ok_or(Bad::Wrong(15, format!("there is no stage '{name}'")))?;
                let conflict = set_stage(&mut entries, &mut stage, s);
                two_stages = two_stages.or(conflict);
            }
            "-profile" => {
                let name = value()?;
                let target = out.targets.last_mut().unwrap_or(&mut common);
                if let Some(s) = target.set_profile(&name)? {
                    let conflict = set_stage(&mut entries, &mut stage, s);
                    two_stages = two_stages.or(conflict);
                }
            }
            "-o" => {
                let target = out.targets.last_mut().unwrap_or(&mut common);
                target.outputs.push(value()?);
            }
            "-conformance" => {
                // Scripts for `slangc` also pass quotes on, which it takes away.
                let text = value()?;
                let inner = text.strip_prefix('"').and_then(|t| t.strip_suffix('"'));
                let found = conformance(inner.unwrap_or(&text)).ok_or(Bad::Wrong(
                    71,
                    format!(
                        "'{text}' is not of the form 'Type:Interface' or 'Type:Interface=number'"
                    ),
                ))?;
                out.request.conformances.push(found);
            }
            "-report-dynamic-dispatch-sites" => out.request.report_sites = true,
            "-reflection-json" => out.reflection = Some(value()?),
            "-lang" => {
                let name = value()?;
                current = Some(
                    language(&name).ok_or(Bad::Unsupported(format!("the language '{name}'")))?,
                );
            }
            "-std" => {
                let name = value()?;
                out.request.version = version(&name).ok_or(Bad::Wrong(
                    17,
                    format!("there is no language version '{name}'"),
                ))?;
            }
            "-allow-glsl" => all_glsl = true,
            "-I" => out.request.search.push(word(&value()?)),
            "-D" => define(&mut out.request, &value()?),
            "-matrix-layout-row-major" => out.request.major = Major::Row,
            "-matrix-layout-column-major" => out.request.major = Major::Column,
            "-bitfield-packing-rules" => {
                let name = value()?;
                let named = PACKINGS.iter().find(|(n, _)| *n == name);
                packing = Some(named.map(|(_, p)| *p).ok_or_else(|| {
                    let names = PACKINGS.map(|(n, _)| n).join("', '");
                    Bad::Wrong(
                        62,
                        format!("there are no rules '{name}' for '{a}'; write '{names}'"),
                    )
                })?);
            }
            OLD_PACKING => old_packing = true,
            ROWS => out.rows = true,
            "-warnings-as-errors" => {
                let which = value()?;
                match which.as_str() {
                    "all" => out.request.warnings.all_are_errors = true,
                    list => out.request.warnings.errors.extend(numbers(list)),
                }
            }
            "-warnings-disable" => out.request.warnings.hidden.extend(numbers(&value()?)),
            "-run-main" => out.action = Action::RunMain,
            "-run" => out.action = Action::RunJob(value()?),
            _ if a.starts_with("-D") => define(&mut out.request, &a[2..]),
            _ if a.starts_with("-I") => out.request.search.push(word(&a[2..])),
            _ if a.starts_with("-Wno-") => out.request.warnings.hidden.extend(numbers(&a[5..])),
            _ if a.starts_with('-') && a.len() > 1 => {
                return Err(Bad::Unsupported(format!("the option '{a}'")));
            }
            file => {
                let is_slang = match current {
                    Some(l) => l == Language::Slang,
                    None => {
                        file.ends_with(".slang") || file.ends_with(".md") || !file.contains('.')
                    }
                };
                match slang.filter(|_| is_slang) {
                    Some(m) => {
                        unit = Some(m);
                        out.request.modules[m].files.push(word(file));
                    }
                    None => {
                        unit = Some(out.request.modules.len());
                        if is_slang {
                            slang = Some(out.request.modules.len());
                        }
                        out.request.modules.push(ModuleRequest {
                            name: Text::new(),
                            files: List::from([word(file)]),
                            language: current,
                            arguments: List::new(),
                        });
                    }
                }
            }
        }
    }
    if out.request.modules.is_empty() {
        return Err(Bad::Wrong(5, "there is no input file".into()));
    }
    out.request.packing = match (packing, old_packing) {
        (Some(_), true) => {
            let what = format!(
                "'{OLD_PACKING}' and '-bitfield-packing-rules' say different things; remove the first one"
            );
            return Err(Bad::Wrong(135, what));
        }
        (None, true) => Packing::MsvcFromTop,
        (named, false) => named.unwrap_or_default(),
    };
    if out.action == Action::RunMain {
        // Whatever the function is marked as, it runs once and without neighbours.
        stage = Some(Stage::Compute);
        // Its parameters come from the command line.
        out.request.warnings.hidden.push(38040);
    } else if stage.is_some() && entries.len() > 1 {
        let what = "a stage stands before several '-entry'; write '-stage' behind each of them";
        return Err(Bad::Wrong(34, what.into()));
    } else if stage.is_some() && entries.is_empty() && out.request.modules.len() > 1 {
        let what = "a stage is given, but no '-entry' says which function has it";
        return Err(Bad::Wrong(33, what.into()));
    } else if let Some(what) = two_stages {
        return Err(Bad::Wrong(31, what));
    }
    let is_alone = out.request.modules.len() == 1;
    for e in entries.iter_mut() {
        if is_alone {
            e.module = 0;
        } else if e.module == NO_MODULE {
            let what = "an '-entry' stands before all of several files; write it behind the one with the function";
            return Err(Bad::Wrong(20, what.into()));
        }
    }
    // The name of a file says nothing once another language than the one that has such names is given.
    let named: Vec<Option<Stage>> = out
        .request
        .modules
        .iter()
        .map(|m| match m.language {
            None | Some(Language::Glsl) => stage_of_file(&m.files[0]),
            _ => None,
        })
        .collect();
    if stage.or(named[0].filter(|_| is_alone)).is_some() && entries.is_empty() {
        entries.push(EntryRequest {
            module: 0,
            name: word("main"),
            stage,
            arguments: List::new(),
        });
    }
    for e in entries.iter_mut() {
        let named = named[e.module as usize];
        e.stage = e.stage.or(stage).or(named);
        if let (Some(a), Some(b)) = (e.stage, named)
            && a != b
            && out.action != Action::RunMain
        {
            let what = format!(
                "'{}' gets the stage '{}', but the name of the file stands for '{}'",
                e.name,
                a.name(),
                b.name()
            );
            out.warnings.push((32, what));
        }
    }
    if all_glsl {
        let what = "'-allow-glsl' makes every file a GLSL file and will go; write '-lang glsl' before the files that are";
        out.warnings.push((117, what.into()));
        for m in out.request.modules.iter_mut() {
            if let Some(l) = m.language.filter(|l| *l != Language::Glsl) {
                let what = format!("'-allow-glsl' overrides '-lang {}'", language_name(l));
                out.warnings.push((129, what));
            }
            m.language = Some(Language::Glsl);
        }
    }
    if out.targets.is_empty() {
        // The names of the files say what they are.
        for path in common.outputs.clone() {
            let ending = path.rsplit('.').next().unwrap_or("");
            let name = form_of(ending).map_or(ending, |_| ending);
            let mut t = common.with_name(name)?;
            t.outputs = vec![path];
            out.targets.push(t);
        }
    }
    if out.action == Action::Write {
        for t in &out.targets {
            // One file for several entry points holds all of them.
            let separate = !entries.is_empty() && !(entries.len() > 1 && t.outputs.len() == 1);
            let mut target = t.target(separate);
            target.only_layout = only_layout;
            if let Some(d) = target.conflict() {
                return Err(Bad::Wrong(46, format!("{}; {}", d.message, d.help[0])));
            }
            out.request.targets.push(Target::Code(target));
        }
    }
    if matches!(out.action, Action::RunMain | Action::RunJob(_)) {
        out.request.targets = List::from([Target::Interpreter(common.raw_rules())]);
    }
    out.request.entries = entries;
    Ok(out)
}

fn define(r: &mut Request, text: &str) {
    let (name, value) = text.split_once('=').unwrap_or((text, ""));
    r.defines.push((word(name), word(value)));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(line: &str) -> Result<Args, Bad> {
        let args: Vec<String> = line.split_whitespace().map(String::from).collect();
        super::parse(&args)
    }

    #[test]
    fn slang_files_are_one_module_and_others_are_alone() {
        let a = parse("a.slang b.hlsl c.slang").unwrap();
        let files: Vec<usize> = a.request.modules.iter().map(|m| m.files.len()).collect();
        assert_eq!(files, [2, 1]);
    }

    #[test]
    fn a_stage_belongs_to_the_entry_before_it() {
        let a = parse("a.slang -entry v -stage vertex -entry f -stage fragment").unwrap();
        let stages: Vec<_> = a.request.entries.iter().map(|e| e.stage).collect();
        assert_eq!(stages, [Some(Stage::Vertex), Some(Stage::Fragment)]);
        assert!(matches!(
            parse("a.slang -stage vertex -entry v -entry f"),
            Err(Bad::Wrong(34, _))
        ));
    }

    #[test]
    fn an_entry_has_one_stage() {
        for args in [
            "a.slang -entry m -stage compute -stage vertex",
            "a.slang -profile cs_6_5 -entry m -stage vertex",
            "a.slang -entry m -stage vertex -profile cs_6_5",
            "a.slang -stage compute -stage vertex",
        ] {
            assert!(matches!(parse(args), Err(Bad::Wrong(31, _))), "{args}");
        }
        parse("a.slang -profile cs_6_5 -entry m -stage compute").unwrap();
    }

    #[test]
    fn a_stage_without_an_entry_belongs_to_main() {
        for args in ["a.hlsl -stage fragment", "a.hlsl -profile ps_6_0"] {
            let a = parse(args).unwrap();
            let entries = a.request.entries.iter();
            let entries: Vec<_> = entries.map(|e| (e.name.to_string(), e.stage)).collect();
            assert_eq!(entries, [("main".to_string(), Some(Stage::Fragment))]);
        }
        assert!(matches!(
            parse("a.hlsl b.hlsl -stage fragment"),
            Err(Bad::Wrong(33, _))
        ));
    }

    #[test]
    fn the_name_of_a_glsl_file_gives_the_stage() {
        let stages = |args| {
            let a = parse(args).unwrap();
            let entries = a.request.entries.iter();
            let stages: Vec<_> = entries.map(|e| (e.module, e.stage)).collect();
            let warnings: Vec<_> = a.warnings.iter().map(|(n, _)| *n).collect();
            (stages, warnings)
        };
        let (frag, vert) = (Some(Stage::Fragment), Some(Stage::Vertex));
        assert_eq!(stages("a.frag"), (vec![(0, frag)], vec![]));
        assert_eq!(stages("a.frag -entry main"), (vec![(0, frag)], vec![]));
        assert_eq!(stages("-stage vertex a.frag"), (vec![(0, vert)], vec![32]));
        assert_eq!(stages("-lang hlsl a.frag -entry f").0, [(0, None)]);
        assert_eq!(stages("a.glsl"), (vec![], vec![]));
        assert_eq!(
            stages("a.vert -entry main b.frag -entry main"),
            (vec![(0, vert), (1, frag)], vec![])
        );
        assert!(matches!(
            parse("-entry main a.vert b.frag"),
            Err(Bad::Wrong(20, _))
        ));
    }

    #[test]
    fn the_old_option_for_glsl_holds_for_all_files() {
        let a = parse("a.slang -lang hlsl b.hlsl -allow-glsl").unwrap();
        assert!(
            a.request
                .modules
                .iter()
                .all(|m| m.language == Some(Language::Glsl))
        );
        let warnings: Vec<_> = a.warnings.iter().map(|(n, _)| *n).collect();
        assert_eq!(warnings, [117, 129]);
    }

    #[test]
    fn options_that_are_not_followed_are_refused() {
        assert!(matches!(
            parse("a.slang -obfuscate"),
            Err(Bad::Unsupported(_))
        ));
        assert!(matches!(
            parse("a.slang -stage"),
            Err(Bad::Wrong(100001, _))
        ));
    }
}
