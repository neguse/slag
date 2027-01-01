//! Follows a program from its entry points, and makes a copy of each function for each set of generic arguments.
//!
//! The result has only what the entry points reach, together with all parameters of the modules, because even an unused one takes a number.
//! Nothing here depends on the output language.
#![no_std]
#![forbid(unsafe_code)]
#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_types))]

mod again;
mod agree;
mod alignment;
mod ask;
mod assertions;
mod bare;
mod bits;
mod choice;
mod coop;
mod copies;
mod defaults;
mod diff;
mod disputed;
mod dynamic;
mod entry;
mod exports;
mod follow;
mod func;
mod functions;
mod held;
mod ignored;
mod instruction;
mod known;
mod lanes;
mod late;
mod nodes;
mod packs;
mod places;
mod pointers;
mod setup;
mod sites;
mod size;
mod snippet;
mod starts;
mod targets;
mod types;
mod unset;

pub use assertions::Assertion;
pub use diff::{check_derivatives, check_repeated};
pub use exports::Export;
use slag_base::{Diags, List, Map, Name, Set, Span, Stop, Table};
use slag_ir::*;
use slag_lower::Bodies;
use slag_sema::disputed::Disputed;
use slag_sema::{Links, ModuleId, Res, World};

/// What to expand.
#[derive(Clone, Debug)]
pub struct Program {
    /// The modules that the request names. What they import is added.
    pub modules: List<ModuleId>,
    pub entries: List<Entry>,
    /// Functions that the output has although no entry point reaches them.
    pub exports: List<Export>,
    pub conformances: List<Conformance>,
    /// The order in memory of matrices for which the source gives none.
    pub major: Major,
    /// What the target has. Only a program for which [`Expansion::uses_target`] holds depends on it.
    pub target: Offer,
    /// Say for each call whether it has to choose between several types.
    pub report_sites: bool,
    /// Images for which the source names no format have none, also where only one fits.
    pub leave_formats_open: bool,
    /// The texts in the code of the program, also those that no entry point reaches.
    ///
    /// A host keeps one table for all entry points, in which it finds the text of a hash.
    pub texts: List<Name>,
}

#[derive(Clone, Copy, Debug)]
pub struct Entry {
    /// The function with its generic arguments.
    pub func: TermId,
    pub stage: Stage,
    /// The name in the output.
    pub name: Name,
    /// The type is the shader, and the function is only what it has for the device. Such an entry point has no code here, because nothing says yet what the function gets.
    pub is_type: bool,
}

/// A type that the host may put into values of an interface.
#[derive(Clone, Copy, Debug)]
pub struct Conformance {
    pub ty: TermId,
    pub interface: TermId,
    /// The number that the host writes for the type. Types without one get the numbers from 0 on that are left.
    pub number: Option<u32>,
}

/// A function with its arguments, and the kinds of memory that its pointer parameters point into.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
struct Instance {
    func: TermId,
    spaces: List<Space>,
    /// The values of `constexpr` parameters that the caller gives as constants, each with the number of its parameter.
    consts: List<(u32, ConstId)>,
    /// Set for a copy that only entry points of this stage can use, as soon as there are some of another stage.
    stage: Option<Stage>,
}

impl Instance {
    fn new(func: TermId, spaces: List<Space>) -> Instance {
        Instance {
            func,
            spaces,
            consts: List::new(),
            stage: None,
        }
    }
}

/// A `static` variable or a specialization constant with an initial value.
#[derive(Clone, Copy, Debug)]
struct Start {
    global: GlobalId,
    sym: Sym,
    args: ListId,
    /// Computes the value, when it is not constant.
    func: Option<FuncId>,
}

