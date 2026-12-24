//! The rules for instructions on cooperative matrices and on layouts of tensors.

use super::Verifier;
use crate::body::*;
use crate::coop::{TENSOR_DIMS, TensorPart};
use crate::module::*;
use crate::op::*;
use crate::types::*;
use slag_base::{List, list};

/// A cooperative matrix type taken apart.
#[derive(Clone, Copy, PartialEq)]
struct Mat {
    scalar: Scalar,
    size: (u32, u32),
    scope: Scope,
}

impl Mat {
    fn turned(self) -> Mat {
        Mat {
            size: (self.size.1, self.size.0),
            ..self
        }
    }
}

impl<P: Expanded> Verifier<'_, P> {
    fn mat(&self, t: TypeId) -> Option<Mat> {
        match self.m.ty(t) {
            Type::CoopMat {
                scalar,
                rows,
                cols,
                scope,
                ..
            } => Some(Mat {
                scalar,
                size: (rows, cols),
                scope,
            }),
            _ => None,
        }
    }
    /// The number of dimensions of a layout, and whether the view after it is fine, if there is one.
    fn is_layout(&self, all: &[TypeId]) -> Option<u8> {
        let (Type::TensorLayout { dims, .. }, rest) = (self.m.ty(*all.first()?), &all[1..]) else {
            return None;
        };
        let is_view = |t: &TypeId| matches!(self.m.ty(*t), Type::TensorView { .. });
        (rest.len() <= 1 && rest.iter().all(is_view)).then_some(dims)
    }
    /// The types of the parameters and of the result of a function.
    fn signature(&self, func: u32) -> Option<(List<TypeId>, TypeId)> {
        let f = self.m.funcs.get(FuncId(func))?;
        let params = f.body.params().iter().map(|v| f.body.values[v]);
        Some((params.collect(), f.result))
    }
    pub(super) fn matrix(&mut self, i: &Inst, args: &[TypeId], results: &[TypeId]) -> Option<bool> {
        let [uint, uint2] = [1, 2].map(|n| self.m.types.vector(Scalar::U32, n));
        let one = |n: usize| args.len() == n && results.len() == 1;
        // A place, an element, the distance between lines, and their order.
        let is_way = |v: &Self, written: bool| {
            args.len() >= 4
                && v.is_place(args[0], written)
                && args[1..4].iter().all(|&t| v.is_index(t))
        };
        let numbers = |v: &mut Self, t: TypeId| {
            let scalar = v.mat(t)?.scalar;
            Some(v.m.types.scalar(scalar))
        };
        Some(match i.op {
            Op::CoopMatLoad => one(4) && is_way(self, false) && self.mat(results[0]).is_some(),
            Op::CoopMatStore => {
                args.len() == 5
                    && results.is_empty()
                    && is_way(self, true)
                    && self.mat(args[4]).is_some()
            }
            Op::CoopMatMulAdd => {
                if !one(3) {
                    return Some(false);
                }
                let [a, b, c, r] = [args[0], args[1], args[2], results[0]].map(|t| self.mat(t));
                let (a, b, c, r) = (a?, b?, c?, r?);
                a.size.1 == b.size.0
                    && (a.size.0, b.size.1) == c.size
                    && c.size == r.size
                    && [b, c, r].iter().all(|m| m.scope == a.scope)
            }
            Op::CoopMatLength => one(1) && self.mat(args[0]).is_some() && results[0] == uint,
            Op::CoopMatTranspose => {
                one(1)
                    && self
                        .mat(args[0])
                        .is_some_and(|m| self.mat(results[0]) == Some(m.turned()))
            }
            Op::CoopMatReduce => {
                let (from, to) = (self.mat(*args.first()?)?, self.mat(*results.first()?)?);
                let elem = numbers(self, args[0])?;
                let (params, result) = self.signature(i.data)?;
                one(2)
                    && self.is_index(args[1])
                    && (from.scalar, from.scope) == (to.scalar, to.scope)
                    && params[..] == [elem, elem]
                    && result == elem
            }
            Op::CoopMatMap => {
                let first = self.mat(*args.first()?)?;
                let mut wanted = list![uint, uint];
                for &t in args {
                    let along = self
                        .mat(t)
                        .filter(|m| (m.size, m.scope) == (first.size, first.scope));
                    wanted.push(match along {
                        Some(_) => numbers(self, t)?,
                        None => t,
                    });
                }
                let (params, result) = self.signature(i.data)?;
                results == [args[0]] && params == wanted && result == wanted[2]
            }
            Op::CoopMatElem => {
                one(3)
                    && results[0] == numbers(self, args[0])?
                    && args[1..].iter().all(|&t| self.is_index(t))
            }
            Op::CoopMatPlace => {
                one(2)
                    && self.mat(args[0]).is_some()
                    && self.is_index(args[1])
                    && results[0] == uint2
            }
            Op::TensorNew => {
                let made = self.m.ty(*results.first()?);
                one(0) && matches!(made, Type::TensorLayout { .. } | Type::TensorView { .. })
            }
            Op::TensorSet => {
                let part = TensorPart::from_bits(i.data);
                let (dims, fits) = match self.m.ty(*args.first()?) {
                    Type::TensorLayout { dims, .. } => (dims, part != TensorPart::Clip),
                    Type::TensorView { dims, .. } => (dims, part.is_of_view()),
                    _ => return Some(false),
                };
                fits && results == [args[0]]
                    && args.len() == 1 + part.count(dims)
                    && args[1..].iter().all(|&t| self.is_index(t))
            }
            Op::TensorLoad | Op::TensorDecode | Op::TensorStore => {
                let (Some(tensor), true) = (args.get(3..), args.len() >= 4) else {
                    return Some(false);
                };
                let dims = self.is_layout(tensor)?;
                let is_store = i.op == Op::TensorStore;
                let result: &[TypeId] = if is_store { &[] } else { &args[2..3] };
                let decodes = i.op != Op::TensorDecode || {
                    let list = self.m.types.array(uint, dims as u32);
                    let (params, result) = self.signature(i.data)?;
                    matches!(params[..], [p, a, b] if self.is_pointer(p) && (a, b) == (list, list))
                        && result == numbers(self, args[2])?
                };
                self.is_place(args[0], is_store)
                    && self.is_index(args[1])
                    && self.mat(args[2]).is_some()
                    && results == result
                    && decodes
            }
            Op::TensorPlace => {
                let (tensor, place) = args.split_at_checked(args.len().checked_sub(3)?)?;
                let dims = self.is_layout(tensor)?;
                let list = self.m.types.array(uint, dims as u32);
                let (&outside, first) = results.split_last()?;
                place.iter().all(|&t| self.is_index(t))
                    && first == [uint, uint, list, list]
                    && matches!(self.m.types.get(outside), Type::Scalar(_))
            }
            _ => false,
        })
    }
    /// Whether the numbers of such a type make sense.
    pub(super) fn tensor_type(&mut self, t: Type) {
        let ok = match t {
            Type::TensorLayout { dims, .. } => (1..=TENSOR_DIMS).contains(&(dims as usize)),
            Type::TensorView { dims, order, .. } => {
                let n = dims as usize;
                (1..=TENSOR_DIMS).contains(&n) && (0..dims).all(|d| order[..n].contains(&d))
            }
            _ => true,
        };
        self.check(ok, || slag_base::text!("wrong dimensions of a tensor"));
    }
}
