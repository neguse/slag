//! Code that the program itself gives in the language of the target.
//!
//! The text goes into the file as it is, with the arguments of the call in the place of `$0`, `$1` and so on.
//! Each argument stands in parentheses, so that no operator around it can take it apart.
//! The result always gets a name: nobody here knows what the text does, so it has to happen exactly once and in its turn.

use super::Emitter;
use super::expr::{Expr, Prec};
use super::types::scalar_name;
use slag_base::{Code, Diag, List, Name, Severity, Table, Text, text};
use slag_ir::native::{Form, Piece};
use slag_ir::*;

/// Something in a text for a target has no meaning.
const WRONG_TEXT: Code = Code::own(509);

/// What a call gives to a text.
struct Call<'a> {
    code: Native<'a>,
    args: &'a [Val],
    result: Option<TypeId>,
}

impl<'a> Emitter<'a> {
    pub fn native(&mut self, i: InstId) {
        let body = self.body();
        let inst = &body.insts[i];
        let Some(code) = Native::of(self.names, inst) else {
            return;
        };
        let result = body.result(i);
        let call = Call {
            code,
            args: body.args(i),
            result: result.map(|v| body.values[v]),
        };
        let e = self.filled(&call);
        let Some(v) = result else {
            self.put(text!("{};", e.text));
            return;
        };
        let is_opaque =
            matches!(self.lang, Lang::Glsl | Lang::Wgsl) && self.m.ty(body.values[v]).is_resource();
        if is_opaque {
            // These languages have no variables for resources.
            self.frame.values.insert(v, e);
        } else {
            self.name_value(v, e, false);
        }
    }

    /// Writes down what a file needs, if that concerns the language.
    pub fn header(&mut self, i: InstId) {
        let body = self.body();
        let text = body.args(i).first().and_then(|a| a.as_const::<ConstId>());
        if let Some(&Const::String(text)) = text.map(|c| self.m.consts.get(c)) {
            self.need_header(Header::from_bits(body.insts[i].data), text);
        }
    }
    pub fn need_header(&mut self, header: Header, text: Name) {
        let text = self.names.get(text);
        match (header, self.lang) {
            (Header::Prelude, _) => {
                if !self.preludes.contains(text) {
                    self.preludes.insert(text.into());
                }
            }
            (Header::GlslExtension, Lang::Glsl) => self.extension(text),
            (Header::GlslVersion, Lang::Glsl) => {
                let version = text.parse().unwrap_or(0);
                self.glsl_version = self.glsl_version.max(version);
            }
            (Header::WgslExtension, Lang::Wgsl) => self.head(&text!("enable {text};")),
            _ => {}
        }
    }

    /// Finds out what a text needs to know before anything is written.
    pub fn survey_native(
        &mut self,
        body: &Body<Target>,
        defs: &Table<ValueId, Option<InstId>>,
        i: InstId,
    ) {
        let inst = &body.insts[i];
        if inst.op == Op::Header && Header::from_bits(inst.data) == Header::Prelude {
            let text = body.args(i).first().and_then(|a| a.as_const::<ConstId>());
            if let Some(&Const::String(text)) = text.map(|c| self.m.consts.get(c)) {
                self.reserve_words(self.names.get(text));
            }
        }
        let Some(code) = Native::of(self.names, inst) else {
            return;
        };
        self.reserve_words(code.text);
        if self.lang == Lang::Wgsl {
            for (n, &a) in body.args(i).iter().enumerate() {
                if code.is_atomic(n as u32) {
                    self.note_atomic(body, defs, a);
                }
            }
        }
    }

    /// Keeps names of the program away from the words of a text, because a variable could hide a function that the text calls.
    fn reserve_words(&mut self, text: &str) {
        let is_part = |c: char| c.is_ascii_alphanumeric() || c == '_';
        for word in text.split(|c| !is_part(c)) {
            if word.starts_with(|c: char| !c.is_ascii_digit()) {
                self.namer.reserve(word);
            }
        }
    }

    fn wrong_text(&mut self, what: Text, help: Text) {
        self.diags
            .push(Diag::new(Severity::Error, WRONG_TEXT, self.span, what).help(help));
    }