/// An expansion in progress. It can stop after each function and go on later.
pub struct Expansion {
    program: Program,
    /// What the modules of the program leave to each other. `None` before the first look at the modules.
    links: Option<Links>,
    module: Module<Mono>,
    major: Major,
    /// The place in the source that is being looked at.
    at: Span,
    /// The function or the struct in which it is, with its generic arguments.
    owner: Option<TermId>,
    /// A variable outside of all functions holds functions, which has been reported.
    has_unknown_function: bool,
    /// A type with dimensions that cannot be calculated has been reported.
    has_bad_shape: bool,
    /// A type that lies in itself too often has been reported.
    is_too_high: bool,
    /// A pack with too many elements has been reported.
    is_too_long: bool,
    /// The first place where something without a meaning was left out.
    left_out: Option<Span>,
    /// Whether some vector with one element has something else than a number in it.
    has_singles: bool,
    /// Whether a text is the address of its bytes, which is only so on a CPU.
    has_text_addresses: bool,
    /// Whether there is a vector without components, which has become an array without elements.
    has_no_vectors: bool,
    types: Map<TermId, TypeId>,
    structs: Map<TermId, StructId>,
    open_structs: List<types::OpenStruct>,
    /// That of the struct whose fields are being looked up, or 0.
    struct_depth: u32,
    /// The struct of the program whose fields are being looked up, also while they lead through structs of the library.
    holder: Option<Sym>,
    /// The types that stand for optionals, with those of the source. One of a pointer is the pointer itself.
    optionals: Map<TypeId, TermId>,
    /// The classes that have been reported because the target has no memory for objects. The struct that has one stands for a class of the library.
    refused: Set<Sym>,
    /// The first call of each copy of a generic function that code of the user asked for.
    asked_by: Map<FuncId, Span>,
    /// What is being made is the type of a parameter that the host sets.
    is_for_host: bool,
    /// The structs that stand for types whose values say nothing, by what these types are in the source.
    silent: Map<Origin, StructId>,
    globals: Map<TermId, GlobalId>,
    /// Calculations with specialization constants. A calculation can use the same part so often that each use must not begin anew.
    late: Map<TermId, Option<ConstId>>,
    bodies: Bodies,
    diff: diff::Diff,
    instances: Map<Instance, FuncId>,
    /// For functions with packs, one that takes each of their elements as a parameter of its own.
    without_packs: Map<FuncId, FuncId>,
    /// Functions that have a number and no body yet, with the first place that needs them.
    waiting: List<(FuncId, Instance, Span)>,
    /// How many generic functions called each other with new arguments to get to a function.
    depths: Map<FuncId, u32>,
    starts: List<Start>,
    copies: copies::Copies,
    exchanged: List<entry::Exchanged>,
    /// What does not depend on an entry point has been made.
    has_begun: bool,
    entries_done: usize,
    exports_done: usize,
    /// The stage of the entry points from which functions are reached now.
    stage: Option<Stage>,
    /// The function that is being copied, unless it is an entry point.
    current: Option<FuncId>,
    /// Functions with a `__stage_switch`.
    stage_dependent: Set<FuncId>,
    /// Functions that can end without a value where the target refuses that. Each is reported once, whatever its arguments are.
    without_return: Set<Sym>,
    /// Whether some function has a `__stage_switch`.
    uses_stage: bool,
    uses_target: bool,
    demands: List<choice::Demand>,
    dynamic: dynamic::Dynamic,
    sites: sites::Sites,
    /// The types between which `bit_cast` was used. A use is a mistake when their sizes differ.
    uneven: Map<(TypeId, TypeId), Option<bits::Uneven>>,
    /// The functions that instructions call for the numbers of a matrix, with what they get besides.
    mapped: List<coop::Mapped>,
    /// The shifts and divisions of the program about which targets disagree.
    ///
    /// While functions are copied it has what they take from constants, each with the function.
    disputed: List<(Option<FuncId>, Disputed)>,
    /// The assertions whose conditions are no constants.
    assertions: List<Assertion>,
}

