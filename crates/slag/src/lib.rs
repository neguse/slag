//! Compiles Slang.
//!
//! A [`Session`] keeps the sources that the host gives and what has been found out about them.
//! [`Session::compile`] answers a [`Request`]. It never calls the host: when a source is missing it says which one, and the host calls again.
//!
//! ```
//! use slag::ir::{Lang, Platform};
//! use slag::{CodeTarget, ModuleRequest, Request, Session, Status, Target};
//!
//! let mut session = Session::new();
//! session.provide(
//!     "scale.slang",
//!     "",
//!     r#"
//!         import settings;
//!         RWStructuredBuffer<float> values;
//!
//!         [shader("compute")]
//!         [numthreads(4, 1, 1)]
//!         void main_cs(uint3 id : SV_DispatchThreadID)
//!         {
//!             values[id.x] *= SCALE;
//!         }
//!     "#,
//! );
//! let request = Request {
//!     modules: [ModuleRequest {
//!         files: ["scale.slang".into()].into(),
//!         ..ModuleRequest::default()
//!     }]
//!     .into(),
//!     targets: [Target::Code(CodeTarget::new(Platform::new(Lang::Metal)))].into(),
//!     ..Request::default()
//! };
//!
//! let mut answer = session.compile(&request);
//! assert_eq!(answer.status, Status::NeedSource);
//! assert_eq!(&*answer.missing[0].candidates[0], "settings.slang");
//!
//! session.provide("settings.slang", "", "public static const float SCALE = 2;");
//! answer = session.compile(&request);
//! assert_eq!(answer.status, Status::Ok);
//! let code = String::from_utf8(answer.outputs[0].code[0].bytes().to_vec()).unwrap();
//! assert!(code.contains("void main_cs("));
//! ```
#![no_std]
#![forbid(unsafe_code)]
#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_types))]

mod asserted;
mod checked;
mod checking;
mod checks;
#[cfg(feature = "editor")]
pub mod editor;
mod exports;
mod held;
mod inputs;
mod load;
mod message;
mod offer;
mod output;
mod path;
mod stand_in;
mod told;

use checking::Checking;
use checks::Checks;
use load::{Modules, Reading, Store};
use message::messages;
use output::Writing;
use slag_base::digest::Digest;
use slag_base::{
    Diag, Diags, List, Loc, Map, Meter, Name, Names, Severity, Shared, Sources, Span, Stop, Table,
    Text,
};
use slag_expand::{Conformance, Entry, Expansion, Export, Program};
use slag_ir::{Denormals, EntryId, Fours, Lang, Major, Module, Mono, Room, Stage};
use slag_lower::Bodies;
use slag_sema::disputed::Disputed;
use slag_sema::{EntryPoint, Inside, ModuleId, World};

pub use slag_sema::Packing;
pub use slag_syntax::Dialect;

pub use inputs::{Bound, Inputs, Misfit};
pub use message::{Fix, Label, Message, Place};
pub use offer::Profile;
pub use output::{Code, CodeTarget, Lines, Output, Reflected, Target};
pub use slag_base as base;
pub use slag_emit as emit;
pub use slag_interp as interp;
pub use slag_ir as ir;
pub use slag_layout as layout;

/// The language of a source, when it is not the one of its file extension.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Language {
    Slang,
    Hlsl,
    Glsl,
}

impl Language {
    fn of_extension(ext: &str) -> Language {
        match ext {
            "hlsl" | "fx" => Language::Hlsl,
            "glsl" | "vert" | "frag" | "geom" | "tesc" | "tese" | "comp" | "mesh" | "task"
            | "rgen" | "rint" | "rahit" | "rchit" | "rmiss" | "rcall" => Language::Glsl,
            _ => Language::Slang,
        }
    }
    /// The macros that differ from those of a Slang source.
    fn defines(self) -> &'static [(&'static str, &'static str)] {
        match self {
            Language::Slang => &[],
            Language::Hlsl => &[("__HLSL__", "1"), ("__SLANG__", "0")],
            Language::Glsl => &[("__HLSL__", "0"), ("__SLANG__", "0")],
        }
    }
}

/// What a missing source is needed for.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Need {
    /// The request names it.
    Main,
    Include,
    Import,
    /// `__include`, a further file of the same module.
    Part,
}

/// A source that the host has to look for.
///
/// It is the first of the candidates that exists. The host gives that one, and says of those before it that they do not exist.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Missing {
    /// The name as the source has it.
    pub written: Text,
    /// The file that asks for it. Empty for the request.
    pub from: Text,
    pub need: Need,
    pub candidates: List<Text>,
    /// Another missing file comes before the line with this name, and what is in that one can make the line go away.
    /// Whoever has to wait for files can get this one ahead. Everybody else can leave it out until it is asked for without this mark.
    pub is_guess: bool,
}

/// One translation unit of a request.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct ModuleRequest {
    /// Empty to use the name in the source, or that of the first file.
    pub name: Text,
    pub files: List<Text>,
    pub language: Option<Language>,
    /// The types of the values of interfaces in the global parameters, in the order of the source.
    /// `__Dynamic` stands for one that is only known at run time. Empty when all are like that.
    pub arguments: List<Text>,
}

#[derive(Clone, PartialEq, Debug)]
pub struct EntryRequest {
    /// The number of the module in the request.
    pub module: u32,
    /// The name of a function, with its generic arguments if it has any.
    pub name: Text,
    /// Not needed when the function has a `[shader]` attribute.
    pub stage: Option<Stage>,
    /// Generic arguments when `name` has none, then the types of the values of interfaces in its parameters.
    pub arguments: List<Text>,
}

/// A type that the host puts into values of an interface.
///
/// The program may never do that itself, so nothing else says that the type is needed.
#[derive(Clone, PartialEq, Debug)]
pub struct ConformanceRequest {
    /// The number of the module in the request, from which the names are seen.
    pub module: u32,
    pub ty: Text,
    pub interface: Text,
    /// What the host writes into the header of a value for this type.
    /// Without a number the types of an interface get those from 0 on that are left, in the order of the request.
    pub number: Option<u32>,
}