    fn filled(&mut self, call: &Call<'_>) -> Expr {
        let count = call.code.count() as usize;
        match call.code.form() {
            Form::Function(name) => {
                let mut args = List::new();
                for n in 0..count {
                    args.push(self.given(call, n).arg(self.lang));
                }
                Expr::call(name, &args)
            }
            Form::Method(name) if count > 0 => {
                let object = self.place_of(call, 0);
                let mut args = List::new();
                for n in 1..count {
                    args.push(self.given(call, n).arg(self.lang));
                }
                let e = Expr::call(name, &args);
                Expr::new(text!("{}.{}", object.primary(), e.text), Prec::Postfix)
            }
            Form::Element if count > 1 => {
                let index = self.given(call, 1);
                let place = self.place_of(call, 0).index(&index.text);
                if count == 2 {
                    return place;
                }
                let value = self.given(call, 2);
                Expr::new(text!("{} = {}", place.text, value.text), Prec::Braces)
            }
            Form::Method(_) | Form::Element => {
                self.lacks_argument(call, count as u32);
                Expr::atom("0")
            }
            Form::Text(pieces) => {
                let mut out = Text::new();
                let mut f = Filling {
                    shift: 0,
                    casts: 0,
                    out: &mut out,
                };
                for p in pieces {
                    if !self.piece(call, p, &mut f) {
                        break;
                    }
                }
                for _ in 0..f.casts {
                    out.push(')');
                }
                match call.result {
                    // The whole can be a list or an assignment.
                    Some(_) => Expr::atom(text!("({out})")),
                    None => Expr::atom(out),
                }
            }
        }
    }

