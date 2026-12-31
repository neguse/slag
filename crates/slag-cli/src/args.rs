//! The options of the command line, which have the names that `slangc` gives them.

use crate::extras::{Ask, Extras};
use crate::foreign;
use crate::names::{Sort, numbers};
use crate::options::{self, Use};
use crate::outputs;
use crate::target::TargetArgs;
use slag::base::{Code, List, Text};
use slag::ir::{Denormal, Lang, Major, Stage};
use slag::{
    CodeTarget, ConformanceRequest, EntryRequest, Language, ModuleRequest, Packing, Request, Target,
};

/// What to do after the program has been compiled.
#[derive(Clone, Debug, PartialEq)]
pub enum Action {
    /// Write the code for all targets.
    Write,
    /// Run `main`, or the entry point after `-entry`, once.
    RunMain,
    /// Run what this file describes.
    RunJob(String),
    /// Only answer the questions.
    Answer,
}

#[derive(Clone, Debug)]
pub struct Args {
    pub request: Request,
    pub action: Action,
    /// The file with a program that `-mono-ir` has written. It stands for all sources, so the request names none.
    pub mono: Option<String>,
    /// Whether the entry points of the request come from `-entry`, and not from a stage or from the name of a file.
    pub names_entries: bool,
    /// One for each target of the request, unless something is run.
    pub targets: Vec<TargetArgs>,
    pub extras: Extras,
    /// What looks like a mistake on the command line, with the numbers of `slangc`.
    pub warnings: Vec<(Code, String)>,
}

/// One option takes back what another one asks for, and `slangc` has no number for it.
pub const TAKEN_BACK: Code = Code::own(901);
/// Options for a program that slag does not call.
const NOT_HEARD: Code = Code::own(902);
/// A command line names no file.
const NOTHING_TO_DO: Code = Code::own(903);

/// Why the command line cannot be followed.
#[derive(Clone, Debug, PartialEq)]
pub enum Bad {
    /// It makes no sense, with the number that `slangc` gives this mistake.
    Wrong(u32, String),
    /// `slangc` knows the option, and `slagc` does not follow it yet.
    Unsupported(String),
    /// `slangc` knows the option, and `slagc` cannot do what it asks for. Behind the words that name it stands the reason.
    Refused(String, String),
}

/// The words that an option can have as its value, with what they mean.
pub fn one_of<T: Copy>(option: &str, value: &str, table: &[(&str, T)]) -> Result<T, Bad> {
    let found = table.iter().find(|(name, _)| *name == value);
    found.map(|(_, meaning)| *meaning).ok_or_else(|| {
        // Nothing at all is one of the words for options that end with their value, such as `-g`.
        let names = table.iter().map(|(name, _)| *name);
        let names: Vec<&str> = names.filter(|name| !name.is_empty()).collect();
        let names = names.join("', '");
        Bad::Wrong(
            62,
            format!("'{option}' cannot be '{value}'; the values are '{names}'"),
        )
    })
}

const DENORMALS: [(&str, Denormal); 3] = [
    ("any", Denormal::Any),
    ("preserve", Denormal::Preserve),
    ("ftz", Denormal::Flush),
];

/// The rules by which fields of some bits share memory.
const PACKINGS: [(&str, Packing); 3] = [
    ("default", Packing::Dense),
    ("msvc", Packing::Msvc),
    ("legacy-msb-first-msvc", Packing::MsvcFromTop),
];
/// The name for the third of them from before they had names. `slangc` warns about it.
pub const OLD_PACKING: &str = "-msvc-style-bitfield-packing";
/// How well `slangc` makes code. slag always does the same, so only the words are checked.
const LEVELS: [(&str, ()); 9] = [
    ("", ()),
    ("0", ()),
    ("none", ()),
    ("1", ()),
    ("default", ()),
    ("2", ()),
    ("high", ()),
    ("3", ()),
    ("maximal", ()),
];

