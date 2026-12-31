//! Which threads of a compute shader are compared with each other.

use slag_base::{Diag, List, Span, Table};
use slag_ir::*;

/// How the groups of a program are divided into fours.
///
/// The interpreter does not find this out from the instructions of the program.
/// The code of a target has lost the instructions that nobody needs, and the target divides a group by what is left.
///
/// The sizes count as the source writes them, so this has to be made before [`specialize`](crate::specialize) puts numbers in the place of those that the host decides.
/// Made later, it would compare other threads than the target does.
#[derive(Clone, Debug)]
pub struct Division {
    lang: Lang,
    fours: Table<EntryId, Fours>,
}

impl Division {
    /// For a run in the place of the code for `lang`, which divides the group of each entry point in this way.
    pub fn of_code(lang: Lang, fours: Table<EntryId, Fours>) -> Division {
        Division { lang, fours }
    }
    /// For a run in nobody's place.
    pub fn own<P: Expanded>(m: &Module<P>) -> Division {
        Division::of_code(Lang::Interp, Fours::of_module(m, Lang::Interp))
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