    /// Appends one piece. `false` when it has no meaning, which has been reported.
    fn piece(&mut self, call: &Call<'_>, p: Piece<'_>, f: &mut Filling<'_>) -> bool {
        let lang = self.lang;
        // Every other piece with a number is about an argument of the function.
        let (Piece::Arg(n)
        | Piece::Literal(n)
        | Piece::Type(n)
        | Piece::Scalar(n)
        | Piece::Count(n)
        | Piece::Padded(n)
        | Piece::First(n)
        | Piece::Last(n)) = p
        else {
            return self.other_piece(call, p, f);
        };
        let at = match n {
            0 => 0,
            n => n.saturating_add_signed(f.shift),
        };
        if at >= call.code.count() {
            self.lacks_argument(call, n);
            return false;
        }
        let t = self.type_of_arg(call, at as usize);
        // The parts of a texture are its elements, and those of a place are what is there.
        let inner = match t {
            Type::Texture(t) => self.m.ty(t.elem),
            Type::Ptr { to, .. } => self.m.ty(to),
            t => t,
        };
        let new = match p {
            Piece::Arg(_) => text!("({})", self.given(call, at as usize).text),
            Piece::Type(_) => self.name_of_type(call, at as usize),
            Piece::Literal(_) => {
                let known = call.args[at as usize].as_const::<ConstId>();
                match known.map(|c| self.m.consts.get(c)) {
                    Some(&Const::String(n)) => self.names.get(n).into(),
                    Some(&Const::Scalar(Scalar::Bool, b)) => text!("{}", b != 0),
                    Some(&Const::Scalar(s, b)) if s.is_signed() => text!("{}", b as i64),
                    Some(&Const::Scalar(s, b)) if s.is_int() => text!("{b}"),
                    Some(&Const::Zero(_)) => "0".into(),
                    _ => {
                        self.wrong_text(
                            text!(
                                "the code of '{}' writes argument {n} as it is, but this call gives something that is no constant",
                                call.code.name
                            ),
                            "pass a whole number or a text, or write '$' and the number without the '!'".into(),
                        );
                        return false;
                    }
                }
            }
            _ => {
                let (Some(s), Some(width)) = (inner.scalar(), inner.width()) else {
                    self.wrong_text(
                        text!(
                            "the code of '{}' asks for the components of argument {n}, which has none",
                            call.code.name
                        ),
                        "write '$0' for the first argument as a whole".into(),
                    );
                    return false;
                };
                let letters = "xyzw";
                let last = (width as usize).clamp(1, 4) - 1;
                match p {
                    Piece::Scalar(_) => scalar_name(lang, s).into(),
                    Piece::Count(_) => text!("{width}"),
                    Piece::First(_) => letters[..last].into(),
                    Piece::Last(_) => letters[last..=last].into(),
                    _ => self.padded(call, at as usize, s, width),
                }
            }
        };
        f.out.push_str(&new);
        true
    }
    /// The same for the pieces that are not about one argument.
    fn other_piece(&mut self, call: &Call<'_>, p: Piece<'_>, f: &mut Filling<'_>) -> bool {
        let count = call.code.count();
        // What a text can say about a texture is about the first argument.
        let texture = match call.args.first().filter(|_| count > 0) {
            Some(_) => match self.type_of_arg(call, 0) {
                Type::Texture(t) => Some(t),
                _ => None,
            },
            None => None,
        };
        match p {
            Piece::Text(t) => f.out.push_str(t),
            Piece::Nothing => {}
            Piece::Args(first) => {
                for n in first.saturating_add_signed(f.shift)..count {
                    let comma = if n > first.saturating_add_signed(f.shift) {
                        ", "
                    } else {
                        ""
                    };
                    f.out.push_str(comma);
                    let e = self.given(call, n as usize);
                    f.out.push_str(&e.arg(self.lang));
                }
            }
            Piece::ResultType => {
                let name = match call.result {
                    Some(t) => match self.m.ty(t) {
                        Type::Texture(t) => self.type_name(t.elem),
                        _ => self.type_name(t),
                    },
                    None => "void".into(),
                };
                f.out.push_str(&name);
            }
            Piece::Extra(n) => {
                let at = count.saturating_add(n) as usize;
                if at >= call.args.len() {
                    self.wrong_text(
                        text!(
                            "the code of '{}' names value {n} behind it, which is not there",
                            call.code.name
                        ),
                        "write the values after the text, with commas between them: '$[0]' is the first".into(),
                    );
                    return false;
                }
                let new = if call.code.is_type(at as u32) {
                    self.name_of_type(call, at)
                } else {
                    self.given(call, at).primary()
                };
                f.out.push_str(&new);
            }
            Piece::Sampled => {
                let Some(t) = texture else {
                    return self.lacks_texture(call);
                };
                if t.combined {
                    f.shift = -1;
                    let e = self.given(call, 0);
                    f.out.push_str(&e.text);
                    return true;
                }
                if count < 2 {
                    self.lacks_argument(call, 1);
                    return false;
                }
                let [a, b] = [self.given(call, 0), self.given(call, 1)];
                let sampler = self.type_of_arg(call, 1);
                let new = match self.lang {
                    Lang::Glsl => {
                        let compare = matches!(sampler, Type::Sampler { compare: true });
                        self.combined_glsl(&t, &a, Some(&b), compare)
                    }
                    _ => text!("({}, {})", a.text, b.text),
                };
                f.out.push_str(&new);
            }
            Piece::SkipSampler => {
                let second = (count > 1).then(|| self.type_of_arg(call, 1));
                if matches!(second, Some(Type::Sampler { .. })) {
                    f.shift = 1;
                }
            }
            Piece::Cast => {
                let Some(t) = texture else {
                    return self.lacks_texture(call);
                };
                if self.m.ty(t.elem).scalar() == Some(Scalar::F16) {
                    let name = self.type_name(t.elem);
                    f.out.push_str(&text!("{name}("));
                    f.casts += 1;
                }
            }
            Piece::Width => {
                let Some(t) = texture else {
                    return self.lacks_texture(call);
                };
                // Comparing gives a single number, whatever the texture holds.
                f.out.push_str(match self.m.ty(t.elem).width() {
                    _ if t.depth => "",
                    Some(1) => ".x",
                    Some(2) => ".xy",
                    Some(3) => ".xyz",
                    _ => "",
                });
            }
            p => {
                let what = match p {
                    Piece::Unknown(t) => t,
                    _ => "$",
                };
                self.wrong_text(
                    text!(
                        "'{what}' has no meaning in the code of '{}'",
                        call.code.name
                    ),
                    "write '$0' for the first argument, and '$T0' for its type".into(),
                );
                return false;
            }
        }
        true
    }
    fn lacks_argument(&mut self, call: &Call<'_>, n: u32) {
        let (count, help) = match call.code.count() {
            0 => ("there are no arguments".into(), "give it a parameter"),
            1 => (
                "there is only one argument".into(),
                "the first argument is '$0'",
            ),
            n => (
                text!("there are only {n} arguments"),
                "the first argument is '$0'",
            ),
        };
        let name = call.code.name;
        self.wrong_text(
            text!("the code of '{name}' names argument {n}, but {count}"),
            help.into(),
        );
    }
    fn lacks_data(&mut self, call: &Call<'_>, n: usize) {
        self.wrong_text(
            text!(
                "the code of '{}' names argument {n}, which has a type without data",
                call.code.name
            ),
            "remove it from the text, or give its type a field".into(),
        );
    }
    fn lacks_texture(&mut self, call: &Call<'_>) -> bool {
        self.wrong_text(
            text!(
                "the code of '{}' is about a texture, but the first argument is none",
                call.code.name
            ),
            "make the texture the first parameter".into(),
        );
        false
    }

