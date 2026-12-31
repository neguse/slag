//! Names and forms of declarations that a host asks for, because it looks for them in the output of the next compiler.

use super::expr::Expr;
use super::memory::Stored;
use super::names::is_usable;
use super::own;
use super::{Emitter, Kind};
use slag_base::{List, Map, Set, Span, Text, text};
use slag_ir::*;

impl Emitter<'_> {
    /// Finds the parameters that keep their names, before anything else can take these.
    pub fn keep_names(&mut self) {
        if !self.options.keeps_names {
            return;
        }
        for (g, global) in self.m.globals.iter() {
            if global.kind != GlobalKind::Param {
                continue;
            }
            let name = self.names.get(global.name);
            // Two parameters with one name come from two namespaces, or from two entry points.
            if is_usable(self.lang, name) && self.namer.take(name) {
                let name = self.keep(Kind::Param, global.span, name);
                self.kept.insert(g, name);
            }
            if let Type::ConstantBuffer { elem, .. } | Type::ParameterBlock { elem, .. } =
                self.m.ty(global.ty)
                && let Type::Struct(s) = self.m.ty(elem)
            {
                self.kept_fields.insert(s);
            }
        }
    }
    /// The names of the fields of such a buffer, or of a struct that goes in and out of exported functions, where they can stay.
    pub fn kept_names(&mut self, s: StructId) -> Option<List<Text>> {
        let is_exported = self.exported.structs.contains_key(&s);
        if !is_exported && !self.kept_fields.contains(&s) {
            return None;
        }
        let mut seen: Set<Text> = Set::new();
        let mut out = List::new();
        for f in self.m.structs[s].fields.iter() {
            let name = self.names.get(f.name);
            // GLSL takes the word behind the dot for a question about the number of elements.
            let is_question = self.lang == Lang::Glsl && matches!(name, "length" | "length64");
            if !is_question && is_usable(self.lang, name) && seen.insert(name.into()) {
                out.push(own::field(name));
                continue;
            }
            let kind = match is_exported {
                true => Kind::Field,
                false => Kind::Param,
            };
            let at = match f.loc.is_unknown() {
                true => self.m.structs[s].span,
                false => Span::at(f.loc, 1),
            };
            out.push(self.rename(kind, at, name));
        }
        Some(out)
    }

    /// The parameters that an entry point declares although it does not use them.
    ///
    /// Several globals can stand for one parameter, such as those for both kinds of samplers of a texture.
    /// Only one of them is declared, because Metal refuses two parameters with one number.
    pub fn kept_params(&self, f: FuncId, entries: &[EntryId]) -> List<GlobalId> {
        let m = self.m;
        let mut out = List::new();
        for &e in entries.iter().filter(|e| m.entries[**e].func == f) {
            let is_kept = |g: &Global| g.is_kept && g.entry.is_none_or(|of| of == e);
            if !m.globals.iter().any(|(_, g)| is_kept(g)) {
                continue;
            }
            let (_, used) = m.reached([f]);
            for (id, g) in m.globals.iter().filter(|(_, g)| is_kept(g)) {
                let is_same = |o: &GlobalId| {
                    let o = &m.globals[*o];
                    o.name == g.name && o.bindings == g.bindings
                };
                if !used.iter().chain(out.iter()).any(is_same) {
                    out.push(id);
                }
            }
        }
        out
    }

    /// Finds the constant buffers whose members can stand on their own: those that nothing takes as a whole.
    pub fn find_spread(&mut self, order: &[FuncId]) {
        if !self.options.spreads_buffers || self.lang != Lang::Hlsl {
            return;
        }
        let m = self.m;
        let mut whole: Set<GlobalId> = Set::new();
        for &f in order {
            let body = &m.funcs[f].body;
            // The values that stand for a buffer or for all of its content.
            let mut same: Map<ValueId, GlobalId> = Map::new();
            for i in super::plan::all_insts(body) {
                let inst = &body.insts[i];
                for a in body.args(i) {
                    let global = a.as_const::<ConstId>().map(|c| m.consts.get(c));
                    let g = match (global, a.as_value()) {
                        (Some(Const::Global(g)), _) => *g,
                        (_, Some(v)) if same.contains_key(&v) => same[&v],
                        _ => continue,
                    };
                    let is_content = body
                        .result(i)
                        .is_some_and(|r| matches!(m.ty(body.values[r]), Type::Struct(_)));
                    match (inst.op, body.result(i)) {
                        (Op::FieldPtr, _) => {}
                        (Op::Load | Op::ConstPtr, Some(r)) if !is_content => {
                            same.insert(r, g);
                        }
                        _ => _ = whole.insert(g),
                    }
                }
            }
        }
        for (g, global) in m.globals.iter() {
            if let Type::ConstantBuffer { elem, .. } | Type::ParameterBlock { elem, .. } =
                m.ty(global.ty)
                && let Type::Struct(_) = m.ty(elem)
                && !whole.contains(&g)
                && !self.names_content(g)
            {
                self.spread.insert(g);
            }
        }
    }
    /// The members of a constant buffer without a struct around them. In HLSL these are names that every function can use.
    pub fn spread_members(&mut self, name: &str, elem: TypeId, how: Stored) -> Option<Text> {
        let Type::Struct(s) = self.m.ty(elem) else {
            return None;
        };
        let mut body = self.block_body(elem, how);
        let mut members = List::new();
        for i in 0..self.m.structs[s].fields.len() as u32 {
            let own = self.field_name(s, i);
            let def = &self.m.structs[s];
            let in_source = self.names.get(def.fields[i as usize].name);
            // Two buffers can have the same struct, and a parameter can be called like a member.
            let unique = match self.namer.take(own::bare(&own)) {
                true if own::bare(&own) == in_source => self.keep(Kind::Param, def.span, in_source),
                true => own.clone(),
                false if self.options.keeps_names => self.rename(Kind::Param, def.span, in_source),
                false => self.namer.fresh(in_source),
            };
            if unique != own {
                body = renamed(&body, &own, &unique);
            }
            members.push(unique);
        }
        self.members_of.insert(name.into(), members);
        Some(body)
    }
    /// The member of a buffer that has been spread out.
    pub fn spread_member(&self, base: &Expr, field: u32) -> Option<Expr> {
        let members = self.members_of.get(&base.text)?;
        Some(Expr::atom(members[field as usize].clone()))
    }
}

/// Replaces a whole word.
fn renamed(text: &str, old: &str, new: &str) -> Text {
    let is_part = |c: char| c.is_ascii_alphanumeric() || c == '_';
    let mut out = Text::new();
    let mut rest = text;
    while let Some(at) = rest.find(old) {
        let end = at + old.len();
        let before = rest[..at].chars().next_back();
        let is_word = !before.is_some_and(is_part) && !rest[end..].starts_with(is_part);
        out.push_str(&rest[..at]);
        out.push_str(if is_word { new } else { old });
        rest = &rest[end..];
    }
    text!("{out}{rest}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_whole_words_are_renamed() {
        assert_eq!(
            &*renamed("float r_1; int r_10; r_1[r_1]", "r_1", "s"),
            "float s; int r_10; s[s]"
        );
        assert_eq!(&*renamed("a_r_1", "r_1", "s"), "a_r_1");
    }
}
