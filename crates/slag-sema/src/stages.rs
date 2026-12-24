//! What the stages around geometry and meshes ask of the parameters and attributes of an entry point.

use crate::check::Fx;
use crate::entry::EntryPoint;
use crate::world::*;
use slag_base::{Diag, Name, Text, text};
use slag_ir::{Pass, Stage, Sym, TermId};
use slag_syntax::{Ast, DeclId, DeclKind, ModKind, Modifier, Word};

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
        let ast = self.ast_of(sym);
        for p in params {
            let word = self.magic_of(p.ty);
            if let Some(d) = p.decl {
                self.check_outlet(sym, &ast, d, p.ty)?;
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
    /// Checks the parameters of a function to which a mesh shader gives its outputs.
    ///
    /// Those of an entry point are checked with everything else that its stage needs.
    pub(crate) fn check_outlets(&mut self, s: Sym, sig: SigId) -> Res<()> {
        if self.implied_stage(s).is_some() {
            return Ok(());
        }
        let ast = self.ast_of(s);
        for k in 0..self.sig_table[sig].params.len() {
            let p = &self.sig_table[sig].params[k];
            if let (Some(d), ty) = (p.decl, p.ty) {
                self.check_outlet(s, &ast, d, ty)?;
            }
        }
        Ok(())
    }
    /// Checks a declaration in `ast` that `s` is or contains.
    pub(crate) fn check_outlet(&mut self, s: Sym, ast: &Ast, d: DeclId, ty: TermId) -> Res<()> {
        let Some(m) = self.check_mesh_words(ast, d, ty) else {
            return Ok(());
        };
        let own = match ast.decls[d].ty {
            Some(e) => Fx::for_decl(self, s)?.value_type(e)?,
            None => TermId::ERROR,
        };
        if self.magic_of(own).starts_with("outlet ") {
            let word = text!("{}", self.name(m.name));
            self.diags.push(
                Diag::warning(
                    54004,
                    m.span,
                    text!(
                        "'{word}' says what the type of '{}' says already",
                        self.name(ast.decls[d].name)
                    ),
                )
                .help("remove the word"),
            );
        }
        Ok(())
    }
    /// Checks `vertices`, `indices` and `primitives` before a variable of the type `ty`, and returns the word if it means something there.
    pub(crate) fn check_mesh_words(
        &mut self,
        ast: &Ast,
        d: DeclId,
        ty: TermId,
    ) -> Option<Modifier> {
        let is_word = |m: &&Modifier| {
            use Word::*;
            matches!(m.kind, ModKind::Word(Vertices | Indices | Primitives))
        };
        let m = *ast.mods(d).iter().find(is_word)?;
        let (word, span) = (text!("{}", self.name(m.name)), ast.decls[d].name_span);
        let name = text!("{}", self.name(ast.decls[d].name));
        let is_param = ast.decls[d].kind == DeclKind::Param;
        if !matches!(crate::query::pass_of(ast.mods(d)), Pass::Out) {
            let (what, help) = match is_param {
                true => (
                    text!("'{name}' is an output of the mesh shader, but it has no 'out'"),
                    text!("write 'out {word}'"),
                ),
                false => (
                    text!("'{word}' is for the outputs of a mesh shader, which are parameters"),
                    text!("remove it"),
                ),
            };
            self.diags.push(Diag::warning(54001, span, what).help(help));
        }
        if self.magic_of(ty).starts_with("outlet ") {
            return Some(m);
        }
        // Every array has become one of the types of the library, except for one without a length.
        let (code, message) = match self.as_array(ty).is_some() {
            true => (
                54003,
                text!("the array '{name}' of a mesh shader needs a length"),
            ),
            false if ty.is_error() => return None,
            false => (
                54002,
                text!("'{word}' stands before '{name}', which is no array"),
            ),
        };
        let help = match is_param {
            true => "write the most that a group can make, as in 'out vertices V v[64]'",
            false => "remove the word",
        };
        self.diags.push(Diag::error(code, span, message).help(help));
        None
    }
    /// The word by which the compiler knows a type of the library, or nothing.
    pub(crate) fn magic_of(&self, t: TermId) -> Text {
        let magic = match self.head_read(t) {
            Some((sym, _)) => self.magic.get(&sym),
            None => None,
        };
        magic.map_or_else(Text::new, |&m| self.name(m).into())
    }
}
