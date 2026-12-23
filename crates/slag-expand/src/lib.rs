//! Follows a program from its entry points, and makes a copy of each function for each set of generic arguments.
//!
//! The result has only what the entry points reach, together with all parameters of the modules, because even an unused one takes a number.
//! Nothing here depends on the output language.
#![no_std]
#![forbid(unsafe_code)]

mod entry;
mod func;
mod types;

use slag_base::{List, Map, Name, Shared, Span};
use slag_ir::*;
use slag_lower::GenericFunc;
use slag_sema::{ModuleId, Res, World};

/// What to expand.
#[derive(Clone, Debug)]
pub struct Program {
    /// The modules that the request names. What they import is added.
    pub modules: List<ModuleId>,
    pub entries: List<Entry>,
    /// The order in memory of matrices for which the source gives none.
    pub major: Major,
}

#[derive(Clone, Copy, Debug)]
pub struct Entry {
    pub func: Sym,
    pub stage: Stage,
    /// The name in the output.
    pub name: Name,
}

/// A function with its arguments, and the kinds of memory that its pointer parameters point into.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
struct Instance {
    func: TermId,
    spaces: List<Space>,
}

/// A `static` variable with an initial value.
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
    module: Module<Mono>,
    major: Major,
    /// The place in the source that is being looked at.
    at: Span,
    types: Map<TermId, TypeId>,
    structs: Map<TermId, StructId>,
    open_structs: List<types::OpenStruct>,
    globals: Map<TermId, GlobalId>,
    generic: Map<Sym, Option<Shared<GenericFunc>>>,
    instances: Map<Instance, FuncId>,
    /// Functions that have a number and no body yet.
    waiting: List<(FuncId, Instance)>,
    starts: List<Start>,
    entries_done: usize,
}

impl Expansion {
    pub fn new(program: Program) -> Expansion {
        let mut module = Module::new();
        // Number 0 is `void`, which stands in for types that could not be found.
        module.types.add(Type::Void);
        Expansion {
            major: program.major,
            program,
            module,
            at: Span::NONE,
            types: Map::new(),
            structs: Map::new(),
            open_structs: List::new(),
            globals: Map::new(),
            generic: Map::new(),
            instances: Map::new(),
            waiting: List::new(),
            starts: List::new(),
            entries_done: 0,
        }
    }
    /// Does the work. After [`slag_base::Stop::Cut`] the same call goes on where it stopped.
    pub fn run(&mut self, w: &mut World) -> Res<()> {
        self.parameters(w)?;
        while let Some(&e) = self.program.entries.get(self.entries_done) {
            self.entry(w, e)?;
            self.entries_done += 1;
        }
        while self.next_function(w)? || self.next_start(w)? {}
        self.finish_structs(w)?;
        self.compute_starts();
        Ok(())
    }
    /// The finished program, which only makes sense when no error has been reported.
    pub fn finish(self) -> Module<Mono> {
        self.module
    }
}
