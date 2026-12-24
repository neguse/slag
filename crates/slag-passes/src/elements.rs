//! Finds structured buffers whose elements hold resources.
//!
//! The memory of such a buffer has bytes only, so there is no place for a texture in it.
//! Only parameters that a shader uses are looked at, because a module can declare more than each of its shaders needs.

use crate::exchange::used;
use crate::facts::has_resource;
use slag_base::{Diag, Diags, List, Names, Set, Span, text};
use slag_ir::*;

/// Reports the parameters of the module with such buffers. Each buffer that is wrong is reported once.
pub fn check(m: &Module<Mono>, names: &Names, diags: &mut Diags) {
    let mut seen: Set<GlobalId> = Set::new();
    for root in m.roots() {
        for (g, _) in used(m, root) {
            if m.globals[g].kind == GlobalKind::Param && seen.insert(g) {
                check_global(m, g, names, diags);
            }
        }
    }
}

fn check_global(m: &Module<Mono>, g: GlobalId, names: &Names, diags: &mut Diags) {
    let global = &m.globals[g];
    // Each struct has to be looked at only once, however many ways lead to it.
    let mut seen: Set<TypeId> = Set::new();
    let mut open = List::from([(global.ty, global.name, Span::NONE)]);
    while let Some((ty, name, around)) = open.pop() {
        if !has_resource(&m.types, &m.structs, ty) || !seen.insert(ty) {
            continue;
        }
        match m.types.get(ty) {
            Type::Array { elem, .. }
            | Type::LateArray { elem, .. }
            | Type::RuntimeArray { elem, .. }
            | Type::ConstantBuffer { elem, .. }
            | Type::ParameterBlock { elem, .. } => open.push((elem, name, around)),
            Type::Struct(s) => {
                let s = &m.structs[s];
                let fields = s.fields.iter().rev();
                open.extend(fields.map(|f| (f.ty, f.name, s.span)));
            }
            Type::StructuredBuffer { elem, .. } if has_resource(&m.types, &m.structs, elem) => {
                let name = names.get(name);
                let mut d = Diag::error(
                    38204,
                    global.span,
                    text!("the elements of the structured buffer `{name}` contain a resource"),
                )
                .here("only data can be in a buffer")
                .help(
                    "move the resource out of the element, for example into an array of resources",
                );
                if !around.is_none() {
                    d = d.label(around, text!("`{name}` is a field of this struct"));
                }
                diags.push(d);
            }
            _ => {}
        }
    }
}
