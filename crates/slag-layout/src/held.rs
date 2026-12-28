//! How many bytes layouts and their descriptions hold.

use crate::reflect::{Declaration, Entry, Reflection, Struct};
use crate::{EntryLayout, Layouts, Scope, Shape, TypeLayout, VarLayout};
use slag_base::{List, bytes_in};
use slag_ir::Attr;

impl Layouts {
    pub fn bytes(&self) -> usize {
        let Layouts {
            options: _,
            types,
            globals,
            scope,
            entries,
            named,
            bindless_set: _,
            has_handles: _,
            open,
            cache,
            later,
        } = self;
        let vars = globals.iter().map(|(_, v)| v).chain(named.values());
        let tables = [
            types.bytes() + sum(types.iter().map(|(_, t)| t.bytes())),
            globals.bytes() + named.bytes() + sum(vars.map(VarLayout::held)),
            scope.bytes(),
            entries.bytes() + sum(entries.iter().map(|(_, e)| e.bytes())),
            open.bytes(),
            cache.bytes(),
            later.bytes(),
        ];
        sum(tables)
    }
}

fn sum(parts: impl IntoIterator<Item = usize>) -> usize {
    parts.into_iter().sum()
}

impl TypeLayout {
    fn bytes(&self) -> usize {
        let TypeLayout {
            ty: _,
            origin: _,
            rules: _,
            uses,
            align: _,
            shape,
        } = self;
        let fields = match shape {
            Shape::Struct(fields) => fields.bytes() + sum(fields.iter().map(VarLayout::held)),
            Shape::Container {
                block: _,
                own,
                contents,
                shifted: _,
            } => own.held() + contents.held(),
            _ => 0,
        };
        uses.bytes() + fields
    }
}

impl VarLayout {
    fn held(&self) -> usize {
        let VarLayout {
            var: _,
            layout: _,
            offsets,
            semantic: _,
            is_placed: _,
        } = self;
        offsets.bytes()
    }
}

impl Scope {
    fn bytes(&self) -> usize {
        let Scope {
            fields: _,
            buffer: _,
            offsets,
        } = self;
        offsets.bytes()
    }
}

impl EntryLayout {
    fn bytes(&self) -> usize {
        let EntryLayout {
            scope,
            params,
            variables,
            result,
            sample_rate: _,
        } = self;
        let vars = params.iter().chain(result.iter());
        let lists = params.bytes() + variables.bytes();
        scope.bytes() + lists + sum(vars.map(VarLayout::held))
    }
}

impl Reflection {
    pub fn bytes(&self) -> usize {
        let Reflection {
            layouts,
            params,
            entries,
            types,
            structs,
            globals,
            hashed,
        } = self;
        let tables = [
            layouts.bytes(),
            params.bytes(),
            entries.bytes() + sum(entries.iter().map(|(_, e)| e.bytes())),
            types.bytes(),
            structs.bytes() + sum(structs.iter().map(|(_, s)| s.bytes())),
            globals.bytes() + sum(globals.iter().map(|(_, d)| d.bytes())),
            hashed.bytes(),
        ];
        sum(tables)
    }
}

fn of_attrs(attrs: &List<Attr>) -> usize {
    attrs.bytes() + bytes_in(attrs.iter().map(|a| &a.args))
}

fn of_declarations(all: &List<Declaration>) -> usize {
    all.bytes() + sum(all.iter().map(Declaration::bytes))
}

impl Declaration {
    fn bytes(&self) -> usize {
        let Declaration {
            name: _,
            ty: _,
            origin: _,
            attrs,
            default: _,
            shared: _,
            format: _,
            system: _,
        } = self;
        of_attrs(attrs)
    }
}

impl Struct {
    fn bytes(&self) -> usize {
        let Struct {
            name: _,
            fields,
            attrs,
            choices,
            is_optional: _,
        } = self;
        let choices = choices.as_ref().map_or(0, List::bytes);
        of_declarations(fields) + of_attrs(attrs) + choices
    }
}

impl Entry {
    fn bytes(&self) -> usize {
        let Entry {
            name: _,
            stage: _,
            threads: _,
            varyings,
            attrs,
            used,
        } = self;
        let used = used.as_ref().map_or(0, List::bytes);
        of_declarations(varyings) + of_attrs(attrs) + used
    }
}