impl Expansion {
    /// `bodies` keeps the generic functions, so that another expansion can use them again.
    pub fn new(program: Program, bodies: Bodies) -> Expansion {
        let has = program.target.has.clone();
        let mut module = Module::new();
        module.hashed = program.texts.clone();
        // Number 0 is `void`, which stands in for types that could not be found.
        module.types.add(Type::Void);
        Expansion {
            major: program.major,
            program,
            links: None,
            module,
            at: Span::NONE,
            owner: None,
            has_unknown_function: false,
            has_bad_shape: false,
            is_too_high: false,
            is_too_long: false,
            left_out: None,
            has_singles: false,
            has_text_addresses: false,
            has_no_vectors: false,
            types: Map::new(),
            structs: Map::new(),
            open_structs: List::new(),
            struct_depth: 0,
            holder: None,
            optionals: Map::new(),
            refused: Set::new(),
            asked_by: Map::new(),
            is_for_host: false,
            silent: Map::new(),
            globals: Map::new(),
            late: Map::new(),
            bodies,
            diff: diff::Diff::for_target(has),
            instances: Map::new(),
            without_packs: Map::new(),
            waiting: List::new(),
            depths: Map::new(),
            starts: List::new(),
            copies: copies::Copies::default(),
            exchanged: List::new(),
            has_begun: false,
            entries_done: 0,
            exports_done: 0,
            stage: None,
            current: None,
            stage_dependent: Set::new(),
            without_return: Set::new(),
            uses_stage: false,
            uses_target: false,
            demands: List::new(),
            dynamic: dynamic::Dynamic::default(),
            sites: sites::Sites::default(),
            uneven: Map::new(),
            mapped: List::new(),
            disputed: List::new(),
            assertions: List::new(),
        }
    }
    /// Whether the shader assigns to a parameter.
    fn is_assigned(&self, s: Sym) -> bool {
        self.bodies.is_assigned(s)
    }
    /// Does the work. After [`Stop::Paused`] the same call goes on where it stopped.
    pub fn run(&mut self, w: &mut World) -> Res<()> {
        let mut links = match self.links.take() {
            Some(links) => links,
            None => self.link_program(w)?,
        };
        let r = w.in_program(&mut links, |w| {
            let r = self.expand(w);
            if r == Err(Stop::Deep) {
                // It has stopped in the middle of a step, which has left things behind that the next try would make once more.
                let expected = core::mem::take(&mut self.dynamic.expected);
                self.start_over(expected);
            }
            r
        });
        self.links = Some(links);
        r
    }
    fn expand(&mut self, w: &mut World) -> Res<()> {
        self.entries(w)?;
        while self.starts_again() {
            self.entries(w)?;
        }
        w.settle(|w| self.finish_structs(w))?;
        w.settle(|w| self.describe_boxes(w))?;
        w.settle(|w| self.report_sites(w))?;
        self.report_uneven(w);
        self.report_mapped(w);
        self.complete_entries();
        self.mark_exports(w);
        self.compute_starts();
        self.check_unset(w);
        self.check_defaults(w);
        self.check_demands(w);
        self.report_disputed(w);
        // Whatever has not found a better place for this must not leave it to the next program.
        self.check_height(w);
        if self.module.roots().is_empty() {
            // Nothing runs. The functions that are left have only computed the default values of constants.
            self.module.funcs = Table::new();
        }
        Ok(())
    }
    /// Copies what the entry points use.
    fn entries(&mut self, w: &mut World) -> Res<()> {
        if !self.has_begun {
            w.settle(|w| self.requested_members(w))?;
            w.settle(|w| self.expected_members(w))?;
            w.settle(|w| self.parameters(w))?;
            self.has_begun = true;
        }
        while let Some(&e) = self.program.entries.get(self.entries_done) {
            let func = w.settle(|w| w.norm(e.func))?;
            let e = Entry { func, ..e };
            if self.stage != Some(e.stage) {
                self.functions(w)?;
                self.leave_stage(w);
                self.stage = Some(e.stage);
            }
            if e.is_type {
                self.entry_without_code(w, e);
                self.entries_done += 1;
                continue;
            }
            let open = w.settle(|w| self.open_entry(w, e))?;
            w.settle(|w| self.entry(w, e, open))?;
            self.entries_done += 1;
        }
        self.functions(w)?;
        self.exports(w)
    }
    /// Copies all functions that something uses.
    fn functions(&mut self, w: &mut World) -> Res<()> {
        while w.settle(|w| self.next_function(w))?
            || w.settle(|w| self.next_start(w))?
            || w.settle(|w| self.finish_dynamic(w))?
        {
            self.check_height(w);
            self.cut(w)?;
        }
        Ok(())
    }
    /// Whether another target gives another program.
    pub fn uses_target(&self) -> bool {
        self.uses_target || self.diff.uses_target
    }
    /// Leaves something out that has no meaning, because whoever found that out has reported it.
    pub(crate) fn leave_out(&mut self) {
        let at = self.at;
        self.left_out.get_or_insert(at);
    }
    /// The first place where the program lacks something. Without an error message it would be wrong silently.
    pub fn left_out(&self) -> Option<Span> {
        self.left_out
    }
    /// The calculations of the program that have no value on some targets.
    pub fn disputed(&self) -> List<Disputed> {
        self.disputed.iter().map(|(_, u)| *u).collect()
    }
    /// The finished program, which only makes sense when no error has been reported, and what is wrong with it for all targets on which only parameters can be resources.
    pub fn finish(mut self) -> (Module<Mono>, Bodies, Diags) {
        let mut refused = Diags::new();
        for (_, d) in core::mem::take(&mut self.dynamic.refused).iter() {
            refused.push(d.clone());
        }
        (self.module, self.bodies, refused)
    }
}
