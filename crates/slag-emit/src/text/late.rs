//! Arrays whose length follows from specialization constants.

use super::Emitter;
use super::expr::Expr;
use slag_base::{Text, text};
use slag_ir::*;

impl Emitter<'_> {
    /// The length of such an array as a word.
    ///
    /// In GLSL, two arrays have the same type only when the same name gives their lengths, so every calculation gets one.
    pub fn late_length(&mut self, len: ConstId) -> Text {
        if let Some(name) = self.constants.get(&len) {
            return name.clone();
        }
        let e = self.constant(len);
        if e.is_word() {
            return e.text;
        }
        let name = self.namer.temp();
        let ty = self.shape_name(self.const_type(len));
        let d = self.declare_text(&ty, &name);
        let word = match self.lang {
            Lang::Wgsl => "override",
            _ => "const",
        };
        self.decls.push_str(&text!("{word} {d} = {};\n\n", e.text));
        self.constants.insert(len, name.clone());
        name
    }
    pub fn is_late(&self, t: TypeId) -> bool {
        self.extents[t].is_late
    }
    /// An index of an array that compilers of GLSL accept.
    ///
    /// They take one that they know for an error unless it is below the default length, and for them a calculated length is 1.
    pub fn late_index(&mut self, len: ConstId, index: u64) -> Text {
        let default = match self.m.consts.get(len) {
            Const::Calc {
                op: Op::Load, args, ..
            } => match self.m.consts.get(args[0]) {
                Const::Global(g) => self.m.globals[*g].init,
                _ => None,
            },
            _ => None,
        };
        let default = default.map(|c| self.m.consts.get(c));
        if index == 0 || matches!(default, Some(Const::Scalar(_, n)) if index < *n) {
            return text!("{index}");
        }
        let len = self.late_length(len);
        text!("min({index}, int({len}) - 1)")
    }

    /// Writes `place = value;`, with the declaration of the place if there is one.
    ///
    /// GLSL has no assignment for what contains such an array, although it passes it to functions and returns it.
    ///
    /// `ty` is missing for a scalar constant.
    pub fn put_value(
        &mut self,
        ty: Option<TypeId>,
        declared: Option<&str>,
        place: &str,
        value: &str,
    ) {
        let Some(ty) = ty.filter(|&t| self.lang == Lang::Glsl && self.is_late(t)) else {
            self.put(text!("{} = {value};", declared.unwrap_or(place)));
            return;
        };
        if let Some(d) = declared {
            self.put(text!("{d};"));
        }
        let copy = self.late_copier(ty);
        self.put(text!("{copy}({place}, {value});"));
    }
    /// The function that copies a value of such a type part by part.
    fn late_copier(&mut self, ty: TypeId) -> Text {
        if let Some(name) = self.late_copiers.get(&ty) {
            return name.clone();
        }
        let m = self.m;
        let mut body = Text::new();
        match m.ty(ty) {
            Type::Struct(s) => {
                for (k, f) in m.structs[s].fields.iter().enumerate() {
                    let field = self.field_name(s, k as u32);
                    let line = self.late_part(f.ty, &text!("to.{field}"), &text!("from.{field}"));
                    body.push_str(&text!("    {line}\n"));
                }
            }
            Type::Array { elem, .. } | Type::LateArray { elem, .. } => {
                let line = self.late_part(elem, "to[i]", "from[i]");
                let len = match m.ty(ty) {
                    Type::LateArray { len, .. } => self.late_length(len),
                    Type::Array { len, .. } => text!("{len}"),
                    _ => Text::new(),
                };
                body.push_str(&text!(
                    "    for(int i = 0; i < int({len}); i++)\n    {{\n        {line}\n    }}\n"
                ));
            }
            _ => {}
        }
        let name = self.namer.fresh("assign");
        let [to, from] =
            ["to", "from"].map(|n| self.declare(ty, n, super::memory::Stored::default()));
        self.decls
            .push_str(&text!("void {name}(out {to}, {from})\n{{\n{body}}}\n\n"));
        self.late_copiers.insert(ty, name.clone());
        name
    }
    fn late_part(&mut self, ty: TypeId, to: &str, from: &str) -> Text {
        match self.is_late(ty) {
            true => text!("{}({to}, {from});", self.late_copier(ty)),
            false => text!("{to} = {from};"),
        }
    }
    /// The first value of a variable with such an array in it, or of many zeros. GLSL takes nothing but zeros for such an array.
    pub fn late_init(&mut self, value: ConstId) -> Option<Expr> {
        match self.m.consts.get(value) {
            Const::Undef(_) => return None,
            Const::Zero(_) => self.extension("GL_EXT_null_initializer"),
            _ if self.is_many_zeros(value) => self.extension("GL_EXT_null_initializer"),
            _ => self.unsupported("a variable with an array whose length the host sets and a first value other than zeros in GLSL"),
        }
        Some(Expr::atom("{}"))
    }
    /// A value of zeros with such an array in it, or of many zeros. Only a declaration can say in GLSL that there are only zeros, whatever their number is.
    pub fn late_zero(&mut self, ty: TypeId) -> Expr {
        let name = match self.late_zeros.get(&ty) {
            Some(name) => name.clone(),
            None => {
                self.extension("GL_EXT_null_initializer");
                let name = self.namer.fresh("zeros");
                let result = self.type_name(ty);
                let zeros = self.declare(ty, "x", super::memory::Stored::default());
                self.decls.push_str(&text!(
                    "{result} {name}()\n{{\n    {zeros} = {{}};\n    return x;\n}}\n\n"
                ));
                self.late_zeros.insert(ty, name.clone());
                name
            }
        };
        Expr::call(&name, &[])
    }
}