/// The number of the module of an entry point before the file of one was given.
const NO_MODULE: u32 = u32::MAX;

/// The name under which messages speak of the standard input.
pub const INPUT: &str = "<stdin>";

/// Languages that `slangc` hands on to other compilers.
const FOREIGN: [&str; 8] = ["c", "C", "cpp", "c++", "C++", "cxx", "cu", "cuda"];

/// What `-lang` and the ending of a file call the text that `-mono-ir` writes.
const MONO: &str = "mono-ir";

/// Options about sources. A program in the form of `-mono-ir` has all of that behind it.
///
/// To say nothing would let people believe that such an option has changed something.
/// `-entry` is not one of them, because it also says that each entry point gets a code of its own.
const ABOUT_SOURCES: [&str; 24] = [
    "-D...",
    "-I...",
    "-E",
    "-output-preprocessor",
    "-specialize",
    "-conformance",
    "-module-name",
    "-std",
    "-allow-glsl",
    "-Gec",
    "-unscoped-enum",
    "-fhlsl-methods-mutating-by-default",
    "-enable-effect-annotations",
    "-enable-experimental-dynamic-dispatch",
    "-experimental-feature",
    "-zero-initialize",
    "-disable-short-circuit",
    "-default-image-format-unknown",
    "-matrix-layout-row-major",
    "-matrix-layout-column-major",
    "-bitfield-packing-rules",
    OLD_PACKING,
    "-report-dynamic-dispatch-sites",
    "-validate-uniformity",
];

/// Makes the file with a program the only input, when nothing on the command line contradicts that.
fn only_mono(out: &mut Args, file: String, about_sources: &[String]) -> Result<(), Bad> {
    let refused = |what: String, why: &str| Err(Bad::Refused(what, why.into()));
    if let Some(m) = out.request.modules.first() {
        let why = "the file with the mono IR is a whole program, so nothing can be added to it";
        return refused(format!("'{}' together with '{file}'", m.files[0]), why);
    }
    let runs = match out.action {
        Action::RunMain => Some("-run-main"),
        Action::RunJob(_) => Some("-run"),
        Action::Write | Action::Answer => None,
    };
    if let Some(option) = runs {
        let why = "the interpreter takes only sources";
        return refused(format!("'{option}' together with '{file}'"), why);
    }
    if let Some(option) = about_sources.first() {
        let why = "what the sources mean was settled when the file with the mono IR was written; give the option there";
        return refused(format!("'{option}' together with '{file}'"), why);
    }
    out.mono = Some(file);
    Ok(())
}

fn language(name: &str) -> Result<Language, Bad> {
    Ok(match name {
        "slang" => Language::Slang,
        "hlsl" => Language::Hlsl,
        "glsl" => Language::Glsl,
        _ if FOREIGN.contains(&name) => {
            let why = "slag reads slang, hlsl and glsl, and hands no source on to another compiler";
            return Err(Bad::Refused(format!("'-lang {name}'"), why.into()));
        }
        _ => {
            let what =
                format!("there is no language '{name}'; write 'slang', 'hlsl', 'glsl' or '{MONO}'");
            return Err(Bad::Wrong(19, what));
        }
    })
}

fn no_stage(name: &str) -> String {
    let names: Vec<&str> = Stage::ALL.iter().map(|s| s.name()).collect();
    let names = names.join("', '");
    format!("there is no stage '{name}'; the stages are '{names}'")
}

fn language_name(l: Language) -> &'static str {
    match l {
        Language::Slang => "slang",
        Language::Hlsl => "hlsl",
        Language::Glsl => "glsl",
    }
}

