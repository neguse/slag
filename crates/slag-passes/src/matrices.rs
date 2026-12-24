//! What targets cannot do with cooperative matrices.
//!
//! The core library asks for a target that has them at all, and replaces some of the missing instructions by loops.
//! Which matrices and instructions a language takes is known only here, where all types are.

use crate::values::place_of;
use slag_base::{Diag, Diags, Span, text};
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
    for (t, ty) in m.types.iter() {
        if let Some(place) = place_of(m, &|x| x == t) {
            wrong_type(ty, platform, place)
                .into_iter()
                .for_each(|d| diags.push(d));
        }
    }
    let lang = platform.lang;
    for &f in order {
        let b = &m.funcs[f].body;
        for i in b.walk() {
            let (inst, args) = (&b.insts[i], b.args(i));
            let given = args.iter().filter_map(|a| a.as_value());
            let mut types = inst.results.iter().chain(given).map(|v| b.values[v]);
            if !types.any(is_matrix) {
                continue;
            }
            let place = Span::at(inst.loc, 1);
            if inst.op == Op::CoopMatMulAdd && inst.data != 0 && lang != Lang::Spirv {
                let what =
                    "a product of cooperative matrices that keeps the sum in the range of its type";
                let d = match lang {
                    // Upstream has a number for this only here.
                    Lang::Metal => Diag::error(99999, place, text!("Metal does not have {what}")),
                    _ => Diag::unsupported(place, text!("{what} on {}", lang.name())),
                };
                diags.push(d.help(
                    "leave the saturation out, or add with a wider type and limit the numbers afterwards",
                ));
                continue;
            }
            let first = args.first().and_then(|a| a.as_value());
            let first = first.map(|v| m.types.get(b.values[v]));
            // A choice between two matrices becomes a branch.
            if inst.op != Op::Select && !platform.takes_coop_mat(inst.op, first) {
                let what = text!(
                    "'{}' of whole cooperative matrices on {}",
                    inst.op.name(),
                    lang.name()
                );
                diags.push(Diag::unsupported(place, what));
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
        Lang::Hlsl | Lang::Dxil if !matches!(scope, Scope::Subgroup | Scope::Workgroup) => {
            Some(Diag::unsupported(
                place,
                "a cooperative matrix for HLSL that belongs neither to a subgroup nor to a workgroup",
            ))
        }
        _ => None,
    }
}
