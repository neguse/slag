//! Library functions that ask something about types, which has an answer only when all types are known.
//!
//! The library marks them with `[__magic("...")]`. The answers are constants, so a branch on one of them
//! keeps only the side that makes sense for the types.

use crate::bits::Order;
use crate::func::{Copying, Replace};
use crate::types::has_number;
use slag_base::List;
use slag_ir::*;
use slag_sema::Kind;

impl Replace<'_> {
    /// The value that a call of a library function stands for, if the function is one of those that this file answers.
    ///
    /// `func` is the function with its arguments for types, `to` the type of the result.
    pub(crate) fn answer(
        &mut self,
        c: &mut Copying<'_>,
        magic: &str,
        func: TermId,
        args: &[Val],
        to: TypeId,
    ) -> Option<Val> {
        let mut words = magic.split(' ');
        let (word, detail) = (words.next()?, words.next().unwrap_or(""));
        let types = match self.w.terms.get(func) {
            Term::Ref { args, .. } => List::from(self.w.terms.list(args)),
            _ => List::new(),
        };
        let c = match word {
            "is" => {
                let yes = self.is(*types.first()?, detail)?;
                self.x
                    .module
                    .consts
                    .add(Const::Scalar(Scalar::Bool, yes as u64))
            }
            "encodable" | "is_resource" | "is_number" => {
                let t = self.known_type(*types.first()?);
                let t = self.x.module.types.get(t);
                let yes = match word {
                    "encodable" => has_number(t),
                    "is_resource" => t.is_resource(),
                    _ => matches!(t, Type::Scalar(_)),
                };
                self.x
                    .module
                    .consts
                    .add(Const::Scalar(Scalar::Bool, yes as u64))
            }
            "same_type" => {
                let (a, b) = (self.w.norm(*types.first()?), self.w.norm(*types.get(1)?));
                let (a, b) = (self.caught(a)?, self.caught(b)?);
                let same = self.w.same_type(a, b);
                self.x
                    .module
                    .consts
                    .add(Const::Scalar(Scalar::Bool, same as u64))
            }
            "coop_products" => {
                self.x.uses_target = true;
                let program = &self.x.program;
                // No shader model has both nodes and these instructions.
                let has_nodes = program.entries.iter().any(|e| e.stage == Stage::Node);
                let matrix = MatrixPlace::from_name(detail)?;
                let yes = !has_nodes && program.target.platform.has_coop_products(matrix);
                self.x
                    .module
                    .consts
                    .add(Const::Scalar(Scalar::Bool, yes as u64))
            }
            // Without this the variable that an `out` parameter stands for would lose its value.
            "nothing" | "undefined" => return Some(self.undefined(to)),
            "zero" => {
                if self.x.module.has_resource(to) {
                    self.x.unsupported(
                        self.w,
                        "a texture, sampler or buffer that nobody chose",
                        "choose one on every way that leads here",
                    );
                    return Some(self.undefined(to));
                }
                self.x.zero(to)
            }
            "same_value" => {
                let v = *args.first()?;
                if self.val_type(c, v) == to {
                    return Some(v);
                }
                if let Some(address) = self.first_element(c, v, to) {
                    return Some(address);
                }
                self.x.unsupported(
                    self.w,
                    "a value of one type in the place of another type",
                    "convert the value to the other type",
                );
                return Some(self.undefined(to));
            }
            // Handles are not the same bits in the same type for every target.
            "same_bits" => {
                let v = *args.first()?;
                return Some(match self.val_type(c, v) == to {
                    true => v,
                    false => self.cast_bits(c, v, to, Order::Rows),
                });
            }
            _ => return None,
        };
        Some(Val::constant(c))
    }
    fn known_type(&mut self, t: TermId) -> TypeId {
        let r = self.x.ty(self.w, t);
        self.caught(r).unwrap_or(TypeId(0))
    }
    pub(crate) fn undefined(&mut self, t: TypeId) -> Val {
        Val::constant(self.x.module.consts.add(Const::Undef(t)))
    }
    /// Whether the elements of a type are of a kind. Only `vector` asks for the type as a whole.
    ///
    /// The type as the source names it decides, because the program has no vectors of one component any more.
    fn is(&mut self, t: TermId, kind: &str) -> Option<bool> {
        let t = self.w.norm(t);
        let mut t = self.caught(t)?;
        if let Term::Ref { sym, args } = self.w.terms.get(t) {
            let head = self.magic(sym);
            if kind == "vector" {
                return Some(head == "vector");
            }
            if head == "vector" || head == "matrix" {
                let elem = self.w.norm(*self.w.terms.list(args).first()?);
                t = self.caught(elem)?;
            } else if self.w.kind(sym) == Kind::Enum {
                let tag = self.w.tag_type(sym);
                t = self.caught(tag)?;
            }
        }
        let Term::Scalar(s) = self.w.terms.get(t) else {
            return Some(false);
        };
        Some(match kind {
            "bool" => s == Scalar::Bool,
            "int" => s.is_int(),
            "signed" => s.is_signed(),
            "unsigned" => s.is_unsigned(),
            "floating" => s.is_float(),
            exact => s.name() == exact,
        })
    }
}