/// One program and what the host wants to have of it.
#[derive(Clone, PartialEq, Debug)]
pub struct Request {
    pub modules: List<ModuleRequest>,
    /// Without any, all functions with a `[shader]` attribute are entry points.
    pub entries: List<EntryRequest>,
    pub conformances: List<ConformanceRequest>,
    pub targets: List<Target>,
    /// Folders in which to look for files after the one of the file that asks.
    pub search: List<Text>,
    pub defines: List<(Text, Text)>,
    /// The language version for sources that do not name one.
    pub version: u32,
    /// The order in memory of matrices for which the source gives none.
    pub major: Major,
    /// Add a note for each call that has to choose between several types while the program runs.
    pub report_sites: bool,
    /// Add a note for each function with a reverse derivative about what it keeps in memory until the way back.
    pub reports_kept: bool,
    /// Warn where a value that can differ between threads is given to something that is `dynamic_uniform`.
    pub checks_uniformity: bool,
    /// How fields of some bits share memory.
    pub packing: Packing,
    /// The host has given everything that there is, so nothing is missing: it does not exist.
    pub complete: bool,
    pub warnings: WarningRules,
    /// Says nothing about capabilities, and lets everything run everywhere as far as the output can express it.
    pub ignore_capabilities: bool,
    /// Lets a profile for one language also limit the targets of other languages.
    pub restrict_capabilities: bool,
    /// Lets `&&` and `||` compute the second operand also when the first one decides the result.
    pub evaluate_both: bool,
    /// Gives no format to images for which the source names none. SPIR-V and GLSL then need a device that can use such images.
    /// Otherwise they get the only one that fits their texels, and GLSL also gets the usual one for texels of 32-bit floating-point numbers.
    pub leave_formats_open: bool,
    /// Lets the program import modules of the library and write forms of the language that may still change.
    pub experimental: bool,
    pub dialect: Dialect,
    /// What happens to denormal numbers. The interpreter follows it, SPIR-V says it, and DXIL for numbers of 32 bits.
    /// Languages with a text have no words for it, so there the next compiler has to be told.
    pub denormals: Denormals,
    pub limits: Limits,
}

/// What becomes of warnings, after the source has said what it wants.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct WarningRules {
    pub all_are_errors: bool,
    /// The numbers of warnings that count as errors.
    pub errors: List<u32>,
    /// The numbers of warnings and notes that are left out.
    pub hidden: List<u32>,
    /// The numbers of warnings that are shown although their group is off.
    pub shown: List<u32>,
    /// Shows the warnings about what is often right.
    pub pedantic: bool,
    /// Leaves out what is found by following values through functions: variables without a value, functions that can end without one, and shifts by too much.
    pub essential_only: bool,
}

/// The warnings that nobody sees who does not ask for them.
const PEDANTIC: &[u32] = &[38052];

/// The warnings that follow values through functions.
const ABOUT_VALUES: &[u32] = &[
    41010, 41015, 41016, 41017, 41018, 41020, 41021, 41030, 41034, 41035, 41045,
];

impl WarningRules {
    /// Leaves out messages with these numbers, whatever was said about them before.
    pub fn hide(&mut self, numbers: impl IntoIterator<Item = u32>) {
        for n in numbers {
            self.shown.retain(|&s| s != n);
            self.hidden.push(n);
        }
    }
    /// Shows warnings with these numbers, whatever was said about them before.
    pub fn show(&mut self, numbers: impl IntoIterator<Item = u32>) {
        for n in numbers {
            self.hidden.retain(|&h| h != n);
            self.shown.push(n);
        }
    }
    fn apply(&self, all: Diags) -> Diags {
        let named = |l: &[u32], code| l.iter().any(|&n| slag_base::Code::upstream(n) == code);
        let listed = |l: &[u32], d: &Diag| named(l, d.code);
        let mut out = Diags::new();
        for d in all.iter() {
            let mut d = d.clone();
            if d.severity == Severity::Warning {
                let is_quiet = listed(PEDANTIC, &d) && !self.pedantic && !listed(&self.shown, &d);
                let is_extra = self.essential_only && listed(ABOUT_VALUES, &d);
                if listed(&self.hidden, &d) || is_quiet || is_extra {
                    continue;
                }
                if self.all_are_errors || listed(&self.errors, &d) {
                    d.severity = Severity::Error;
                }
            }
            d.notes
                .retain(|n| !n.code.is_some_and(|c| named(&self.hidden, c)));
            out.push(d);
        }
        out
    }
}

impl Default for Request {
    fn default() -> Self {
        Request {
            modules: List::new(),
            entries: List::new(),
            conformances: List::new(),
            targets: List::new(),
            search: List::new(),
            defines: List::new(),
            version: 2018,
            major: Major::Row,
            report_sites: false,
            reports_kept: false,
            checks_uniformity: false,
            packing: Packing::default(),
            complete: false,
            warnings: WarningRules::default(),
            ignore_capabilities: false,
            restrict_capabilities: false,
            evaluate_both: false,
            leave_formats_open: false,
            experimental: false,
            dialect: Dialect::NONE,
            denormals: Denormals::default(),
            limits: Limits::default(),
        }
    }
}

/// How much a request may take. Work is counted and not timed, so the same request always stops at the same place.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Limits {
    /// After this much work a call returns at the next place where it can go on later.
    pub work_per_call: Option<u64>,
    pub work_per_request: Option<u64>,
    /// How many bytes the session may hold while it works on the request, with the files that it was given.
    pub bytes_per_session: Option<u64>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Status {
    Ok,
    /// The program has mistakes, which the messages describe.
    Failed,
    /// The host has to give sources and call again.
    NeedSource,
    /// The work allowed for one call is done. The same request goes on from there.
    Paused,
    /// The work allowed for the request is done, or the session would hold more than it may.
    Limit,
}

/// A program that the interpreter can run.
#[derive(Clone)]
pub struct Runnable {
    pub module: Module<Mono>,
    pub names: Shared<Names>,
    memory: interp::Memory,
    division: interp::Division,
    sources: Shared<Sources>,
}

impl Runnable {
    /// The program for the specialization constants that the host sets, or `None` when it is the same for all of them.
    pub fn specialize(&self, host: &interp::Host) -> Option<Runnable> {
        let module = interp::specialize(&self.module, host)?;
        Some(Runnable {
            module,
            names: self.names.clone(),
            memory: self.memory,
            division: self.division.clone(),
            sources: self.sources.clone(),
        })
    }
    /// Gets the program ready to run, any number of times.
    pub fn prepare(&self) -> Result<interp::Program<'_, Mono>, interp::Fault> {
        self.prepare_for(interp::Options::default().wave)
    }
    /// The same for runs in which a wave has at least so many threads, which cooperative matrices have to know.
    pub fn prepare_for(&self, wave: u32) -> Result<interp::Program<'_, Mono>, interp::Fault> {
        let division = self.division.clone();
        interp::Program::for_waves(&self.module, &self.names, self.memory, division, wave)
    }
    /// What a run that ended early has to say, with the lines of the source.
    pub fn explain(&self, fault: &interp::Fault) -> List<Message> {
        let mut diags = Diags::new();
        match fault {
            interp::Fault::Diag(found) => found.iter().for_each(|d| diags.push(d.clone())),
            interp::Fault::Stop(_) => {}
        }
        messages(&diags, &self.sources, &[])
    }
    /// Where the source has something that a run reports.
    pub fn place(&self, at: Loc) -> Place {
        message::place(&self.sources, Span::at(at, 0))
    }
}

