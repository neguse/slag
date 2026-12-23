//! What the stages around geometry and meshes ask of the parameters and attributes of an entry point.

use crate::check::Fx;
use crate::entry::EntryPoint;
use crate::world::*;
use slag_base::{Diag, Name, Text, text};
use slag_ir::{Pass, Stage, Sym, TermId};
use slag_syntax::{DeclId, ModKind, Word};

impl World {
    /// Whether a shader gives a variable outside of functions to the next stage, as `out` says.
    pub(crate) fn is_given(&self, s: Sym) -> bool {
        self.owner(s).is_none() && self.ast_of(s).has(self.syms[s].decl, Word::Out)
    }
    /// Reports parameters that the stage cannot have, and what it lacks.
    pub(crate) fn check_primitives(
        &mut self,
        e: EntryPoint,
        sym: Sym,
        params: &[Param],
    ) -> Res<()> {
        let (mut streams, mut vertices, mut indices) = (false, false, false);
        for p in params {
            let word = self.magic_of(p.ty);
            if let Some(d) = p.decl {
                self.check_mesh_words(sym, d, p)?;
                // A word that does not fit the type has been reported.
                let ast = self.ast_of(sym);
                vertices |= ast.has(d, Word::Vertices);
                indices |= ast.has(d, Word::Indices);
            }
            let (stage, what) = match &*word {
                "outlet vertices" | "outlet indices" | "outlet primitives" => {
                    vertices |= &*word == "outlet vertices";
                    indices |= &*word == "outlet indices";
                    (Stage::Mesh, "a mesh")
                }
                "outlet points" | "outlet lines" | "outlet triangles" => {
                    streams = true;
                    (Stage::Geometry, "a stream of vertices")
                }
                _ => continue,
            };
            if e.stage != stage {
                let (name, shown) = (text!("{}", self.name(p.name)), self.show(p.ty));
                self.diags.push(
                    Diag::error(
                        38050,
                        p.span,
                        text!("the parameter '{name}' of the type '{shown}' cannot be in the '{}' stage", e.stage.name()),
                    )
                    .help(text!("only the '{}' stage makes {what}", stage.name())),
                );
            }
        }
        let name = Text::from(self.sym_name(sym));
        let lacks = |w: &World, attr: Name| w.ast_of(sym).attr(w.syms[sym].decl, attr).is_none();
        let missing = |w: &mut World, code, message: Text, help: &str| {
            let span = w.syms[sym].span;
            w.diags.push(Diag::error(code, span, message).help(help));
        };
        if e.stage == Stage::Geometry {
            if !streams {
                missing(
                    self,
                    38045,
                    text!("the geometry shader '{name}' has no place for its vertices"),
                    "add a parameter such as 'inout TriangleStream<T> stream'",
                );
            }
            if lacks(self, self.attrs.max_vertices) {
                missing(
                    self,
                    38046,
                    text!("the geometry shader '{name}' does not say how many vertices it makes"),
                    "write '[maxvertexcount(N)]' before it",
                );
            }
        }
        if e.stage == Stage::Mesh {
            if lacks(self, self.attrs.output_topology) {
                missing(
                    self,
                    38047,
                    text!("the mesh shader '{name}' does not say what its vertices make"),
                    "write '[outputtopology(\"triangle\")]' before it, or 'line' or 'point' instead of 'triangle'",
                );
            }
            if !(vertices && indices) {
                missing(
                    self,
                    38048,
                    text!(
                        "the mesh shader '{name}' has no place for its vertices, or for their numbers"
                    ),
                    "add parameters such as 'out vertices V v[64]' and 'out indices uint3 t[126]'",
                );
            }
        }
        Ok(())
    }
    /// Checks `vertices`, `indices` and `primitives` before a parameter.
    fn check_mesh_words(&mut self, sym: Sym, d: DeclId, p: &Param) -> Res<()> {
        let ast = self.ast_of(sym);
        let word = |w| matches!(w, Word::Vertices | Word::Indices | Word::Primitives);
        let mut words = ast.mods(d).iter().filter_map(|m| match m.kind {
            ModKind::Word(w) if word(w) => Some((w, m.span)),
            _ => None,
        });
        let Some((word, at)) = words.next() else {
            return Ok(());
        };
        let word = word.text();
        let name = text!("{}", self.name(p.name));
        if !self.magic_of(p.ty).starts_with("outlet ") {
            let (code, message) = match self.is_unsized_array(p.ty) {
                true => (
                    54003,
                    text!("the array '{name}' of a mesh shader needs a length"),
                ),
                false if p.ty.is_error() => return Ok(()),
                false => (
                    54002,
                    text!("'{word}' stands before '{name}', which is no array"),
                ),
            };
            self.diags.push(
                Diag::error(code, p.span, message)
                    .help("write the most that a group can make, as in 'out vertices V v[64]'"),
            );
            return Ok(());
        }
        if !matches!(crate::query::pass_of(ast.mods(d)), Pass::Out) {
            self.diags.push(
                Diag::warning(
                    54001,
                    p.span,
                    text!("'{name}' is an output of the mesh shader, but it has no 'out'"),
                )
                .help(text!("write 'out {word}'")),
            );
        }
        let own = match ast.decls[d].ty {
            Some(e) => Fx::for_decl(self, sym)?.value_type(e)?,
            None => TermId::ERROR,
        };
        if self.magic_of(own).starts_with("outlet ") {
            self.diags.push(
                Diag::warning(
                    54004,
                    at,
                    text!("'{word}' says what the type of the parameter says already"),
                )
                .help("remove the word"),
            );
        }
        Ok(())
    }
    /// The word by which the compiler knows a type of the library, or nothing.
    fn magic_of(&self, t: TermId) -> Text {
        let magic = match self.head_read(t) {
            Some((sym, _)) => self.magic.get(&sym),
            None => None,
        };
        magic.map_or_else(Text::new, |&m| self.name(m).into())
    }
}
