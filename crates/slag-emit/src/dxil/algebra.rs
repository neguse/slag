//! What a program tells the runtime about its matrices, so that it can ask the driver whether it has them before it compiles anything.
//!
//! The validator makes the same tables from the code and compares every byte, so the order of the rows counts too.

use super::emit::Emitter;
use super::ir::{Function, InstId, Ty, TyId, Value};
use super::linalg::{Owner, Shape, Use, number};
use super::parts::word;
use super::resource;
use super::table::op;
use slag_base::{List, Map, list};
use slag_ir::Scalar;

/// How many rows, columns and inner numbers an operation on matrices has. A number that is unknown to a single matrix is zero.
pub type Extent = [u32; 3];

/// Rows with the extents that belong to each of them.
type Extents<const N: usize> = Map<[u8; N], List<Extent>>;

/// What a function does with matrices.
#[derive(Default)]
pub struct Matrices {
    /// By the kind of numbers and by what the matrix is for.
    shared: Extents<2>,
    /// The kinds of a sum and of both factors, for the threads of a wave and for those of a group.
    products: [Extents<3>; 2],
    /// The kinds of the result, the matrix and the input, with a bit for each kind of order in memory.
    vectors: Map<[u8; 3], u8>,
    /// The kinds of the matrix and of the vectors, for matrices that are a product of vectors.
    outer: Map<[u8; 2], u8>,
    /// The kind of what is added to memory, with a bit for each kind of memory.
    sums: Map<[u8; 1], u8>,
}

/// One row of a table.
pub struct Row {
    /// The extents, in tables that have them.
    pub extents: Option<List<Extent>>,
    /// The kinds of numbers and the bits, followed by zeros.
    pub kinds: [u8; 4],
}

const TRANSPOSED: u8 = 1;
const OTHER_ORDER: u8 = 2;
const TO_BUFFER: u8 = 1;
const TO_SHARED: u8 = 2;

fn add<const N: usize>(to: &mut Extents<N>, key: [u8; N], extent: Extent) {
    let all = to.get_or_insert_with(key, List::new);
    if !all.contains(&extent) {
        all.push(extent);
    }
}

fn mark<const N: usize>(to: &mut Map<[u8; N], u8>, key: [u8; N], bits: u8) {
    *to.get_or_insert_with(key, || 0) |= bits;
}

/// The rows in the order of their numbers, which the hash table does not have.
fn sorted<K: Copy + Ord, V: Clone>(m: &Map<K, V>) -> List<(K, V)> {
    let mut all: List<(K, V)> = m.iter().map(|(k, v)| (*k, v.clone())).collect();
    all.sort_by_key(|(k, _)| *k);
    all
}

fn row(kinds: &[u8], extents: Option<&List<Extent>>) -> Row {
    let mut all = [0; 4];
    all[..kinds.len()].copy_from_slice(kinds);
    let extents = extents.map(|e| {
        let mut e = e.clone();
        e.sort();
        e
    });
    Row {
        extents,
        kinds: all,
    }
}

/// The place of something in a list. It is added if it is not there yet.
pub fn place<T: PartialEq>(all: &mut List<T>, one: T) -> u32 {
    let known = all.iter().position(|x| *x == one);
    let at = known.unwrap_or_else(|| {
        all.push(one);
        all.len() - 1
    });
    at as u32
}

/// Where numbers stand one after the other in a list. They are added if they do not yet.
pub fn run(all: &mut List<u32>, own: &[u32]) -> u32 {
    let known = all.windows(own.len()).position(|w| w == own);
    let at = known.unwrap_or_else(|| {
        all.extend_from_slice(own);
        all.len() - own.len()
    });
    at as u32
}

impl Matrices {
    /// The tables: matrices of several threads, products with vectors, products of matrices for a wave and for a group, products of vectors, and sums in memory.
    pub fn tables(&self) -> [List<Row>; 6] {
        let shared = sorted(&self.shared);
        let shared = shared.iter().map(|(k, e)| row(&k[..1], Some(e)));
        let [wave, group] = [0, 1].map(|n| {
            let all = sorted(&self.products[n]);
            all.iter().map(|(k, e)| row(k, Some(e))).collect()
        });
        [
            shared.collect(),
            marked(&self.vectors),
            wave,
            group,
            marked(&self.outer),
            marked(&self.sums),
        ]
    }
    /// The tables at the end of the part with the state of the pipeline. Nothing if there are none.
    ///
    /// Lists of extents go into `indices`, which signatures use too.
    pub fn part(&self, indices: &mut List<u32>) -> List<u8> {
        let tables = self.tables();
        let mut out = list![];
        if tables.iter().all(|t| t.is_empty()) {
            return out;
        }
        let mut extents = List::new();
        let mut words: List<u32> = List::new();
        let mut bodies: List<u8> = List::new();
        for rows in tables {
            words.push(rows.len() as u32);
            for (n, r) in rows.into_iter().enumerate() {
                let own = r.extents.map(|e| {
                    let own = e.iter().map(|&e| place(&mut extents, e));
                    let own: List<u32> = own.collect();
                    [run(indices, &own), own.len() as u32]
                });
                if n == 0 {
                    word(&mut bodies, 4 + own.map_or(0, |_| 8));
                }
                own.iter().flatten().for_each(|&n| word(&mut bodies, n));
                bodies.extend_from_slice(&r.kinds);
            }
        }
        word(&mut out, 4 * (words.len() as u32 + 1));
        word(&mut out, extents.len() as u32);
        words.iter().for_each(|&n| word(&mut out, n));
        if !extents.is_empty() {
            word(&mut out, 4 * 3);
            extents.iter().flatten().for_each(|&n| word(&mut out, n));
        }
        out.append(&mut bodies);
        out
    }
}