/// Gives a stage to the last entry point, or to the one that is not named yet.
///
/// When it has one already, this returns whether it is the same, and what is wrong.
fn set_stage(
    entries: &mut List<EntryRequest>,
    first: &mut Option<Stage>,
    s: Stage,
) -> Option<(bool, String)> {
    let (name, stage) = match entries.last_mut() {
        Some(e) => (e.name.to_string(), &mut e.stage),
        None => ("main".into(), first),
    };
    let old = stage.replace(s)?;
    let (a, b) = (old.name(), s.name());
    let what = match old == s {
        true => format!("the entry point '{name}' gets the stage '{a}' twice; remove one of them"),
        false => format!(
            "the entry point '{name}' gets the stages '{a}' and '{b}'; keep the '-stage' or the '-profile' that is right"
        ),
    };
    Some((old == s, what))
}

/// The language that the name of a file stands for. The ones with the names of stages are GLSL.
fn language_of(path: &str) -> Result<Language, Bad> {
    let ending = path.rsplit_once('.').map_or("", |(_, ending)| ending);
    match ending {
        "slang" | "md" => Ok(Language::Slang),
        "hlsl" | "fx" => Ok(Language::Hlsl),
        "glsl" => Ok(Language::Glsl),
        _ if stage_of_file(path).is_some() => Ok(Language::Glsl),
        "c" | "cpp" | "cu" | "wgsl" => {
            let why = "slag reads slang, hlsl and glsl, and hands no source on to another compiler";
            Err(Bad::Refused(format!("'{path}'"), why.into()))
        }
        _ => {
            let what = format!(
                "the name of '{path}' does not say in which language it is; write '-lang slang' before it"
            );
            Err(Bad::Wrong(12, what))
        }
    }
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
    let (args, tools) = &foreign::left_out(args)?;
    let mut out = Args {
        request: Request {
            // As `slangc` has it, unlike its library.
            major: Major::Column,
            ..Request::default()
        },
        action: Action::Write,
        mono: None,
        names_entries: false,
        targets: Vec::new(),
        extras: Extras::default(),
        warnings: Vec::new(),
    };
    // What stands before the first `-target` holds for all of them.
    let mut common = TargetArgs::default();
    let mut paths: Vec<String> = Vec::new();
    let mut only_layout = false;
    let mut only_tokens = false;
    let mut packing: Option<Packing> = None;
    let mut old_packing = false;
    // Every file that is not Slang is a module of its own. All Slang files together are one.
    let mut slang: Option<usize> = None;
    let mut current: Option<Language> = None;
    let mut is_mono = false;
    let mut mono: Option<String> = None;
    // The options that make no sense for a program without sources.
    let mut about_sources: Vec<String> = Vec::new();
    let mut all_glsl = false;
    // The module of the file before an `-entry`.
    let mut unit: Option<usize> = None;
    // The stage before the first `-entry`.
    let mut stage = None;
    // The functions that get two stages. What is wrong with all of the options together is said before it.
    let mut two_stages: Vec<(bool, String)> = Vec::new();
    let mut entries: List<EntryRequest> = List::new();
    let mut module_name = Text::new();
    // Behind `--` everything is a file.
    let mut are_files = false;
    let mut reads_input = false;
    let mut it = args.iter().peekable();
    while let Some(a) = it.next() {
        let mut value = || {
            it.next()
                .cloned()
                .ok_or(Bad::Wrong(100001, format!("'{a}' needs a value")))
        };
        if !are_files && a.starts_with('-') {
            if out.extras.follow(a, &mut value)? {
                continue;
            }
            let Some(option) = options::find(a) else {
                let what = format!("there is no option '{a}'; '-h' prints all of them");
                return Err(Bad::Wrong(17, what));
            };
            match option.usage {
                Use::Followed => {
                    let about = option.names.iter().any(|n| ABOUT_SOURCES.contains(n));
                    about_sources.extend(about.then(|| a.clone()));
                }
                Use::Idle(_) => {
                    if let Some(level) = a.strip_prefix("-O") {
                        one_of("-O", level, &LEVELS)?;
                    }
                    for _ in 0..option.count() {
                        value()?;
                    }
                    continue;
                }
                Use::Refused(why) => {
                    return Err(Bad::Refused(format!("'{a}'"), why.into()));
                }
            }
        }
        // It also says something about the source, which all targets have in common.
        out.request.dialect.named_blocks |= !are_files && a == "-no-mangle";
        let target = out.targets.last_mut().unwrap_or(&mut common);
        if !are_files && target.follow(a, &mut value)? {
            continue;
        }
        let option = if are_files { "" } else { a.as_str() };
        match option {
            "--" => are_files = true,
            "-h" | "-help" | "--help" => {
                let group = it.next_if(|a| !a.starts_with('-')).cloned();
                out.extras.asks.push(Ask::Help(group));
                out.action = Action::Answer;
                return Ok(out);
            }
            "-module-name" => module_name = word(&value()?),
            "-target" => {
                let t = common.with_name(&value()?)?;
                // The same name again goes on with the target that it has just started.
                if !out.targets.last().is_some_and(|l| l.is_like(&t)) {
                    out.targets.push(t);
                }
            }
            "-ignore-capabilities" => out.request.ignore_capabilities = true,
            "-disable-short-circuit" => out.request.evaluate_both = true,
            "-default-image-format-unknown" => out.request.leave_formats_open = true,
            "-restrictive-capability-check" => out.request.restrict_capabilities = true,
            "-denorm-mode-fp16" => {
                out.request.denormals.f16 = one_of(a, &value()?, &DENORMALS)?;
            }
            "-denorm-mode-fp32" => {
                out.request.denormals.f32 = one_of(a, &value()?, &DENORMALS)?;
            }
            "-denorm-mode-fp64" => {
                out.request.denormals.f64 = one_of(a, &value()?, &DENORMALS)?;
            }
            "-report-checkpoint-intermediates" => out.request.reports_kept = true,
            "-validate-uniformity" => out.request.checks_uniformity = true,
            "-disable-non-essential-validations" => out.request.warnings.essential_only = true,
            "-experimental-feature" => out.request.experimental = true,
            "-Gec" => out.request.dialect.mutable_parameters = true,
            "-unscoped-enum" => out.request.dialect.unscoped_enums = true,
            "-fhlsl-methods-mutating-by-default" => out.request.dialect.mutating_methods = true,
            "-enable-effect-annotations" => out.request.dialect.annotations = true,
            "-enable-experimental-dynamic-dispatch" => out.request.dialect.free_dyn = true,
            "-zero-initialize" => out.request.dialect.zeroed_variables = true,
            "-no-codegen" | "-skip-codegen" => only_layout = true,
            "-E" | "-output-preprocessor" => only_tokens = true,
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
                let s = Stage::from_name(&name).ok_or_else(|| Bad::Wrong(15, no_stage(&name)))?;
                two_stages.extend(set_stage(&mut entries, &mut stage, s));
            }
            "-profile" => {
                let name = value()?;
                let target = out.targets.last_mut().unwrap_or(&mut common);
                if let Some(s) = target.set_profile(&name)? {
                    two_stages.extend(set_stage(&mut entries, &mut stage, s));
                }
            }
            "-o" => {
                let path = value()?;
                let why = match path.rsplit_once('.').map(|(_, ending)| ending) {
                    _ if is_module(&path) => Some(options::NO_MODULES),
                    Some("zip" | "dir") => Some(options::NO_ARCHIVES),
                    _ => None,
                };
                if let Some(why) = why {
                    return Err(Bad::Refused(format!("'-o {path}'"), why.into()));
                }
                paths.push(path);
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
            "-lang" => {
                let name = value()?;
                is_mono = name == MONO;
                current = match is_mono {
                    true => None,
                    false => Some(language(&name)?),
                };
            }
            "-std" => {
                let name = value()?;
                out.request.version = version(&name).ok_or(Bad::Wrong(
                    15207,
                    format!(
                        "there is no language version '{name}'; write '2026', '2025', or '2018' for code from before the language had versions"
                    ),
                ))?;
            }
            "-allow-glsl" => all_glsl = true,
            "-I" => out.request.search.push(word(&value()?)),
            "-D" => define(&mut out.request, &value()?),
            "-matrix-layout-row-major" => out.request.major = Major::Row,
            "-matrix-layout-column-major" => out.request.major = Major::Column,
            "-bitfield-packing-rules" => packing = Some(one_of(a, &value()?, &PACKINGS)?),
            OLD_PACKING => old_packing = true,
            "-warnings-as-errors" => {
                let which = value()?;
                match which.as_str() {
                    "all" => out.request.warnings.all_are_errors = true,
                    list => {
                        let list = numbers(a, list, Sort::Warning)?;
                        out.request.warnings.errors.extend(list);
                    }
                }
            }
            "-warnings-disable" => out
                .request
                .warnings
                .hide(numbers(a, &value()?, Sort::Warning)?),
            "-notes-disable" => out
                .request
                .warnings
                .hide(numbers(a, &value()?, Sort::Note)?),
            // The other two groups have no warning that is off without them.
            "-Wall" | "-Wextra" => {}
            "-Wpedantic" => out.request.warnings.pedantic = true,
            "-run-main" => out.action = Action::RunMain,
            "-run" => out.action = Action::RunJob(value()?),
            _ if option.starts_with("-D") => define(&mut out.request, &a[2..]),
            _ if option.starts_with("-I") => out.request.search.push(word(&a[2..])),
            _ if option.starts_with("-Wno-") => {
                out.request
                    .warnings
                    .hide(numbers("-Wno-", &a[5..], Sort::Warning)?)
            }
            // Nothing behind the letter turns nothing on.
            "-W" => {}
            _ if option.starts_with("-W") => {
                out.request
                    .warnings
                    .show(numbers("-W", &a[2..], Sort::Warning)?)
            }
            _ if option.starts_with('-') => {
                return Err(Bad::Unsupported(format!("the option '{a}'")));
            }
            _ => {
                let mut file = a.as_str();
                if is_module(file) {
                    return Err(Bad::Refused(
                        format!("'{file}'"),
                        options::NO_MODULES.into(),
                    ));
                }
                if file == "-" {
                    if current.is_none() && !is_mono {
                        let what = "nothing says which language the standard input has; write '-lang slang' before it";
                        return Err(Bad::Wrong(12, what.into()));
                    }
                    if std::mem::replace(&mut reads_input, true) {
                        let what =
                            "the standard input can only be read once; remove the second '-'";
                        return Err(Bad::Wrong(108, what.into()));
                    }
                    file = INPUT;
                }
                let ending = file.rsplit_once('.').map(|(_, ending)| ending);
                if is_mono || current.is_none() && ending == Some(MONO) {
                    if let Some(first) = mono.replace(file.into()) {
                        let why = "each file with the mono IR is a whole program";
                        let what = format!("'{file}' together with '{first}'");
                        return Err(Bad::Refused(what, why.into()));
                    }
                    continue;
                }
                let is_slang = match current {
                    Some(l) => l == Language::Slang,
                    None => language_of(file)? == Language::Slang,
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
    if let Some(bad) = out.extras.conflict() {
        return Err(bad);
    }
    if let Some(file) = mono {
        only_mono(&mut out, file, &about_sources)?;
    }
    if out.request.modules.is_empty() && out.mono.is_none() {
        // For `slangc` this is no mistake, so a script whose list of files is empty goes on.
        if out.extras.asks.is_empty() {
            let what = "there is no input file, so nothing is compiled";
            out.warnings.push((NOTHING_TO_DO, what.into()));
        }
        out.action = Action::Answer;
        return Ok(out);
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
    } else {
        let (same, other): (Vec<_>, _) = two_stages.into_iter().partition(|(is_same, _)| *is_same);
        if let Some((_, what)) = other.into_iter().next() {
            return Err(Bad::Wrong(31, what));
        }
        let same = same.into_iter().map(|(_, what)| (Code::upstream(30), what));
        out.warnings.extend(same);
    }
    if let Some(m) = slang {
        out.request.modules[m].name = module_name;
    }
    let is_alone = out.request.modules.len() <= 1;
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
    out.names_entries = !entries.is_empty();
    let first = named.first().copied().flatten();
    if stage.or(first.filter(|_| is_alone)).is_some() && entries.is_empty() {
        entries.push(EntryRequest {
            module: 0,
            name: word("main"),
            stage,
            arguments: List::new(),
        });
    }
    for e in entries.iter_mut() {
        let named = named.get(e.module as usize).copied().flatten();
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
            out.warnings.push((Code::upstream(32), what));
        }
    }
    if all_glsl {
        let what = "'-allow-glsl' makes every file a GLSL file and will go; write '-lang glsl' before the files that are";
        out.warnings.push((Code::upstream(117), what.into()));
        for m in out.request.modules.iter_mut() {
            if let Some(l) = m.language.filter(|l| *l != Language::Glsl) {
                let what = format!("'-allow-glsl' overrides '-lang {}'", language_name(l));
                out.warnings.push((Code::upstream(129), what));
            }
            m.language = Some(Language::Glsl);
        }
    }
    let has_targets = !out.targets.is_empty();
    outputs::assign(&mut out.targets, &common, paths)?;
    // The same function again goes on with the one before it, as for `slangc`. With a file for each, somebody wants it twice.
    if out.targets.iter().all(|t| t.outputs.len() < 2) {
        entries.dedup();
    }
    let runs = matches!(out.action, Action::RunMain | Action::RunJob(_));
    outputs::check_targets(&out.targets, &common, runs, &mut out.warnings)?;
    if has_targets || out.action == Action::Write {
        for t in &out.targets {
            outputs::check_files(t, &entries)?;
        }
    }
    if let Some((t, why)) = out
        .targets
        .iter()
        .find_map(|t| Some((t, t.refused.clone()?)))
    {
        return Err(Bad::Refused(format!("the target '{}'", t.name), why));
    }
    if out.action == Action::Write {
        for t in &mut out.targets {
            t.check_debug(&mut out.warnings)?;
            // One file for several entry points holds all of them.
            // Without a file they follow each other, and nobody can tell where one module of SPIR-V ends and the next begins.
            let is_one = match t.outputs.len() {
                0 => t.lang == Some(Lang::Spirv),
                n => n == 1,
            };
            let separate = !entries.is_empty() && !(entries.len() > 1 && is_one);
            for tool in tools {
                if let Some(what) = foreign::missed(tool, t.lang)
                    && !out.warnings.iter().any(|w| w.1 == what)
                {
                    out.warnings.push((NOT_HEARD, what));
                }
            }
            let mut target = t.target(separate);
            target.only_layout = only_layout;
            target.tells_mono = out.extras.mono.is_some();
            if let Some(d) = target.conflict() {
                return Err(Bad::Wrong(46, format!("{}; {}", d.message, d.help[0])));
            }
            out.request.targets.push(Target::Code(target));
        }
    }
    if only_tokens && out.action == Action::Write {
        // As `slangc` does, whatever the targets and files are.
        out.request.targets = List::from([Target::Preprocessed]);
        out.targets = vec![TargetArgs::default()];
    }
    if matches!(out.action, Action::RunMain | Action::RunJob(_)) {
        // A target on the command line is the one for which the program runs.
        let t = out.targets.iter().find(|t| t.lang.is_some());
        out.request.targets = List::from([Target::Interpreter(match t {
            Some(t) => t.target(false),
            None => CodeTarget::interpreter(common.raw_rules()),
        })]);
    }
    if out.extras.mono.is_some() && !out.request.targets.iter().any(is_code) {
        let what = "'-mono-ir' writes the program as one target gets it, but nothing says which; add a '-target'";
        return Err(Bad::Wrong(52009, what.into()));
    }
    if out.extras.mono.is_some() && out.request.targets.len() > 1 {
        let what = "'-mono-ir' writes the program as one target gets it, but there are several; keep one '-target'";
        return Err(Bad::Wrong(52009, what.into()));
    }
    out.request.entries = entries;
    Ok(out)
}

fn is_code(target: &Target) -> bool {
    matches!(target, Target::Code(_))
}

/// Whether the name of a file stands for a module that `slangc` has already read.
fn is_module(path: &str) -> bool {
    path.ends_with(".slang-module") || path.ends_with(".slang-lib")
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
    fn options_about_sources_do_not_go_with_a_program_from_a_file() {
        for name in ABOUT_SOURCES {
            let all = options::GROUPS.iter().flat_map(|g| g.options);
            let all: Vec<_> = all.filter(|o| o.names.contains(&name)).collect();
            assert_eq!(all.len(), 1, "{name}");
            let values = vec!["compute"; all[0].count()].join(" ");
            let name = name.trim_end_matches("...");
            let line = format!("a.mono-ir -target metal {name} {values}");
            let r = parse(&line);
            // Some look at their value before.
            let is_refused = matches!(r, Err(Bad::Refused(..) | Bad::Wrong(..)));
            assert!(is_refused, "{line}: {r:?}");
        }
        let a = parse("a.mono-ir -target metal -entry main -stage compute").unwrap();
        assert_eq!((a.request.entries.len(), a.request.modules.len()), (1, 0));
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
    fn the_same_entry_again_is_one_entry() {
        let twice = "a.slang -entry m -stage compute -entry m -stage compute -target spirv";
        let count = |args: &str| parse(args).unwrap().request.entries.len();
        assert_eq!(count(twice), 1);
        assert_eq!(count(&format!("{twice} -o a.spv")), 1);
        assert_eq!(count(&format!("{twice} -o a.spv -o b.spv")), 2);
        assert_eq!(
            count("a.slang -entry m -specialize A -entry m -specialize B -target spirv"),
            2
        );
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
        assert_eq!(
            stages("-stage vertex a.frag"),
            (vec![(0, vert)], vec![Code::upstream(32)])
        );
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
        assert_eq!(warnings, [117, 129].map(Code::upstream));
    }

    #[test]
    fn options_without_an_effect_take_their_values_with_them() {
        let a = parse("-O3 -llvm-cpu x86 -help-style text a.slang -archive-type zip").unwrap();
        assert_eq!(a.request.modules.len(), 1);
        assert_eq!(a.request.modules[0].files, List::from([word("a.slang")]));
    }

    #[test]
    fn two_dashes_end_the_options() {
        let a = parse("-lang slang -- -a.slang -").unwrap();
        let files = &a.request.modules[0].files;
        assert_eq!(*files, List::from([word("-a.slang"), word(INPUT)]));
        assert!(matches!(parse("-- -"), Err(Bad::Wrong(12, _))));
        assert!(matches!(parse("a.slang -"), Err(Bad::Wrong(17, _))));
    }

    #[test]
    fn questions_need_no_file() {
        let a = parse("-v").unwrap();
        assert_eq!(
            (a.action, a.extras.asks),
            (Action::Answer, vec![Ask::Version])
        );
        let a = parse("a.slang -v").unwrap();
        assert_eq!(a.action, Action::Write);
    }

    #[test]
    fn options_that_are_not_followed_are_refused() {
        assert!(matches!(
            parse("a.slang -trace-coverage"),
            Err(Bad::Refused(..))
        ));
        assert!(matches!(parse("a.slang -bogus"), Err(Bad::Wrong(17, _))));
        assert!(matches!(parse("a.slang -O9"), Err(Bad::Wrong(62, _))));
        assert!(matches!(
            parse("a.slang -stage"),
            Err(Bad::Wrong(100001, _))
        ));
    }
}
