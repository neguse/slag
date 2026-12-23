//! What a pass over bodies has to know about types and constants.
//!
//! The forms of the IR keep types and constants in different tables.
//! A pass that only rearranges code asks its questions here, so it runs on every form.

use crate::fold;
use slag_base::{List, Table};
use slag_ir::*;

/// How a type is built.
#[derive(Clone, PartialEq, Debug)]
pub enum Shape<T> {
    Scalar,
    /// The type of a component and their number.
    Vector(T, u32),
    /// The type of a row and their number.
    Matrix(T, u32),
    Array(T, u32),
    Struct(List<T>),
    /// Taken apart by nothing.
    Other,
}

pub trait Facts<P: Phase> {
    fn shape(&mut self, ty: P::Ty) -> Shape<P::Ty>;
    /// The type of a constant operand.
    fn const_ty(&mut self, v: Val) -> P::Ty;
    fn pointee(&mut self, ptr: P::Ty) -> P::Ty;
    /// The type of the address of a variable.
    fn local(&mut self, to: P::Ty) -> P::Ty;
    fn uint_ty(&mut self) -> P::Ty;
    fn bool_ty(&mut self) -> P::Ty;
    /// A vector with components of type `scalar`, or the scalar itself for one component.
    fn vector(&mut self, scalar: P::Ty, n: u32) -> P::Ty;
    fn uint(&mut self, n: u32) -> Val;
    fn undef(&mut self, ty: P::Ty) -> Val;
    fn is_undef(&self, v: Val) -> bool;
    /// The bits that all components of a constant have in common, with the kind of number.
    fn every(&self, v: Val) -> Option<(Scalar, u64)>;
    /// Whether the type contains something that the host binds.
    fn has_resource(&self, ty: P::Ty) -> bool;
    /// The value of an instruction, if it is known and has the same bits on every target.
    fn fold(&mut self, op: Op, data: u32, args: &[Val], ty: P::Ty) -> Option<Val>;
    /// A field, element, component or row of a constant.
    fn part(&mut self, v: Val, index: u32) -> Option<Val>;
    /// What an instruction reads from this address, if that never changes.
    fn stored(&mut self, ptr: Val) -> Option<Val>;

    /// The value of a constant integer or `bool`.
    fn number(&self, v: Val) -> Option<u64> {
        self.every(v).filter(|(s, _)| !s.is_float()).map(|(_, n)| n)
    }
    /// The type of an operand of the body under construction.
    fn ty_of(&mut self, out: &Builder<P>, v: Val) -> P::Ty {
        match v.as_value() {
            Some(v) => out.ty(v),
            None => self.const_ty(v),
        }
    }
}

/// The tables of a module whose functions are being changed.
pub struct Tables<'a> {
    pub types: &'a mut Types,
    pub consts: &'a mut Consts,
    pub structs: &'a Structs,
    pub globals: &'a Table<GlobalId, Global>,
}

/// Splits a module into its functions and the tables that they refer to.
pub fn split<P: Expanded>(m: &mut Module<P>) -> (Tables<'_>, &mut Table<FuncId, Func<P>>) {
    (
        Tables {
            types: &mut m.types,
            consts: &mut m.consts,
            structs: &m.structs,
            globals: &m.globals,
        },
        &mut m.funcs,
    )
}

pub fn has_resource(types: &Types, structs: &Structs, t: TypeId) -> bool {
    match types.get(t) {
        Type::Array { elem, .. } | Type::RuntimeArray { elem, .. } => {
            has_resource(types, structs, elem)
        }
        Type::Struct(s) => structs[s]
            .fields
            .iter()
            .any(|f| has_resource(types, structs, f.ty)),
        t => t.is_resource(),
    }
}

impl<P: Phase<Ty = TypeId, Const = ConstId>> Facts<P> for Tables<'_> {
    fn shape(&mut self, ty: TypeId) -> Shape<TypeId> {
        match self.types.get(ty) {
            Type::Scalar(_) => Shape::Scalar,
            Type::Vector(s, n) => Shape::Vector(self.types.scalar(s), n as u32),
            Type::Matrix {
                scalar, rows, cols, ..
            } => Shape::Matrix(self.types.vector(scalar, cols as u32), rows as u32),
            Type::Array { elem, len, .. } => Shape::Array(elem, len),
            Type::Struct(s) => Shape::Struct(self.structs[s].fields.iter().map(|f| f.ty).collect()),
            _ => Shape::Other,
        }
    }
    fn const_ty(&mut self, v: Val) -> TypeId {
        let c = v.as_const().expect("the operand is a constant");
        match *self.consts.get(c) {
            Const::Scalar(s, _) => self.types.scalar(s),
            Const::Composite(t, _) | Const::Zero(t) | Const::Undef(t) => t,
            Const::Global(g) => {
                let g = &self.globals[g];
                self.types.ptr(g.ty, g.space)
            }
            Const::String(_) => self.types.add(Type::String),
        }
    }
    fn pointee(&mut self, ptr: TypeId) -> TypeId {
        match self.types.get(ptr) {
            Type::Ptr { to, .. } => to,
            t => unreachable!("an address has a pointer type, not {t:?}"),
        }
    }
    fn local(&mut self, to: TypeId) -> TypeId {
        self.types.ptr(to, Space::Local)
    }
    fn uint_ty(&mut self) -> TypeId {
        self.types.scalar(Scalar::U32)
    }
    fn bool_ty(&mut self) -> TypeId {
        self.types.scalar(Scalar::Bool)
    }
    fn vector(&mut self, scalar: TypeId, n: u32) -> TypeId {
        match self.types.get(scalar) {
            Type::Scalar(s) => self.types.vector(s, n),
            t => unreachable!("{t:?} is not the type of a component"),
        }
    }
    fn uint(&mut self, n: u32) -> Val {
        Val::constant(self.consts.add(Const::Scalar(Scalar::U32, n as u64)))
    }
    fn undef(&mut self, ty: TypeId) -> Val {
        Val::constant(self.consts.add(Const::Undef(ty)))
    }
    fn is_undef(&self, v: Val) -> bool {
        v.as_const()
            .is_some_and(|c| matches!(self.consts.get(c), Const::Undef(_)))
    }
    fn every(&self, v: Val) -> Option<(Scalar, u64)> {
        let n = fold::numbers(self, v.as_const()?)?;
        let first = *n.bits().first()?;
        n.bits()
            .iter()
            .all(|b| *b == first)
            .then_some((n.scalar, first))
    }
    fn has_resource(&self, ty: TypeId) -> bool {
        has_resource(self.types, self.structs, ty)
    }
    fn fold(&mut self, op: Op, data: u32, args: &[Val], ty: TypeId) -> Option<Val> {
        fold::instruction(self, op, data, args, ty)
    }
    fn part(&mut self, v: Val, index: u32) -> Option<Val> {
        fold::part(self, v.as_const()?, index).map(Val::constant)
    }
    fn stored(&mut self, ptr: Val) -> Option<Val> {
        let Const::Global(g) = *self.consts.get(ptr.as_const()?) else {
            return None;
        };
        let g = &self.globals[g];
        g.init
            .filter(|_| g.kind == GlobalKind::Const)
            .map(Val::constant)
    }
}