fn marked<const N: usize>(m: &Map<[u8; N], u8>) -> List<Row> {
    let with_bits = |(k, bits): &([u8; N], u8)| {
        let mut kinds: List<u8> = k[..].into();
        kinds.push(*bits);
        row(&kinds, None)
    };
    sorted(m).iter().map(with_bits).collect()
}

impl Emitter<'_> {
    /// Finds out what finished functions do with matrices.
    pub fn matrices_in<'f>(&self, functions: impl Iterator<Item = &'f Function>) -> Matrices {
        let mut t = Matrices::default();
        for f in functions {
            for &i in f.blocks.iter().flat_map(|b| b.1) {
                if let Some((op, args)) = self.operation(f, i) {
                    self.note_matrices(f, i, args, &mut t);
                    self.note_operation(f, i, op, args, &mut t);
                }
            }
        }
        t
    }
    /// Notes the matrices that more than one thread has.
    fn note_matrices(&self, f: &Function, i: InstId, args: &[Value], t: &mut Matrices) {
        let types = args.iter().filter_map(|&v| self.out.type_in(f, v));
        for m in types.chain([f.insts[i].ty]) {
            if let Some(&s) = self.matrices.get(&m)
                && s.owner != Owner::Thread
            {
                let extent = match s.used {
                    Use::Left => [s.rows, 0, s.columns],
                    Use::Right => [0, s.columns, s.rows],
                    Use::Sum => [s.rows, s.columns, 0],
                };
                add(&mut t.shared, [number(s.kind) as u8, s.used as u8], extent);
            }
        }
    }
    fn note_operation(&self, f: &Function, i: InstId, op: u16, args: &[Value], t: &mut Matrices) {
        let matrix = |v: Value| {
            let ty = self.out.type_in(f, v)?;
            self.matrices.get(&ty).copied()
        };
        let kind = |s: Shape| number(s.kind) as u8;
        match op {
            op::LIN_ALG_MATRIX_MULTIPLY | op::LIN_ALG_MATRIX_MULTIPLY_ACCUMULATE => {
                let sum = self.matrices.get(&f.insts[i].ty).copied();
                if let (Some(sum), Some(a), Some(b)) = (sum, matrix(args[0]), matrix(args[1])) {
                    let to = &mut t.products[(sum.owner == Owner::Group) as usize];
                    let extent = [a.rows, b.columns, a.columns];
                    add(to, [kind(sum), kind(a), kind(b)], extent);
                }
            }
            op::LIN_ALG_MAT_VEC_MUL | op::LIN_ALG_MAT_VEC_MUL_ADD => {
                let Some(m) = matrix(args[0]) else { return };
                let is_signed = self.out.as_int(args[1]) == Some(1);
                let input = self.out.as_int(args[3]).unwrap_or(0) as u8;
                let result = self.number_in(f.insts[i].ty, is_signed);
                // These matrices always come straight from a buffer.
                let order = match args[0] {
                    Value::Inst(from) => self.operation(f, from),
                    _ => None,
                };
                let order = order.and_then(|(_, args)| self.out.as_int(args[3]));
                // The best orders for a product and for a transposed product have the numbers 2 and 3.
                let bits = match order {
                    Some(2) => 0,
                    Some(3) => TRANSPOSED,
                    _ => OTHER_ORDER,
                };
                mark(&mut t.vectors, [result, kind(m), input], bits);
            }
            op::LIN_ALG_MATRIX_OUTER_PRODUCT => {
                let sum = self.matrices.get(&f.insts[i].ty).copied();
                let is_signed = self.out.as_int(args[0]) == Some(1);
                if let (Some(sum), Some(ty)) = (sum, self.out.type_in(f, args[1])) {
                    let vectors = self.number_in(ty, is_signed);
                    mark(&mut t.outer, [kind(sum), vectors], 0);
                }
            }
            op::LIN_ALG_MATRIX_ACCUMULATE_TO_DESCRIPTOR
            | op::LIN_ALG_MATRIX_ACCUMULATE_TO_MEMORY => {
                if let Some(m) = matrix(args[0]) {
                    let bits = match op {
                        op::LIN_ALG_MATRIX_ACCUMULATE_TO_DESCRIPTOR => TO_BUFFER,
                        _ => TO_SHARED,
                    };
                    mark(&mut t.sums, [kind(m)], bits);
                }
            }
            op::LIN_ALG_VECTOR_ACCUMULATE_TO_DESCRIPTOR => {
                if let Some(ty) = self.out.type_in(f, args[3]) {
                    // The operation does not say whether integers have a sign, so they count as if they had.
                    mark(&mut t.sums, [self.number_in(ty, true)], TO_BUFFER);
                }
            }
            _ => {}
        }
    }
    /// The number of the kind of numbers in a vector.
    fn number_in(&self, vector: TyId, is_signed: bool) -> u8 {
        let Ty::Vector(_, t) = *self.out.ty(vector) else {
            return 0;
        };
        let s = match (self.out.ty(t), is_signed) {
            (Ty::Half, _) => Scalar::F16,
            (Ty::Float, _) => Scalar::F32,
            (Ty::Double, _) => Scalar::F64,
            (Ty::Int(16), true) => Scalar::I16,
            (Ty::Int(16), false) => Scalar::U16,
            (Ty::Int(64), true) => Scalar::I64,
            (Ty::Int(64), false) => Scalar::U64,
            (_, true) => Scalar::I32,
            (_, false) => Scalar::U32,
        };
        resource::component(s) as u8
    }
}