/// The answer to a request. It does not refer to the session.
#[derive(Clone)]
pub struct Answer {
    pub status: Status,
    pub missing: List<Missing>,
    /// The paths of all files that were read, first those of the request, each followed by what it includes and imports.
    pub files: List<Text>,
    /// The same files below the ones that include them, with the number of files around each. What is imported stands behind the files of the request.
    pub reads: List<(Text, u32)>,
    pub messages: List<Message>,
    /// In the order of the request.
    pub outputs: List<Output>,
}

/// Everything that depends on sources, and not on entry points and targets.
struct Front {
    reading: Reading,
    modules: List<ModuleRequest>,
    world: World,
    loaded: Modules,
    main: List<ModuleId>,
    bodies: Bodies,
    /// How many of the loaded modules have been checked.
    checked: usize,
    /// The next one, once its check has begun.
    open: Option<Checking>,
    /// The next one has mistakes, so that its check and that of all others ends there.
    is_broken: bool,
    /// What makes a mistake of a warning, for the request with which this began.
    warnings: WarningRules,
    /// Something is wrong with the files, although they could be read.
    has_holes: bool,
    /// The texts in the code of these modules.
    texts: List<Name>,
    messages: Diags,
    /// What decides about the check of each of them.
    bases: Map<ModuleId, Digest>,
    /// Whether known results of checks are used, and a target may come after another one that has spent the world.
    trusts: bool,
    /// The modules are checked as far as possible. What comes up now belongs to a request, and not to them.
    is_checked: bool,
    /// A target got its answers although another one had spent the world.
    was_spent: bool,
    /// The world and the functions from before the first target, for a request with several of them.
    unspent: Option<(World, Bodies)>,
    /// What was found in its modules.
    found: checked::Found,
    /// Whether one of its modules can decide what another one means that does not import it. Known when all of them are checked.
    has_rivals: Option<bool>,
    /// How many bytes the session has besides this, its files and the results of checks.
    around: usize,
}

/// A program with everything that its entry points reach.
struct Expanded {
    /// What the targets have for which it was made. `None` when it is the same for all.
    target: Option<slag_ir::Offer>,
    /// `None` when it has mistakes.
    module: Option<Module<Mono>>,
    messages: Diags,
    /// What is wrong with it on targets where a variable cannot have a resource.
    refused: Diags,
    /// The calculations that some targets do not accept.
    disputed: List<Disputed>,
    exports: List<Export>,
}

/// What is left to do for a request when the modules are checked and the entry points are known.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Goal {
    /// Nothing. The messages say why, or the request only asked for tokens.
    Messages,
    /// To say for each target what the entry points need and do not have there. The program has other mistakes.
    Needs,
    /// To write the program for each target.
    Outputs,
}

/// A request on its way. What it has reached is kept when a call ends early.
struct Job {
    request: Request,
    goal: Option<Goal>,
    entries: List<EntryPoint>,
    /// Some mistake in an entry point ends the work before any target.
    has_wrong_entry: bool,
    conformances: List<Conformance>,
    /// The functions that the next output gives to others.
    exports: List<Export>,
    /// The results so far, in the order of the targets.
    outputs: List<Output>,
    /// How many targets have been begun. A call that goes on with one of them must not lose what is done for it.
    begun: usize,
    /// The next output is a run in the place of a target, and this target has taken the program. Its code divides the groups like this.
    judged: Option<Table<EntryId, Option<Fours>>>,
    /// The program, as long as it is not complete.
    open: Option<Expansion>,
    /// What has come up for that program. A call that goes on with it must not take these for mistakes in modules, because then it would stop before it has found the others.
    found: Diags,
    /// The complete programs. There is only one, unless the source asks what the target is.
    programs: List<Expanded>,
    names: Shared<Names>,
    sources: Shared<Sources>,
    /// What is wrong with the entry points and the targets. Mistakes in modules stay with the modules, for the next request.
    messages: Diags,
}

impl Job {
    fn new(request: &Request) -> Job {
        Job {
            request: request.clone(),
            goal: None,
            entries: List::new(),
            has_wrong_entry: false,
            conformances: List::new(),
            exports: List::new(),
            outputs: List::new(),
            begun: 0,
            judged: None,
            open: None,
            found: Diags::new(),
            programs: List::new(),
            names: Shared::default(),
            sources: Shared::default(),
            messages: Diags::new(),
        }
    }
    /// Adds what was found for the target whose output comes next.
    fn add_for_next(&mut self, mut found: Diags) {
        found.widen(&self.sources);
        let (this, all) = (self.outputs.len() as u32, self.request.targets.iter());
        let count = all.filter(|t| **t != Target::None).count();
        self.messages.add_for_target(found, this, count);
    }
}

/// Sources, and what was found out about them.
///
/// A session belongs to one thread at a time. It can go on after every answer, whatever its status is.
pub struct Session {
    store: Store,
    checks: Checks,
    /// The core library, from which every program starts.
    library: World,
    front: Option<Front>,
    /// The last request, as long as it is unfinished.
    job: Option<Job>,
    /// A look at a file that waits for others.
    #[cfg(feature = "editor")]
    look: Option<editor::Look>,
}

impl Default for Session {
    fn default() -> Self {
        Session::new()
    }
}

impl Session {
    pub fn new() -> Session {
        Session {
            store: Store::default(),
            checks: Checks::default(),
            library: load::library(),
            front: None,
            job: None,
            #[cfg(feature = "editor")]
            look: None,
        }
    }
    /// Gives a source, or replaces the one with the same path.
    ///
    /// Two paths with the same identity are the same file. Without an identity the path is taken for it.
    pub fn provide(&mut self, path: &str, identity: &str, content: &str) {
        self.store.provide(path, identity, content);
    }
    /// Says that a file does not exist.
    pub fn provide_absent(&mut self, path: &str) {
        self.store.provide_absent(path);
    }

