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
        let fields = match &self.shape {
            Shape::Struct(fields) => fields.bytes() + sum(fields.iter().map(VarLayout::held)),
            Shape::Container { own, contents, .. } => own.held() + contents.held(),
            _ => 0,
        };
        self.uses.bytes() + fields
    }
}

impl VarLayout {
    fn held(&self) -> usize {
        self.offsets.bytes()
    }
}

impl Scope {
    fn bytes(&self) -> usize {
        self.offsets.bytes()
    }
}

impl EntryLayout {
    fn bytes(&self) -> usize {
        let vars = self.params.iter().chain(self.result.iter());
        let lists = self.params.bytes() + self.variables.bytes();
        self.scope.bytes() + lists + sum(vars.map(VarLayout::held))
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
        of_attrs(&self.attrs)
    }
}

impl Struct {
    fn bytes(&self) -> usize {
        let choices = self.choices.as_ref().map_or(0, List::bytes);
        of_declarations(&self.fields) + of_attrs(&self.attrs) + choices
    }
}

impl Entry {
    fn bytes(&self) -> usize {
        let used = self.used.as_ref().map_or(0, List::bytes);
        of_declarations(&self.varyings) + of_attrs(&self.attrs) + used
    }
}
