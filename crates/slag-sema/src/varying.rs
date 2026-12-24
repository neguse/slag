//! Which types can go from one stage to the next.
//!
//! Upstream also refuses vectors of `bool`, matrices of integers and structs with a base when it writes SPIR-V.
//! They have a place there, so only what no target can pass is reported.

use crate::entry::EntryPoint;
use crate::world::*;
use slag_base::{Diag, List, Set, Span, Text, text};
use slag_ir::{Scalar, Stage, Sym, TermId};
use slag_syntax::Word;

/// How many parts of a value are looked at. Another check reports values with so many parts.
const MOST: usize = 1000;

/// The number of the message about a type that cannot go from one stage to the next.
pub const UNFIT_TYPE: u32 = 38050;

/// Why a value of a type cannot go to another stage.
struct Barred {
    ty: TermId,
    why: Text,
    help: Text,
}

impl World {
    /// Reports parameters and results of an entry point with types that no stage can receive or give.
    pub(crate) fn check_varying(&mut self, e: EntryPoint, sym: Sym, sig: &Sig) -> Res<()> {
        let ast = self.ast_of(sym);
        for p in &sig.params {
            let is_node = self.node_kind(p.ty).is_some();
            let is_uniform = !is_node && p.decl.is_some_and(|d| ast.has(d, Word::Uniform));
            let is_fine = is_uniform || is_node && e.stage == Stage::Node;
            if !is_fine && !p.ty.is_error() {
                let what = text!("the parameter '{}'", self.name(p.name));
                self.check_exchange(e.stage, &what, p.span, p.ty)?;
            }
        }
        let at = self.syms[sym].span;
        self.check_exchange(e.stage, "the result", at, sig.result)
    }
    fn check_exchange(&mut self, stage: Stage, what: &str, at: Span, ty: TermId) -> Res<()> {
        let Some(found) = self.barred(stage, ty)? else {
            return Ok(());
        };
        let shown = self.show(found.ty);
        let holds = match found.ty == ty {
            true => text!("of the type '{shown}'"),
            false => text!("with a value of the type '{shown}'"),
        };
        self.diags.push(
            Diag::error(
                UNFIT_TYPE,
                at,
                text!(
                    "{what} {holds} cannot be in the '{}' stage{}",
                    stage.name(),
                    found.why
                ),
            )
            .help(found.help),
        );
        Ok(())
    }
    /// The first part of a type that cannot be passed.
    fn barred(&mut self, stage: Stage, ty: TermId) -> Res<Option<Barred>> {
        let mut todo = List::from([ty]);
        let mut seen = Set::new();
        while let Some(ty) = todo.pop() {
            if !seen.insert(ty) {
                continue;
            }
            if seen.len() > MOST {
                return Ok(None);
            }
            let ty = self.without_condition(ty);
            if let Some((elem, _)) = self.as_array(ty) {
                todo.push(elem);
                continue;
            }
            if let Some((why, help)) = self.why_barred(stage, ty) {
                return Ok(Some(Barred { ty, why, help }));
            }
            let Some((sym, args)) = self.head(ty) else {
                continue;
            };
            if self.magic_of(ty).starts_with("outlet ") {
                todo.extend(self.first_type(ty));
                continue;
            }
            if self.kind(sym) != Kind::Struct || self.magic.contains_key(&sym) {
                continue;
            }
            for f in self.written_fields(sym).into_iter().rev() {
                let ty = self.type_of(f)?;
                todo.push(self.fill(ty, args)?);
            }
        }
        Ok(None)
    }
    fn why_barred(&mut self, stage: Stage, ty: TermId) -> Option<(Text, Text)> {
        if self.node_kind(ty).is_some() {
            let help = match stage {
                Stage::Node => "write a parameter of this type itself",
                _ => "only a function with '[shader(\"node\")]' has such parameters",
            };
            return Some((Text::new(), text!("{help}")));
        }
        if matches!(
            stage,
            Stage::Compute | Stage::RayGeneration | Stage::Amplification | Stage::Node
        ) {
            // The host sets the parameters of these stages.
            return None;
        }
        // The other stages exchange values in memory, where these types have a place.
        let has_locations = matches!(
            stage,
            Stage::Vertex
                | Stage::Fragment
                | Stage::Geometry
                | Stage::Hull
                | Stage::Domain
                | Stage::Mesh
        );
        if has_locations && let Some([_, rows, columns, _]) = self.as_matrix(ty) {
            let fits = |t| self.terms.as_int(t).is_none_or(|n| (1..=4).contains(&n));
            return (!fits(rows) || !fits(columns)).then(|| {
                (
                    text!(", because it has more than 4 rows or columns, or none"),
                    text!("pass an array of vectors"),
                )
            });
        }
        let word = self.magic_of(ty);
        match &*word {
            "outlet vertices" | "outlet indices" | "outlet primitives" if stage != Stage::Mesh => {
                Some((Text::new(), text!("only the 'mesh' stage makes a mesh")))
            }
            "outlet points" | "outlet lines" | "outlet triangles" if stage != Stage::Geometry => {
                Some((
                    Text::new(),
                    text!("only the 'geometry' stage makes a stream of vertices"),
                ))
            }
            "outlet indices" => {
                let elem = self.first_type(ty)?;
                let is_index = elem == TermId::scalar(Scalar::U32)
                    || self.as_vector(elem).is_some_and(|(e, n)| {
                        e == TermId::scalar(Scalar::U32)
                            && matches!(self.terms.as_int(n), Some(2 | 3))
                    });
                (!is_index && !self.terms.has_error(elem)).then(|| {
                    (
                        text!(", because its elements are not the numbers of vertices"),
                        text!("use 'uint' for points, 'uint2' for lines or 'uint3' for triangles"),
                    )
                })
            }
            "pair" | "ptr_pair" => Some((
                text!(", because it is a value together with its derivative"),
                text!("pass the value '.p' and the derivative '.d' on their own"),
            )),
            "atomic" => Some((
                text!(", because it is a place in memory that several threads change"),
                text!("pass the number that it holds"),
            )),
            "coopvec" | "coopmat" if has_locations => Some((
                text!(", because it exists only while a shader runs"),
                text!("pass a vector or an array"),
            )),
            _ => None,
        }
    }
}