    /// Forgets every file, so that the next request asks for them again.
    pub fn forget(&mut self) {
        self.store.forget();
        self.checks.forget_files();
    }

    /// What the session has found out about modules, for another session.
    ///
    /// To check modules takes longer than all the rest, and a session leaves out those that it knows the result of. No answer depends on that.
    /// A result counts for the same text with the same macros and options, wherever the files are and on every machine, but only for this version of slag.
    /// The bytes contain warnings and strings of the modules, and never become more than about a megabyte: what was of no use for the longest time goes first.
    /// The same results give the same bytes, so a host can see whether there is anything new.
    pub fn checks(&mut self) -> List<u8> {
        if let Some(f) = &mut self.front {
            f.hand_over(&mut self.checks);
        }
        self.checks.save()
    }
    /// Takes over what [`Session::checks`] of another session has given.
    ///
    /// `false` when the bytes are damaged or come from another version of slag. Then the session goes on without them.
    pub fn provide_checks(&mut self, checks: &[u8]) -> bool {
        self.checks.add(checks)
    }

    pub fn compile(&mut self, request: &Request) -> Answer {
        let (status, shown, outputs) = self.attempt(request);
        let Some(front) = &mut self.front else {
            unreachable!("the attempt has made it");
        };
        let is_unfinished = matches!(status, Status::NeedSource | Status::Paused);
        let answer = Answer {
            status,
            missing: front.loaded.take_missing(),
            files: front.loaded.files(&front.world.sources),
            reads: front.loaded.reads(&front.world.sources),
            messages: match is_unfinished {
                true => List::new(),
                false => messages(&shown, &front.world.sources, &request.targets),
            },
            outputs,
        };
        if status == Status::Limit {
            // It ended in the middle of something, and whatever comes next needs the memory more.
            self.leave();
        }
        answer
    }
    /// Drops the last program, and keeps what is known about its modules.
    fn leave(&mut self) {
        if let Some(mut f) = self.front.take() {
            f.hand_over(&mut self.checks);
        }
    }
    /// Goes on with a request as far as possible. Gives the messages so far, and the outputs once it is finished.
    fn attempt(&mut self, request: &Request) -> (Status, Diags, List<Output>) {
        let per_call = request.limits.work_per_call;
        let (r, is_doubtful) = self.attempt_with(request, per_call, true);
        if !is_doubtful {
            return r;
        }
        // The host waits for one call, whatever happens in it. For the request the work counts anew, because the attempt that has failed only wanted to save some.
        let meter = self.front.as_ref().map(|f| &f.world.meter);
        let used = meter.map_or(0, Meter::used_in_call);
        self.leave();
        let left = per_call.map(|n| n.saturating_sub(used));
        self.attempt_with(request, left, false).0
    }
    /// `trusts` lets a new beginning use what is known about modules, and what a failed target has left. Tells also whether the answer could be another one without that.
    fn attempt_with(
        &mut self,
        request: &Request,
        per_call: Option<u64>,
        trusts: bool,
    ) -> ((Status, Diags, List<Output>), bool) {
        // A run in the place of a target has the code of this target made first.
        let shows_variables = |t: &Target| match t {
            Target::Code(t) | Target::Interpreter(t) => t.shows_variables(),
            Target::None | Target::Preprocessed => false,
        };
        let reading = Reading {
            search: request.search.clone(),
            defines: request.defines.clone(),
            version: request.version,
            complete: request.complete,
            ignore_capabilities: request.ignore_capabilities,
            evaluate_both: request.evaluate_both,
            packing: request.packing,
            experimental: request.experimental,
            dialect: request.dialect,
            shows_variables: request.targets.iter().any(shows_variables),
            only_tokens: request.targets.contains(&Target::Preprocessed),
            tolerant: false,
            typed: None,
        };
        let goes_on = self.job.as_ref().is_some_and(|j| j.request == *request);
        let usable = self.front.as_ref().is_some_and(|f| {
            // A request that goes on has judged with its own rules, and another one can have other rules.
            (goes_on || f.judges_like(&request.warnings) && !f.is_spent())
                && f.reading == reading
                && f.modules == request.modules
                && !f.loaded.is_outdated(&self.store)
        });
        if !usable {
            // It is about sources that have changed.
            self.job = None;
            self.leave();
        }
        // Whatever the last program has left there counts for this request, too.
        self.checks.begin(request.limits.bytes_per_session);
        if !usable {
            let mut world = self.library.clone();
            world.ignores_needs = request.ignore_capabilities;
            world.evaluates_both = request.evaluate_both;
            world.packing = request.packing;
            self.front = Some(Front {
                bodies: Bodies::new(reading.shows_variables),
                reading,
                modules: request.modules.clone(),
                world,
                loaded: Modules::default(),
                main: List::new(),
                checked: 0,
                open: None,
                is_broken: false,
                warnings: request.warnings.clone(),
                has_holes: false,
                texts: List::new(),
                messages: Diags::new(),
                bases: Map::new(),
                trusts,
                is_checked: false,
                was_spent: false,
                unspent: None,
                found: List::new(),
                has_rivals: None,
                around: 0,
            });
        }
        let around = self.around();
        let Some(front) = &mut self.front else {
            unreachable!("it has just been made");
        };
        front.around = around;
        let mut job = match self.job.take() {
            Some(j) if j.request == *request => j,
            old => {
                if let Some(x) = old.and_then(|j| j.open) {
                    front.bodies = x.finish().1;
                }
                if front.is_checked {
                    // This was about a request that has been given up.
                    front.new_messages();
                    front.world.forget_request();
                }
                let meter = &mut front.world.meter;
                meter.begin_request(request.limits.work_per_request);
                Job::new(request)
            }
        };
        let meter = &mut front.world.meter;
        meter.begin_call(per_call);
        meter.allow(request.limits.bytes_per_session);
        front.weigh(&self.store, &self.checks, &job);
        let r = front.answer(&self.store, &mut self.checks, &mut job);
        // What was made while there was no room for all of it is of no use.
        let is_over = r.is_ok() && front.world.meter.is_over();
        let r = if is_over { Err(Stop::Limit) } else { r };
        let shown = front.shown(&job);
        let status = match &r {
            Ok(()) if job.outputs.iter().any(|o| o.status != Status::Ok) || shown.has_errors() => {
                Status::Failed
            }
            Ok(()) => Status::Ok,
            Err(Stop::NeedSource) => Status::NeedSource,
            Err(Stop::Paused) => Status::Paused,
            Err(Stop::Limit | Stop::Deep | Stop::Circle(_)) => Status::Limit,
        };
        // What a target refuses is said about the program that comes out in the end, and that is always the same.
        let is_wrong = status == Status::Failed && job.goal != Some(Goal::Outputs);
        let is_unfinished = matches!(status, Status::NeedSource | Status::Paused);
        let is_doubtful = front.trusts
            && (front.was_spent && !is_unfinished
                || !front.world.left_out.is_empty()
                    && (is_wrong || front.has_rivals == Some(true)));
        let mut outputs = List::new();
        if is_unfinished {
            self.job = Some(job);
        } else {
            if let Some(x) = job.open {
                front.bodies = x.finish().1;
            }
            front.unspent = None;
            outputs = job.outputs;
            outputs.resize(request.targets.len(), Output::empty(status));
        }
        ((status, shown, outputs), is_doubtful)
    }
}

