//! Which threads of a compute shader a derivative compares.

use slag_base::{Diag, List, Span, Table};
use slag_ir::*;

/// How the target that a run stands for divides the groups of a program into fours.
///
/// The target looks at how the source writes the sizes, so this has to be made before [`specialize`](crate::specialize) puts numbers in the place of those that the host decides.
/// Made later, it would compare other threads than the target does.
#[derive(Clone, Debug)]
pub struct Division {
    lang: Lang,
    /// For each entry point, what the target does when the source does not say it.
    natural: Table<EntryId, Fours>,
}

impl Division {
    /// For a run in the place of the code for `lang`, or for nobody with [`Lang::Interp`].
    /// That one has the rules of Vulkan, as do targets without derivatives in compute shaders.
    pub fn new<P: Expanded>(m: &Module<P>, lang: Lang) -> Division {
        let natural = |(_, e): (_, &EntryPoint)| Fours::natural(e.threads, lang);
        Division {
            lang,
            natural: m.entries.iter().map(natural).collect(),
        }
    }
    pub fn bytes(&self) -> usize {
        let Division { lang: _, natural } = self;
        natural.bytes()
    }

    /// Whether an instruction compares threads in a compute shader.
    pub(crate) fn compares(&self, i: &Inst) -> bool {
        // GPUs of Apple take the largest level there without a look at other threads.
        let takes_largest = self.lang == Lang::Metal && matches!(i.op, Op::TexSample | Op::TexLod);
        i.has_slopes() && !takes_largest
    }

    /// The fours of a group of this size, or the one diagnostic that the target has for it.
    ///
    /// The place in the diagnostic is `at` when the source says how the group is divided. Otherwise it is missing, and belongs to what needs the fours.
    pub(crate) fn fours(
        &self,
        entry: EntryId,
        written: Option<Fours>,
        threads: [u32; 3],
        at: Span,
    ) -> Result<Fours, List<Diag>> {
        let natural = self.natural[entry];
        if self.lang.is_d3d() && written.is_some_and(|f| f != natural) {
            return Err(List::from([natural.imposed(at)]));
        }
        let (fours, at) = written.map_or((natural, Span::NONE), |f| (f, at));
        match fours.misfit(threads.map(Some), at) {
            Some(d) => Err(List::from([d])),
            None => Ok(fours),
        }
    }
}
