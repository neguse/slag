//! Finds structured buffers whose elements hold resources, and pointers to memory with resources in it.
//!
//! Such memory has bytes only, so there is no place for a texture in it, and none for a search along a ray.
//! Only what a shader uses is looked at, because a module can declare more than each of its shaders needs.

use crate::exchange::used;
use slag_base::{Diag, Diags, List, Loc, Names, Set, Span, text};
use slag_ir::*;

/// Whether something in the type has no bytes.
fn has_resource(types: &Types, structs: &Structs, t: TypeId) -> bool {
    contains(types, structs, t, |t| {
        t.is_resource() || t.is_only_in_shader()
    })
}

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
                    text!("the elements of the structured buffer '{name}' contain a resource"),
                )
                .here("only data can be in a buffer")
                .help(
                    "move the resource out of the element, for example into an array of resources",
                );
                if !around.is_unknown() {
                    d = d.label(around, text!("'{name}' is a field of this struct"));
                }
                diags.push(d);
            }
            _ => {}
        }
    }
}

/// Reports pointers to memory with a resource in it, and values that lead to such a pointer. Each function gets one report.
///
/// The passes that separate resources from data follow the parameters of the module, and none of them comes to what is behind an address.
pub fn check_pointers(m: &Module<Mono>, order: &[FuncId], diags: &mut Diags) {
    // Nearly no module has such a type, so nearly none has to be searched.
    if !m.types.iter().any(|(_, t)| leads_to_resource(m, t)) {
        return;
    }
    for &f in order {
        if let Some(at) = first_leading(m, &m.funcs[f].body) {
            diags.push(
                Diag::unsupported(
                    Span::at(at, 1),
                    "pointers to memory with resources in it",
                    "move the resources out of the struct that the pointer refers to, and pass them as parameters",
                )
                .here("this leads to such memory"),
            );
        }
    }
}

fn leads_to_resource(m: &Module<Mono>, t: Type) -> bool {
    match t {
        Type::Ptr { to, space } => space.is_device() && has_resource(&m.types, &m.structs, to),
        _ => false,
    }
}

/// The first instruction whose result is or contains such a pointer, however many buffers and pointers are on the way.
fn first_leading(m: &Module<Mono>, b: &Body<Mono>) -> Option<Loc> {
    let mut seen: Set<TypeId> = Set::new();
    for i in b.walk() {
        let mut open: List<TypeId> = b.insts[i].results.iter().map(|v| b.values[v]).collect();
        while let Some(t) = open.pop() {
            if !seen.insert(t) {
                continue;
            }
            match m.types.get(t) {
                t if leads_to_resource(m, t) => return Some(b.insts[i].loc),
                Type::Array { elem, .. }
                | Type::LateArray { elem, .. }
                | Type::RuntimeArray { elem, .. }
                | Type::ConstantBuffer { elem, .. }
                | Type::ParameterBlock { elem, .. }
                | Type::StructuredBuffer { elem, .. }
                | Type::Ptr { to: elem, .. } => open.push(elem),
                Type::Struct(s) => open.extend(m.structs[s].fields.iter().map(|f| f.ty)),
                _ => {}
            }
        }
    }
    None
}