fn unnumbered(i: Inside) -> Conformance {
    Conformance {
        ty: i.ty,
        interface: i.interface,
        number: None,
    }
}

/// Takes out the warnings that say nothing as long as a function has holes.
fn forget_ways(messages: &mut Diags) {
    for code in slag_lower::WARNINGS_ABOUT_WAYS {
        messages.remove(code);
    }
}

/// The messages that are true whatever a missing module has inside: a type that comes from there is not known, and nothing is said about it.
fn about_known_types(messages: &Diags) -> Diags {
    let mut out = Diags::new();
    for d in messages.iter() {
        if d.code == slag_base::Code::upstream(slag_sema::UNFIT_TYPE) {
            out.push(d.clone());
        }
    }
    out
}

impl Front {
    /// Whether nothing in the modules would be judged in another way with these rules.
    fn judges_like(&self, rules: &WarningRules) -> bool {
        self.messages.is_empty() || self.warnings == *rules
    }
    /// The messages that have come up since the last time.
    fn new_messages(&mut self) -> Diags {
        let mut found = self.world.take_settled();
        found.append(&mut core::mem::take(&mut self.world.diags));
        self.without_known(found)
    }
    /// Whether the world has reported a mistake that it would not report again.
    ///
    /// It keeps the answer that lacks something, so whoever asks next would get a wrong program without a message.
    fn is_spent(&self) -> bool {
        self.is_checked && self.world.has_told()
    }
    /// Sees to it that the next target gets its answers from a world that is not spent.
    ///
    /// To keep a copy of the world would cost every request time, so only the attempt that follows a doubtful one does.
    fn start_target(&mut self, job: &Job) {
        if self.is_spent() {
            let Some((world, bodies)) = self.unspent.clone() else {
                self.was_spent = true;
                return;
            };
            let old = core::mem::replace(&mut self.world, world);
            // The finished programs and the messages refer to these.
            self.world.names = old.names;
            self.world.sources = old.sources;
            self.world.meter = old.meter;
            self.bodies = bodies;
        } else if !self.trusts && self.unspent.is_none() && job.request.targets.len() > 1 {
            self.unspent = Some((self.world.clone(), self.bodies.clone()));
        }
    }
    fn answer(&mut self, store: &Store, checks: &mut Checks, job: &mut Job) -> Result<(), Stop> {
        if job.goal.is_none() {
            job.goal = Some(self.prepare(store, checks, job)?);
        }
        while job.goal != Some(Goal::Messages)
            && let Some(t) = job.request.targets.get(job.outputs.len()).cloned()
        {
            if job.begun == job.outputs.len() {
                self.start_target(job);
                job.begun += 1;
            }
            let judge = t.judge().filter(|_| job.judged.is_none());
            let output = self.make(store, checks, job, judge.as_ref().unwrap_or(&t))?;
            // A target that takes the program has answered only the first half of the question.
            let is_taken = judge.is_some() && output.status == Status::Ok;
            job.judged = is_taken.then(|| output.fours.clone());
            if !is_taken {
                job.outputs.push(output);
            }
            self.weigh(store, checks, job);
            self.world.meter.cut()?;
        }
        Ok(())
    }
    /// Makes what a target gets of the program, or says why it gets nothing.
    fn make(
        &mut self,
        store: &Store,
        checks: &Checks,
        job: &mut Job,
        t: &Target,
    ) -> Result<Output, Stop> {
        Ok(match t {
            _ if job.goal == Some(Goal::Needs) => {
                // Whatever else is wrong, code that is understood needs what it needs.
                self.check_entry_needs(job, t)?;
                let found = self.new_messages();
                job.add_for_next(found);
                Output::empty(Status::Failed)
            }
            Target::None => Output::empty(Status::Ok),
            // A program on its way has been allowed.
            _ if job.open.is_none() && !self.allows(job, t)? => Output::empty(Status::Failed),
            _ => {
                let program = self.expand(job, t)?;
                self.weigh(store, checks, job);
                self.world.meter.check()?;
                self.output(job, t, program)
            }
        })
    }
    /// Checks the modules, finds the entry points, and decides what can be done with them.
    ///
    /// A mistake that belongs to one target comes later than this, so it does not keep the others from their output.
    fn prepare(&mut self, store: &Store, checks: &mut Checks, job: &mut Job) -> Result<Goal, Stop> {
        let r = self.check(store, checks, job);
        if r == Err(Stop::Paused) {
            // The steps that are left judge their messages together with those that are there now.
            return Err(Stop::Paused);
        }
        let mut found = self.new_messages();
        self.messages.append(&mut found);
        r?;
        if !self.is_checked {
            // These mistakes stay with the modules, for every request.
            self.world.start_requests();
            self.is_checked = true;
        }
        if self.reading.only_tokens {
            let ok = !self.has_errors(job);
            job.outputs = self.tokens(job, if ok { Status::Ok } else { Status::Failed });
            return Ok(Goal::Messages);
        }
        if self.has_errors(job) {
            return self.find_entries_anyway(job);
        }
        job.conformances = self.conformances(&job.request)?;
        let entries = self.entries(&job.request, &mut job.conformances)?;
        job.messages.append(&mut self.new_messages());
        job.has_wrong_entry = job.messages.has_errors();
        if job.request.checks_uniformity && !job.has_wrong_entry {
            let all: List<_> = entries.iter().map(|e| e.func).collect();
            let bodies = &mut self.bodies;
            self.world
                .run(|w| slag_lower::check_uniformity(w, bodies, &all))?;
            job.messages.append(&mut self.new_messages());
        }
        job.entries = entries;
        Ok(match self.has_errors(job) {
            true => Goal::Messages,
            false => Goal::Outputs,
        })
    }
    /// The tokens for the targets that want them. They are of use even when the source has mistakes.
    fn tokens(&self, job: &Job, status: Status) -> List<Output> {
        let texts = self.loaded.main.iter();
        let texts = texts.filter_map(|f| self.loaded.spelled.get(f).cloned());
        let code: List<Code> = texts.map(Code::Text).collect();
        let output = |t: &Target| Output {
            code: match t {
                Target::Preprocessed => code.clone(),
                _ => List::new(),
            },
            ..Output::empty(status)
        };
        job.request.targets.iter().map(output).collect()
    }
    fn found(&self, job: &Job) -> Diags {
        let mut all = self.messages.clone();
        if job.has_wrong_entry {
            forget_ways(&mut all);
        }
        all.append(&mut job.messages.clone());
        all
    }
    /// The messages as the host gets them.
    fn shown(&self, job: &Job) -> Diags {
        let all = self.loaded.shown(self.found(job), &self.world.sources);
        job.request.warnings.apply(all)
    }
    /// Whether any of these messages is an error. Every step asks this, and the order of the messages would cost more than the step.
    fn has_errors(&self, job: &Job) -> bool {
        let found = self.found(job);
        if found.is_empty() {
            return false;
        }
        let all = self.loaded.allowed(found, &self.world.sources);
        job.request.warnings.apply(all).has_errors()
    }
    /// Loads and checks all modules.
    fn check(&mut self, store: &Store, checks: &mut Checks, job: &Job) -> Result<(), Stop> {
        let mut stop = None;
        let modules = self.modules.clone();
        let (w, reading) = (&mut self.world, &self.reading);
        // What is wrong is found again. How much is read behind a mistake must not depend on the sources that came first.
        self.loaded.failed = false;
        // A mistake in the syntax of one file must not cost the sources that another one imports.
        let mut files = List::new();
        for m in modules.iter().skip(self.main.len()) {
            match self.loaded.read(w, store, reading, &m.files, m.language) {
                Err(Stop::NeedSource) => stop = Some(Stop::NeedSource),
                r => files.push((m, r?)),
            }
        }
        let all = modules.iter().flat_map(|m| m.files.iter());
        self.loaded.name_main(all);
        let is_readable = !self.loaded.failed;
        self.loaded.failed |= self.loaded.lacks_import;
        if stop.is_none() && is_readable && !reading.only_tokens {
            for (m, files) in files {
                let loaded = &mut self.loaded;
                let is_behind = loaded.failed;
                match loaded.main(w, store, reading, &m.name, files, m.language) {
                    Ok(Some(id)) if stop.is_none() && !is_behind => self.main.push(id),
                    Ok(_) => {}
                    Err(Stop::NeedSource) => stop = Some(Stop::NeedSource),
                    Err(s) => return Err(s),
                }
            }
        }
        if let Some(s) = stop {
            return Err(s);
        }
        self.world.place_modules(&self.main);
        self.loaded.arrange(&self.world, &self.main);
        if self.checked == 0 && self.open.is_none() {
            // What was found while the files were read belongs to no module.
            let mut found = self.new_messages();
            self.messages.append(&mut found);
            self.has_holes = self.messages.has_errors();
        }
        while !self.loaded.failed
            && !self.is_broken
            && let Some(&m) = self.loaded.order.get(self.checked)
        {
            if self.open.is_some() || !self.recall(m, checks) {
                let mut open = self.open.take().unwrap_or_else(|| self.begin(m));
                while self.step(&mut open, job)? {
                    if let Err(stop) = self.world.meter.cut() {
                        self.open = Some(open);
                        return Err(stop);
                    }
                }
            }
            if self.has_errors(job) {
                self.report_importers(m);
                self.is_broken = true;
            } else {
                self.checked += 1;
            }
        }
        self.world.checking = None;
        let is_done = !self.loaded.failed && self.checked == self.loaded.order.len();
        if is_done && self.has_rivals.is_none() {
            self.look_for_rivals()?;
            let mut found = self.new_messages();
            self.messages.append(&mut found);
        }
        Ok(())
    }
    /// Finds the entry points of a program that has other mistakes. What is wrong with them does not come from these, so both are shown at once.
    fn find_entries_anyway(&mut self, job: &mut Job) -> Result<Goal, Stop> {
        // Without the names of an imported module, or behind a mistake in the syntax, nothing is known about them.
        let lacks_import = self.loaded.lacks_import && self.main.len() == self.modules.len();
        let broken = self.loaded.order.get(self.checked);
        let is_known = broken.is_some_and(|m| self.main.contains(m)) && !self.loaded.failed;
        if !is_known && !lacks_import {
            return Ok(Goal::Messages);
        }
        job.entries = self.entries(&job.request, &mut List::new())?;
        let mut found = self.new_messages();
        if lacks_import {
            found = about_known_types(&found);
        }
        job.messages.append(&mut found);
        Ok(Goal::Needs)
    }
    fn check_entry_needs(&mut self, job: &Job, target: &Target) -> Result<(), Stop> {
        let offer = target.offer(&job.request);
        for &e in job.entries.iter() {
            self.world
                .run(|w| w.check_entry_needs(e, &offer, e.shader.is_none()))?;
        }
        Ok(())
    }
    /// Says at each import that leads to a broken module why the file with the import has not been checked.
    fn report_importers(&mut self, broken: ModuleId) {
        let mut open = List::from([broken]);
        let mut seen = List::from([broken]);
        while let Some(m) = open.pop() {
            for (&(from, to), &span) in self.loaded.import_spans.iter() {
                if to != m || seen.contains(&from) {
                    continue;
                }
                let name = self.world.modules[m].name;
                let name = self.world.names.get(name);
                self.messages.push(load::not_checked(name, span));
                seen.push(from);
                open.push(from);
            }
        }
    }
    fn entries(
        &mut self,
        request: &Request,
        conformances: &mut List<Conformance>,
    ) -> Result<List<EntryPoint>, Stop> {
        let mut out = List::new();
        let main = self.main.clone();
        if request.entries.is_empty() {
            for &m in main.iter() {
                out.extend(self.world.run(|w| w.marked_entries(m))?);
            }
        }
        for e in request.entries.iter() {
            if let Some(&m) = main.get(e.module as usize) {
                let w = &mut self.world;
                let found = w.run(|w| w.find_entry(m, &e.name, &e.arguments, e.stage))?;
                if let Some((entry, inside)) = found {
                    out.push(entry);
                    conformances.extend(inside.into_iter().map(unnumbered));
                }
            }
        }
        let only_layout = |t: &Target| matches!(t, Target::Code(t) if t.only_layout);
        let wants_code = request.targets.is_empty() || !request.targets.iter().all(only_layout);
        let mut ready = List::new();
        for e in out {
            if self.world.run(|w| w.is_ready(e, wants_code))? {
                ready.push(e);
            }
        }
        let out = ready;
        // Behind a wrong stage come mistakes that this explains, so it does not wait until they are gone.
        for t in request.targets.iter() {
            let t = &t.judge().unwrap_or_else(|| t.clone());
            if let Target::Code(c) = t {
                let (offer, stage) = (t.offer(request), c.profile.and_then(|p| p.stage));
                for &e in out.iter() {
                    self.world.check_profile(e, &offer, stage);
                }
            }
        }
        Ok(out)
    }
    fn conformances(&mut self, request: &Request) -> Result<List<Conformance>, Stop> {
        let mut out = List::new();
        for c in request.conformances.iter() {
            let Some(&m) = self.main.get(c.module as usize) else {
                continue;
            };
            let w = &mut self.world;
            let found = w.run(|w| w.find_conformance(m, &c.ty, &c.interface))?;
            out.extend(found.map(|i| Conformance {
                number: c.number,
                ..unnumbered(i)
            }));
        }
        for (unit, &m) in request.modules.iter().zip(self.main.iter()) {
            let w = &mut self.world;
            let found = w.run(|w| w.parameter_types(m, &unit.arguments))?;
            out.extend(found.into_iter().map(unnumbered));
        }
        Ok(out)
    }
    /// Whether the entry points need only what a target has.
    fn allows(&mut self, job: &mut Job, target: &Target) -> Result<bool, Stop> {
        let offer = target.offer(&job.request);
        if let Target::Code(t) = target
            && let Some(d) = t.conflict()
        {
            self.world.diags.push(d);
        }
        job.exports = match target {
            Target::Code(t) => self.exports(t, &offer)?,
            _ => List::new(),
        };
        for &e in job.entries.iter() {
            self.world
                .run(|w| w.check_entry_needs(e, &offer, e.shader.is_none()))?;
            let has_code = !matches!(target, Target::Code(t) if t.only_layout);
            if let (true, Some(name)) = (has_code, e.shader) {
                let w = &mut self.world;
                let at = match w.terms.get(e.func) {
                    slag_ir::Term::Ref { sym, .. } => w.syms[sym].span,
                    _ => slag_base::Span::NONE,
                };
                let name = slag_base::text!("{}", w.names.get(name));
                let what =
                    slag_base::text!("code for '{name}', which is a shader because of its type");
                let help = "write a function with the attribute '[shader(...)]', the payload and the attributes of the hit";
                w.diags.push(Diag::unsupported(at, what, help));
            }
        }
        let found = self.new_messages();
        let fits = !found.has_errors();
        job.add_for_next(found);
        Ok(fits)
    }
    /// Makes the program that the entry points reach, if there is none yet for such a target. Gives its position.
    fn expand(&mut self, job: &mut Job, target: &Target) -> Result<usize, Stop> {
        let target = target.offer(&job.request);
        let fits = |p: &Expanded| {
            p.target.as_ref().is_none_or(|t| *t == target) && p.exports == job.exports
        };
        if let Some(i) = job.programs.iter().position(fits) {
            return Ok(i);
        }
        let bodies = &mut self.bodies;
        let program = Program {
            modules: self.main.clone(),
            entries: job
                .entries
                .iter()
                .map(|e| Entry {
                    func: e.func,
                    stage: e.stage,
                    name: match (e.shader, self.world.terms.get(e.func)) {
                        (Some(name), _) => name,
                        (_, slag_ir::Term::Ref { sym, .. }) => self.world.syms[sym].name,
                        _ => slag_base::Name::NONE,
                    },
                    is_type: e.shader.is_some(),
                })
                .collect(),
            exports: job.exports.clone(),
            conformances: job.conformances.clone(),
            major: job.request.major,
            target: target.clone(),
            report_sites: job.request.report_sites,
            leave_formats_open: job.request.leave_formats_open,
            texts: self.texts.clone(),
        };
        let x = job
            .open
            .get_or_insert_with(|| Expansion::new(program, core::mem::take(bodies)));
        let r = self.world.run(|w| x.run(w));
        job.found.append(&mut self.new_messages());
        r?;
        let Some(mut x) = job.open.take() else {
            unreachable!("it has just been finished");
        };
        let target = x.uses_target().then_some(target);
        let (disputed, assertions, left_out) = (x.disputed(), x.assertions(), x.left_out());
        let (mut module, bodies, refused) = x.finish();
        self.bodies = bodies;
        let mut messages = core::mem::take(&mut job.found);
        if let (Some(at), false) = (left_out, messages.has_errors()) {
            messages.push(checking::unexplained(at));
        }
        if !messages.has_errors() {
            slag_ir::check_operands(&module, &self.world.names, &mut messages);
        }
        if !assertions.is_empty() && !messages.has_errors() {
            let mut room = Room::new(self.world.meter.left());
            let names = &self.world.names;
            asserted::judge(&mut module, &assertions, &mut room, names, &mut messages);
            if room.is_over() {
                self.world.meter.overflow();
            }
        }
        job.programs.push(Expanded {
            target,
            module: (!messages.has_errors()).then_some(module),
            messages,
            refused,
            disputed,
            exports: job.exports.clone(),
        });
        job.names = Shared::new(self.world.names.clone());
        job.sources = Shared::new(self.world.sources.clone());
        Ok(job.programs.len() - 1)
    }
    fn output(&mut self, job: &mut Job, target: &Target, program: usize) -> Output {
        job.add_for_next(job.programs[program].messages.clone());
        let Some(module) = &job.programs[program].module else {
            // These types are wrong whatever else is, and nothing after this would say so.
            if let Target::Code(t) = target
                && t.layout.platform.lang != Lang::Metal
            {
                job.add_for_next(job.programs[program].refused.clone());
            }
            return Output::empty(Status::Failed);
        };
        let target = match target {
            Target::Code(t) => t,
            Target::None | Target::Preprocessed => return Output::empty(Status::Ok),
            Target::Interpreter(run) => {
                let mut room = Room::new(self.world.meter.left());
                let mut found = Diags::new();
                let out = stand_in::ready(module, run, job, &mut room, &mut found);
                if room.is_over() {
                    self.world.meter.overflow();
                }
                job.add_for_next(found);
                return out;
            }
        };
        let size = module.insts();
        self.world.meter.work(size);
        let left = self.world.meter.left();
        let mut names = Names::clone(&job.names);
        let mut found = Diags::new();
        let has_handles = target.layout.platform.lang == Lang::Metal;
        let lang = target.layout.platform.lang;
        for u in job.programs[program].disputed.iter() {
            if let Some(d) = u.refused_by(&job.sources, lang) {
                found.push(d);
            }
        }
        if found.has_errors() {
            job.add_for_next(found);
            return Output::empty(Status::Failed);
        }
        let refused = &job.programs[program].refused;
        let written = match has_handles || !refused.has_errors() {
            true => {
                let write = |shows_variables, names: &mut Names, found: &mut Diags| {
                    let how = Writing {
                        request: &job.request,
                        target,
                        sources: &job.sources,
                        shows_variables,
                    };
                    let mut room = Room::new(left);
                    let written = output::write(module, how, &mut room, names, found);
                    (written, room.is_over())
                };
                let shows_variables = target.shows_variables();
                let before = found.len();
                let (mut written, mut is_over) = write(shows_variables, &mut names, &mut found);
                if written.is_none() && shows_variables {
                    // What a debugger would show is no reason to refuse a program.
                    self.world.meter.work(size);
                    names = Names::clone(&job.names);
                    found.truncate(before);
                    (written, is_over) = write(false, &mut names, &mut found);
                }
                if is_over {
                    self.world.meter.overflow();
                }
                written
            }
            false => {
                found = refused.clone();
                None
            }
        };
        let mut out = Output::empty(match written {
            Some(_) => Status::Ok,
            None => Status::Failed,
        });
        if let Some(written) = written {
            out.code = written.code;
            out.is_blank = written.is_blank;
            out.descriptions = written.descriptions;
            out.fours = written.fours;
            out.reflection = Some(Reflected {
                reflection: written.reflection,
                names: Shared::new(names),
            });
        }
        let made = &job.programs[program];
        if let Some(m) = &made.module {
            let told = self.messages.iter().chain(made.messages.iter());
            found = told::without_told(found, told, m, &job.sources);
        }
        job.add_for_next(found);
        out
    }
}

