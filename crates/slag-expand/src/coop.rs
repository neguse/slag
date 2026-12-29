//! Cooperative matrices, tensors, and instructions that call a function for each number of a matrix.

use crate::disputed::is_own;
use crate::func::{Copying, Replace};
use crate::types::MAX_COOP;
use crate::{Expansion, Instance};
use slag_base::{Diag, List, Set, Span, text};
use slag_ir::*;
use slag_sema::{ParamKind, Res, World};

/// A function that an instruction calls for each number of a matrix.
pub(crate) struct Mapped {
    func: FuncId,
    /// The types of the values that the instruction has, among them those that it gives the function each time.
    given: List<TypeId>,
    at: Span,
}

impl Mapped {
    pub fn given(&self) -> &List<TypeId> {
        &self.given
    }
}

impl Expansion {
    /// Reports the functions that take a resource along, which SPIR-V has no way to give them.
    pub(crate) fn report_mapped(&mut self, w: &mut World) {
        for m in core::mem::take(&mut self.mapped) {
            if !m.given.iter().any(|&t| self.holds_handle(t)) {
                continue;
            }
            w.report_once(
                Diag::error(
                    51701,
                    self.first_own(w, m.func).unwrap_or(m.at),
                    "the function that `MapElement` calls for each number cannot take a resource along",
                )
                .here("something among the values of this function is or holds a resource")
                .note(m.at, "it is given to `MapElement` here")
                .help("read what the function needs from the resource before the call, and use that value in the function"),
            );
        }
    }
    /// Where the program has the function that one of the library calls.
    fn first_own(&self, w: &World, mut f: FuncId) -> Option<Span> {
        let mut seen = Set::new();
        while seen.insert(f) {
            let Func { span, body, .. } = &self.module.funcs[f];
            if is_own(w, span.start) {
                return Some(*span);
            }
            let calls = body.order.as_slice().iter().map(|&i| &body.insts[i]);
            f = FuncId(calls.into_iter().find(|i| i.op == Op::Call)?.data);
        }
        None
    }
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
                self.unsupported(w, what, text!("write a number from 1 to {MAX_COOP}"));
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
                self.unsupported(
                    w,
                    "a cooperative matrix of this scope",
                    "write a value of 'MemoryScope', such as 'MemoryScope.Workgroup'",
                );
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
                "name each dimension once, counted from 0",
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
                self.unsupported(
                    w,
                    text!("a tensor of {n} dimensions"),
                    "write a number from 1 to 5",
                );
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
        if op == Op::CoopMatMap {
            let given = args.iter().map(|&a| self.val_type(c, a)).collect();
            let at = self.x.at;
            self.x.mapped.push(Mapped { func: f, given, at });
        }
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