    fn type_of_arg(&self, call: &Call<'_>, n: usize) -> Type {
        self.val_type(self.body(), call.args[n])
    }
    /// The type of an operand as a text names it: for a texture that of its elements.
    fn name_of_type(&mut self, call: &Call<'_>, n: usize) -> Text {
        let ty = match call.args[n].operand::<ConstId>() {
            Operand::Value(v) => Some(self.body().values[v]),
            Operand::Const(c) => match *self.m.consts.get(c) {
                Const::Composite(t, _)
                | Const::Zero(t)
                | Const::Undef(t)
                | Const::Calc { ty: t, .. } => Some(t),
                _ => None,
            },
        };
        match (self.type_of_arg(call, n), ty) {
            (Type::Texture(t), _) => self.type_name(t.elem),
            // A buffer is a variable that holds an array here, and no object with a type.
            (Type::StructuredBuffer { elem, .. }, _) if self.lang == Lang::Wgsl => {
                text!("array<{}>", self.type_name(elem))
            }
            (Type::Void, _) => {
                self.lacks_data(call, n);
                "void".into()
            }
            (Type::Ptr { to, space }, _) if space != Space::Device => self.place_type(to, space),
            (_, Some(ty)) => self.type_name(ty),
            (t, None) => self.shape_name(t),
        }
    }
    /// An argument as the text gets it: a value, or a place of which Metal wants the address.
    fn given(&mut self, call: &Call<'_>, n: usize) -> Expr {
        let t = self.type_of_arg(call, n);
        if t == Type::Void {
            self.lacks_data(call, n);
            return Expr::atom("0");
        }
        let e = self.passed(call.args[n], call.code.name);
        let Type::Ptr { space, .. } = t else {
            return e;
        };
        if self.lang == Lang::Metal && call.code.is_atomic(n as u32) {
            // What the text does with the place is not known, and every type that can be atomic can be read.
            return Expr::new(self.atomic_place(Atomic::Load, &e, t), Prec::Prefix);
        }
        if self.lang == Lang::Metal || space == Space::Device {
            return Expr::new(self.address(&e), Prec::Prefix);
        }
        e
    }
    /// An argument of code that the target itself has to understand, so a place has to look there as the program says.
    pub fn passed(&mut self, v: Val, name: &str) -> Expr {
        let e = self.val(v);
        let how = e.stored;
        let is_changed = how.packed && self.lang != Lang::Metal
            || how.native.is_some()
            || how.each.is_some()
            || how.address;
        if is_changed && matches!(self.val_type(self.body(), v), Type::Ptr { .. }) {
            self.unsupported(format_args!(
                "a place that {} stores in another form, as an argument of '{name}'",
                self.lang.name()
            ));
        }
        e
    }
    /// An argument before a `.` or a `[`, where a place stands for itself in all languages.
    fn place_of(&mut self, call: &Call<'_>, n: usize) -> Expr {
        match self.type_of_arg(call, n) {
            Type::Ptr { space, .. } if space != Space::Device => self.val(call.args[n]),
            _ => self.given(call, n),
        }
    }
    /// The type of a place. Only languages with pointers have one that differs from the type of what is there.
    fn place_type(&mut self, to: TypeId, space: Space) -> Text {
        let name = self.type_name(to);
        match self.lang {
            Lang::Metal => {
                let space = match space {
                    Space::Shared => "threadgroup",
                    Space::Uniform | Space::Push => "constant",
                    Space::Storage | Space::Device | Space::Handle => "device",
                    _ => "thread",
                };
                text!("{name} {space}*")
            }
            Lang::Wgsl => {
                let space = match space {
                    Space::Shared => "workgroup",
                    Space::Uniform | Space::Push => "uniform",
                    Space::Storage => return text!("ptr<storage, {name}, read_write>"),
                    Space::Private => "private",
                    _ => "function",
                };
                text!("ptr<{space}, {name}>")
            }
            _ => name,
        }
    }
    /// A number or vector with zeros behind it, so that there are four.
    fn padded(&mut self, call: &Call<'_>, n: usize, s: Scalar, width: u32) -> Text {
        let e = self.given(call, n);
        if width >= 4 {
            return text!("({})", e.text);
        }
        let name = self.shape_name(Type::Vector(s, 4));
        let zero = if s == Scalar::Bool { "false" } else { "0" };
        let mut args = List::from([e.arg(self.lang)]);
        args.extend((width..4).map(|_| Text::from(zero)));
        Expr::call(&name, &args).text
    }
}

/// A text while its pieces are being replaced.
struct Filling<'a> {
    /// What to add to the numbers of the arguments after the first one, because the author counts other ones than there are.
    shift: i32,
    /// How many parentheses are still open.
    casts: u32,
    out: &'a mut Text,
}