#[cfg(test)]
mod loops;
#[cfg(test)]
mod tests {
    extern crate std;
    use super::*;
    use slag_base::text;
    use slag_ir::{Lack, Op, TermId, flags};
    use slag_sema::{Level, Role};
    use std::println;

    /// The library with all modules that a program can import.
    fn whole_library() -> World {
        let mut w = load::library();
        for (name, _) in slag_library::MODULES {
            w.library_module(name).unwrap();
        }
        w
    }

    /// Checks everything in the core library, also what no test uses.
    #[test]
    fn the_core_library_has_no_mistakes() {
        let mut w = whole_library();
        let mut bodies = Bodies::default();
        let mut stops = 0;
        for m in w.modules.ids().collect::<List<_>>() {
            w.read_all(m);
            if w.run(|w| w.check_declarations(m)).is_err() {
                stops += 1;
            }
            for s in w.run(|w| load::functions(w, m, 0)).unwrap() {
                let r = w.run(|w| bodies.get(w, s).map(|_| ()));
                stops += r.is_err() as usize;
            }
        }
        println!("{} declarations, {} modules", w.syms.len(), w.modules.len());
        let mut all = w.take_settled();
        all.append(&mut w.diags);
        let found = messages(&all, &w.sources, &[]);
        for m in found.iter() {
            println!("{}", m.page);
        }
        assert_eq!((found.len(), stops), (0, 0));
    }

