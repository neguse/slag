//! Which threads of a compute shader are compared with each other.

use slag_base::{Diag, List, Span, Table};
use slag_ir::*;

/// How the groups of a program are divided into fours.
///
/// In the place of a target this comes from the code of the target, and not from the program that runs.
/// The code has lost the instructions that nobody needs, and the target divides a group by what is left.
///
/// The sizes count as the source writes them, so this has to be made before [`specialize`](crate::specialize) puts numbers in the place of those that the host decides.
/// Made later, it would compare other threads than the target does.
#[derive(Clone, Debug)]
pub struct Division {
    lang: Lang,
    fours: Table<EntryId, Fours>,
}

impl Division {
    /// For a run in the place of the code for `lang`. `fours` is what [`Divided::in_code`] says about each entry point in that code.
    pub fn of_code(lang: Lang, fours: Table<EntryId, Fours>) -> Division {
        Division { lang, fours }
    }
    /// For a run in nobody's place. As in Vulkan, a derivative divides the group by its shape when the source does not say it.
    pub fn own<P: Expanded>(m: &Module<P>) -> Division {
        let of = |(_, e): (_, &EntryPoint)| {
            let (funcs, _) = m.reached([e.func]);
            let mut bodies = funcs.iter().map(|&f| &m.funcs[f].body);
            let has_slopes = bodies.any(|b| b.insts.iter().any(|(_, i)| i.has_slopes()));
            let by_shape = || Fours::natural(e.threads, Lang::Interp);
            let named = e.setup.fours.named();
            named
                .or_else(|| has_slopes.then(by_shape))
                .unwrap_or(Fours::Rows)
        };
        Division::of_code(Lang::Interp, m.entries.iter().map(of).collect())
    }
    pub fn bytes(&self) -> usize {
        let Division { lang: _, fours } = self;
        fours.bytes()
    }

    /// Whether an instruction needs the difference to other threads of a compute shader, so that it cannot run where a group has no fours.
    pub(crate) fn compares(&self, i: &Inst) -> bool {
        // GPUs of Apple take the largest level there without a look at other threads.
        let takes_largest = self.lang == Lang::Metal && matches!(i.op, Op::TexSample | Op::TexLod);
        i.has_slopes() && !takes_largest
    }

    /// The fours of a group of this size, or the one diagnostic that says why it has none.
    ///
    /// `at` is where the source says how the group is divided. When it does not, the place is missing, and belongs to what needs the fours.
    pub(crate) fn fours(
        &self,
        entry: EntryId,
        threads: [u32; 3],
        at: Span,
    ) -> Result<Fours, List<Diag>> {
        let fours = self.fours[entry];
        match fours.misfit(threads.map(Some), at) {
            Some(d) => Err(List::from([d])),
            None => Ok(fours),
        }
    }
}
