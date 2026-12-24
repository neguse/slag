//! Cooperative matrices, tensors, and instructions that call a function for each number of a matrix.

use crate::func::{Copying, Replace};
use crate::types::MAX_COOP;
use crate::{Expansion, Instance};
use slag_base::{List, text};
use slag_ir::*;
use slag_sema::{ParamKind, Res, World};

impl Expansion {
    /// The type for the generic arguments of `CoopMat`.
    pub(crate) fn matrix_type(
        &mut self,
        w: &mut World,
        scalar: Scalar,
        args: &[TermId],
    ) -> Res<Type> {
        let mut number = |k: usize| self.number(w, args.get(k).copied());
        let (scope, rows, cols, usage) = (number(1)?, number(2)?, number(3)?, number(4)?);
        let mut size = |n: i64| match u32::try_from(n) {
            Ok(n @ 1..=MAX_COOP) => n,
            _ => {
                let what = text!("a cooperative matrix with {n} rows or columns");
                self.unsupported(w, what);
                1
            }
        };
        let (rows, cols) = (size(rows), size(cols));
        // The library numbers the scopes like SPIR-V does.
        let scope = match scope {
            1 => Scope::Device,
            2 => Scope::Workgroup,
            3 => Scope::Subgroup,
            4 => Scope::Invocation,
            5 => Scope::QueueFamily,
            _ => {
                self.unsupported(w, "a cooperative matrix of this scope");
                Scope::Subgroup
            }
        };
        let usage = usize::try_from(usage).ok();
        let usage = usage.and_then(|k| MatrixUse::ALL.get(k).copied());
        Ok(Type::CoopMat {
            scalar,
            rows,
            cols,
            usage: usage.unwrap_or(MatrixUse::Sum),
            scope,
        })
    }
    /// The type for the generic arguments of `TensorLayout`.
    pub(crate) fn layout_type(&mut self, w: &mut World, args: &[TermId]) -> Res<Type> {
        let dims = self.dimensions(w, args)?;
        let clamp = self.number(w, args.get(1).copied())?;
        let clamp = usize::try_from(clamp).ok();
        let clamp = clamp.and_then(|k| TensorClamp::ALL.get(k).copied());
        Ok(Type::TensorLayout {
            dims,
            clamp: clamp.unwrap_or(TensorClamp::Undefined),
        })
    }
    /// The type for the generic arguments of `TensorView`.
    pub(crate) fn view_type(&mut self, w: &mut World, args: &[TermId]) -> Res<Type> {
        let dims = self.dimensions(w, args)?;
        let sized = self.number(w, args.get(1).copied())? != 0;
        let mut order = [0; TENSOR_DIMS];
        let mut seen = 0u32;
        for (k, to) in order.iter_mut().enumerate().take(dims as usize) {
            let n = self.number(w, args.get(2 + k).copied())?;
            *to = n.clamp(0, u8::MAX as i64) as u8;
            seen |= 1u32.checked_shl(*to as u32).unwrap_or(0);
        }
        // Each number of the matrix needs a place of its own.
        if seen != (1 << dims) - 1 {
            self.unsupported(
                w,
                text!("a tensor view that does not name each of its {dims} dimensions once"),
            );
            order = core::array::from_fn(|k| if k < dims as usize { k as u8 } else { 0 });
        }
        Ok(Type::TensorView { dims, sized, order })
    }
    fn dimensions(&mut self, w: &mut World, args: &[TermId]) -> Res<u8> {
        let n = self.number(w, args.first().copied())?;
        Ok(match n {
            1..=5 => n as u8,
            _ => {
                self.unsupported(w, text!("a tensor of {n} dimensions"));
                1
            }
        })
    }
}

impl Replace<'_> {
    /// Makes an instruction of a call that gives it a function, which the instruction names in its data.
    pub(crate) fn instruction_with_function(
        &mut self,
        c: &mut Copying<'_>,
        id: InstId,
        op: Op,
        func: TermId,
        args: List<Val>,
        results: List<TypeId>,
    ) {
        let r = self.function_given(func);
        let Some(Some(f)) = self.caught(r) else {
            self.give_nothing(c, id);
            return;
        };
        let args = self.one_by_one(c, id, args);
        let new = c.out.emit(op, f.0, &args, &results);
        let given = c.src.insts[id].results;
        for (o, n) in given.iter().zip(c.out.results(new).iter()) {
            c.map(o, Val::value(n));
        }
    }
    /// The function among the generic arguments of a call. `None` when nobody knows which one it is, which has been reported.
    fn function_given(&mut self, func: TermId) -> Res<Option<FuncId>> {
        let Term::Ref { sym, args } = self.w.terms.get(func) else {
            return Ok(None);
        };
        self.x.check_functions(self.w, sym, args)?;
        let g = self.w.generics(sym)?;
        let params = &self.w.generics_table[g].params;
        let at = params.iter().position(|p| p.kind == ParamKind::Func);
        let given = at.and_then(|k| self.w.terms.list(args).get(k).copied());
        let Some(f @ Term::Ref { sym, args }) = given.map(|t| self.w.terms.get(t)) else {
            return Ok(None);
        };
        let sig = self.w.sig(sym)?;
        let sig = self.w.fill_sig(sig, args)?;
        // The instruction gives addresses, whose kind of memory only the type of the parameter says.
        let mut spaces = List::new();
        for p in &sig.params {
            let ty = self.x.ty(self.w, p.ty)?;
            if let Type::Ptr { space, .. } = self.x.module.types.get(ty) {
                spaces.push(space);
            }
        }
        let f = self.w.terms.add(f);
        let f = self.x.instance(self.w, Instance::new(f, spaces))?;
        Ok(Some(self.without_packs(&sig, f)?))
    }
}