    /// Nobody looks into the functions of the library, so one that calls something without a derivative would lose its own silently.
    #[test]
    fn the_core_library_keeps_its_derivatives() {
        let mut w = whole_library();
        let mut bodies = Bodies::default();
        for m in w.modules.ids().collect::<List<_>>() {
            w.read_all(m);
            for s in w.run(|w| load::functions(w, m, 0)).unwrap() {
                if w.marked_level(s) == Level::None {
                    continue;
                }
                let cx = w.run(|w| w.generics(s)).unwrap();
                let Some(f) = w.run(|w| bodies.copying(w, s)).unwrap() else {
                    continue;
                };
                for id in f.body.walk() {
                    let i = f.body.insts[id];
                    let has_none = match i.op {
                        Op::Call => {
                            let callee = slag_lower::callee_of(&w, TermId(i.data));
                            !callee.is_none() && w.run(|w| w.level(callee)).unwrap() == Level::None
                        }
                        _ => i.flags & flags::FLAT != 0,
                    };
                    let is_marked = i.flags & (flags::NO_DIFF | flags::ON_PURPOSE) != 0;
                    // A type of the caller can have a derivative, although the function does not ask for one.
                    let moves = f.body.args(id).iter().any(|&a| {
                        let ty = a.as_value().map(|v| f.body.values[v]);
                        ty.is_some_and(|t| {
                            let role = w.run(|w| w.role(cx, t, false)).unwrap();
                            role != Role::Plain || w.terms.has_params(t)
                        })
                    });
                    if has_none && !is_marked && moves {
                        let what = text!("'{}' loses a derivative here", w.title(s));
                        let at = w.sources.token(i.loc);
                        w.diags
                            .push(Diag::warning(41022, at, what).help("write 'no_diff'"));
                    }
                }
            }
        }
        let found = messages(&w.diags, &w.sources, &[]);
        for m in found.iter() {
            println!("{}", m.page);
        }
        assert_eq!(found.len(), 0);
    }

    /// Nobody looks into the functions of the library, so a body that runs in fewer places than declared would go unnoticed.
    ///
    /// The versions are left out, because upstream has other bodies.
    #[test]
    fn the_core_library_runs_where_it_says() {
        let mut w = whole_library();
        let mut wrong = 0;
        for m in w.modules.ids().collect::<List<_>>() {
            w.read_all(m);
            for s in w.run(|w| load::functions(w, m, 0)).unwrap() {
                let used = w.run(|w| w.need_of_body(s)).unwrap();
                let declared = w.run(|w| w.need_of(s)).unwrap();
                let lack = w.need(declared).allows(&used, false);
                if let Err(Lack::Target(_) | Lack::Stage { .. }) = lack {
                    println!("{} runs only for {}", w.name(w.decl(s).name), used.places());
                    wrong += 1;
                }
            }
        }
        assert_eq!(wrong, 0);
    }
}
