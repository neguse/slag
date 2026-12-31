//! What targets cannot do with cooperative matrices.
//!
//! The core library asks for a target that has them at all, and replaces some of the missing instructions by loops.
//! Which matrices and instructions a language takes is known only here, where all types are.

use crate::values::first_value;
use slag_base::{Diag, Diags, List, Set, Span, text};
use slag_ir::*;

/// The only number of rows and columns that MSL has.
const METAL_SIZE: u32 = 8;

/// Reports the matrices and instructions that the target does not have.
pub fn check(m: &Module<Mono>, order: &[FuncId], platform: &Platform, diags: &mut Diags) {
    let is_matrix = |t: TypeId| matches!(m.types.get(t), Type::CoopMat { .. });
    if !m.types.iter().any(|(t, _)| is_matrix(t)) {
        return;
    }
    // A target without such types is reported with the other types that are missing.
    if !platform.has_coop_mat() {
        return;
    }
    // Matrices can also be constants, such as the one that stands for all in 'GetLength'.
    let type_of = |b: &Body<Mono>, v: Val| match v.operand::<ConstId>() {
        Operand::Value(v) => Some(b.values[v]),
        Operand::Const(c) => match *m.consts.get(c) {
            Const::Composite(t, _) | Const::Zero(t) | Const::Undef(t) => Some(t),
            _ => None,
        },
    };
    let mut wrong: Set<TypeId> = Set::new();
    for (t, ty) in m.types.iter() {
        if let Some(place) = first_value(m, &|x| x == t)
            && let Some(d) = wrong_type(ty, platform, place)
        {
            diags.push(d);
            wrong.insert(t);
        }
    }
    let lang = platform.lang;
    let belongs_to_group = |t: TypeId| {
        matches!(
            m.types.get(t),
            Type::CoopMat {
                scope: Scope::Workgroup,
                ..
            }
        )
    };
    let without_group = m.entries.iter().filter(|(_, e)| !e.stage.has_groups());
    let (without_group, _) = m.reached(without_group.map(|(_, e)| e.func));
    for &f in order {
        let b = &m.funcs[f].body;
        let mut is_misplaced = lang.is_khronos() && without_group.contains(&f);
        for i in b.walk() {
            let (inst, args) = (&b.insts[i], b.args(i));
            let given = args.iter().filter_map(|a| type_of(b, *a));
            let types = inst.results.iter().map(|v| b.values[v]).chain(given);
            let matrices: List<TypeId> = types.filter(|&t| is_matrix(t)).collect();
            // What the shader does with a matrix that does not exist is no mistake of its own.
            if matrices.is_empty() || matrices.iter().any(|t| wrong.contains(t)) {
                continue;
            }
            let place = Span::at(inst.loc, 1);
            if is_misplaced && matrices.iter().any(|&t| belongs_to_group(t)) {
                let what = "cooperative matrix of a workgroup in a shader that runs without one";
                diags.push(
                    Diag::absent(place, lang.device(), what)
                        .help("use 'MemoryScope.Subgroup', or do this work in a compute shader"),
                );
                // The other matrices of the function have the same mistake.
                is_misplaced = false;
            }
            if inst.op == Op::CoopMatMulAdd && inst.data != 0 && lang != Lang::Spirv {
                let what =
                    "product of cooperative matrices that keeps the sum in the range of its type";
                let d = match lang {
                    // Upstream has a number for this only here.
                    Lang::Metal => Diag::error(99999, place, text!("Metal has no {what}")),
                    _ => Diag::absent(place, lang.device(), what),
                };
                diags.push(d.help(
                    "leave the saturation out, or add with a wider type and limit the numbers afterwards",
                ));
                continue;
            }
            if matches!(inst.op, Op::ByteLoad | Op::ByteStore) {
                let what = "memory with a cooperative matrix or a tensor in it";
                diags.push(Diag::unsupported(
                    place,
                    what,
                    "use 'Load' and 'Store' of the matrix, which move its numbers",
                ));
                continue;
            }
            let first = args.first().and_then(|a| type_of(b, *a));
            let first = first.map(|t| m.types.get(t));
            // A choice between two matrices becomes a branch.
            if inst.op != Op::Select && !platform.takes_coop_mat(inst.op, first) {
                let what = text!("'{}' of whole cooperative matrices", inst.op.name());
                let d = Diag::absent(place, lang.device(), what);
                diags.push(d.help("compute it for each number of the matrix"));
            }
        }
    }
}

/// Why the target has no matrix of this type, which a value at this place has.
fn wrong_type(t: Type, platform: &Platform, place: Span) -> Option<Diag> {
    let Type::CoopMat {
        scalar,
        rows,
        cols,
        scope,
        ..
    } = t
    else {
        return None;
    };
    match platform.lang {
        Lang::Metal if (rows, cols) != (METAL_SIZE, METAL_SIZE) => Some(
            Diag::error(
                99999,
                place,
                text!("Metal has no cooperative matrix with {rows} rows and {cols} columns"),
            )
            .help("divide the matrix into blocks of 8 rows and 8 columns"),
        ),
        Lang::Metal if !matches!(scalar, Scalar::F16 | Scalar::F32) => Some(
            Diag::error(
                99999,
                place,
                text!("Metal has no cooperative matrix of '{}'", scalar.name()),
            )
            .help("use 'half' or 'float'"),
        ),
        Lang::Metal if scope != Scope::Subgroup => Some(
            Diag::error(
                99999,
                place,
                "Metal has no cooperative matrix that belongs to more or less than a subgroup",
            )
            .help("use 'MemoryScope.Subgroup'"),
        ),
        // Vulkan has the scopes of SPIR-V, but only two of them for matrices.
        Lang::Spirv if !matches!(scope, Scope::Subgroup | Scope::Workgroup) => {
            let what = "cooperative matrix that belongs neither to a subgroup nor to a workgroup";
            Some(Diag::absent(place, "Vulkan", what).help("use 'MemoryScope.Subgroup'"))
        }
        Lang::Hlsl | Lang::Dxil if scalar == Scalar::BFloat16 => Some(
            Diag::error(
                55208,
                place,
                text!("HLSL has no cooperative matrix of '{}'", scalar.name()),
            )
            .help("use 'half' or 'float'"),
        ),
        Lang::Hlsl | Lang::Dxil => match scope {
            Scope::Subgroup | Scope::Workgroup => None,
            // HLSL has such matrices, but nothing that sets or reads their numbers.
            Scope::Invocation => {
                let what = "way to read or write a cooperative matrix that belongs to one thread";
                Some(Diag::absent(place, "Direct3D", what).help("use 'MemoryScope.Subgroup'"))
            }
            _ => Some(
                Diag::error(
                    55209,
                    place,
                    "HLSL has no cooperative matrix that belongs to more than a workgroup",
                )
                .help("use 'MemoryScope.Subgroup' or 'MemoryScope.Workgroup'"),
            ),
        },
        _ => None,
    }
}
