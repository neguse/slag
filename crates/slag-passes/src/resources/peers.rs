//! Instructions that need other threads, behind the branches that a choice of resources adds.
//!
//! The source shows no branch where a program uses a resource that it has chosen, so nobody expects that threads part there.
//! In the branch for one resource an instruction meets only the threads that have chosen the same one.
//! All is well when every thread chooses the same, but that is not known here, so this is only a warning.

use super::*;
use crate::neighbours;
use slag_base::Name;
use slag_ir::spirv::{Block, Opcode, op_row};

/// Which other threads code needs. When it is several things, the last of them is worth a report.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
enum Peers {
    #[default]
    None,
    /// It needs others, or nobody knows whether it does.
    Any,
    /// Derivatives compare it with its neighbours.
    Neighbours,
}

/// What each function needs, with all that it calls.
#[derive(Default)]
pub(super) struct Needs(Option<Table<FuncId, Peers>>);

impl Needs {
    /// Most programs never ask, so the functions are read at the first question.
    fn of(&mut self, old: &Table<FuncId, Func<Mono>>, names: &Names, f: FuncId) -> Peers {
        self.0.get_or_insert_with(|| of_functions(old, names))[f]
    }
}

fn of_functions(old: &Table<FuncId, Func<Mono>>, names: &Names) -> Table<FuncId, Peers> {
    let mut callers: Table<FuncId, List<FuncId>> = old.iter().map(|_| List::new()).collect();
    let mut all: Table<FuncId, Peers> = Table::new();
    for (f, func) in old.iter() {
        let b = &func.body;
        let mut most = Peers::None;
        for &i in b.order.as_slice() {
            let i = &b.insts[i];
            match i.op.names_function() {
                true => callers[FuncId(i.data)].push(f),
                false => most = most.max(of_inst(i, names)),
            }
        }
        all.push(most);
    }
    let mut open: List<FuncId> = old.ids().collect();
    while let Some(f) = open.pop() {
        for &g in &callers[f] {
            if all[g] < all[f] {
                all[g] = all[f];
                open.push(g);
            }
        }
    }
    all
}

/// What an instruction needs that is no call.
fn of_inst(i: &Inst, names: &Names) -> Peers {
    match i.op {
        _ if neighbours::compares(i) => Peers::Neighbours,
        Op::TexFootprint => match Sample::from_bits(i.data).level {
            Level::Implicit | Level::Bias => Peers::Neighbours,
            _ => Peers::None,
        },
        Op::TexSample => Peers::None,
        Op::Asm => of_block(names.get(Name(i.data))),
        Op::Native | Op::NativeRead => Peers::Any,
        // All threads of a scope run these together.
        Op::Barrier | Op::CoopMatStore | Op::CoopMatMap | Op::TensorDecode | Op::TensorStore => {
            Peers::Any
        }
        op if op.effect() == Effect::Cross => Peers::Any,
        _ => Peers::None,
    }
}

/// What the instructions of a `spirv_asm` block need.
fn of_block(text: &str) -> Peers {
    let Some(block) = Block::read(text) else {
        return Peers::Any;
    };
    let lines = block.lines.iter().map(|l| match l.op {
        Opcode::Op(n) => op_row(n.into()).map_or(Peers::Any, |r| of_spirv(r.name)),
        Opcode::Truncate => Peers::None,
    });
    lines.max().unwrap_or_default()
}

/// The same for one of them. A block can use every extension, so only what is known to work alone counts as such.
fn of_spirv(name: &str) -> Peers {
    let starts = |all: &[&str]| all.iter().any(|w| name.starts_with(w));
    let is_sample = starts(&["ImageSample", "ImageSparseSample"]);
    match name {
        _ if is_sample && name.ends_with("ImplicitLod") => Peers::Neighbours,
        "ImageQueryLod" => Peers::Neighbours,
        _ if starts(&["DPd", "Fwidth"]) => Peers::Neighbours,
        _ if is_sample && name.ends_with("ExplicitLod") => Peers::None,
        "ImageFetch" | "ImageSparseFetch" | "ImageRead" | "ImageSparseRead" | "ImageWrite" => {
            Peers::None
        }
        "ImageGather" | "ImageDrefGather" | "ImageSparseGather" | "ImageSparseDrefGather" => {
            Peers::None
        }
        "Image" | "SampledImage" | "ImageSparseTexelsResident" => Peers::None,
        "Load" | "Store" | "AccessChain" | "CopyObject" | "VectorShuffle" => Peers::None,
        "Capability" | "Extension" | "ExtInstImport" | "Decorate" | "Name" => Peers::None,
        "Bitcast" | "FConvert" | "SConvert" | "UConvert" => Peers::None,
        _ if starts(&["Type", "Constant", "Composite", "ImageQuery"]) => Peers::None,
        _ => Peers::Any,
    }
}

impl Rewrite<'_, '_, '_> {
    /// Warns when an instruction needs threads that the branch around it may keep away.
    pub(super) fn warn_of_branch(&mut self, i: &Inst) {
        let needs = match i.op.names_function() {
            true => self.s.needs.of(self.old, self.s.names, FuncId(i.data)),
            false => of_inst(i, self.s.names),
        };
        let (code, what, help) = match needs {
            Peers::None => return,
            Peers::Neighbours => (
                56020,
                "this needs derivatives, which are undefined when neighbouring pixels have chosen different resources",
                "give the level or the gradients, as in 'SampleLevel' and 'SampleGrad', or compute the derivatives before the resource is chosen",
            ),
            Peers::Any => (
                56021,
                "this may need other threads, which do not get here together when they have chosen different resources",
                "make sure that all threads choose the same resource",
            ),
        };
        // Copies of a function, and the instructions of a copied one, come from the same place.
        if self.failed || !self.s.warned.insert((i.loc, code)) {
            return;
        }
        self.s.diags.push(
            Diag::warning(code, Span::at(i.loc, 1), what)
                .here("each resource that can be chosen gets its own copy behind a branch")
                .help(help),
        );
    }
}
