//! Instructions on buffers.

use super::Emitter;
use super::expr::{Expr, Prec};
use super::ops::LETTERS;
use slag_base::{List, Text, text};
use slag_ir::*;

/// The name of a type between `<` and `>`. HLSL takes `>>` for a shift.
fn as_argument(name: Text) -> Text {
    match name.ends_with('>') {
        true => text!("{name} "),
        false => name,
    }
}

impl Emitter<'_> {
    /// The resource whose number the host has written into the memory of Metal.
    ///
    /// The language converts no number to a texture, but both are the same 64 bits.
    pub fn numbered_resource(&mut self, number: &Expr, types: &[Type], t: Type) -> Expr {
        let f = self.helper("resource_at", |name| {
            text!(
                "template<typename T>\nT {name}(ulong number)\n{{\n    return reinterpret_cast<thread const T&>(number);\n}}\n"
            )
        });
        let ty = as_argument(self.resource_type(t, None));
        let number = match types.first() {
            Some(Type::Vector(..)) => Expr::call("as_type<ulong>", &[number.arg(self.lang)]),
            _ => number.clone(),
        };
        Expr::call(&text!("{f}<{ty}>"), &[number.arg(self.lang)])
    }
    /// Whether the text for a raw buffer contains an operand more than once.
    pub fn bytes_repeat(&self, body: &Body<Target>, i: InstId, k: usize) -> bool {
        let inst = &body.insts[i];
        let ty = match inst.op {
            Op::ByteLoad => body.result(i).map(|v| self.m.ty(body.values[v])),
            Op::ByteStore => Some(self.val_type(body, body.args(i)[2])),
            _ => None,
        };
        let words = ty.is_some_and(|t| {
            t.width().unwrap_or(1) > 1 || t.scalar().is_some_and(|s| s.bits() != 32)
        });
        matches!(self.lang, Lang::Wgsl | Lang::Glsl) && words && k > 0
    }

    pub fn buffer(&mut self, i: InstId, args: &[Expr], types: &[Type], t: Type) -> Expr {
        let body = self.body();
        let inst = &body.insts[i];
        let lang = self.lang;
        let traits = self.traits_of(body, body.args(i)[0]);
        let buffer = &args[0];
        let global = self.resource_of(body, &self.frame.plan.defs, body.args(i)[0]);
        // WGSL does not divide an `i32` by a `u32`.
        let raw = matches!(inst.op, Op::ByteLoad | Op::ByteStore | Op::BytePtr);
        let mut args: List<Expr> = args.iter().cloned().collect();
        if raw && lang == Lang::Wgsl {
            args[1] = self.cast(&args[1], types[1], Type::Scalar(Scalar::U32));
        }
        let args = &args[..];
        match inst.op {
            Op::ConstPtr => {
                let how = self.target_stored(types[0], traits);
                let is_struct = matches!(types[0],
                    Type::ConstantBuffer { elem, .. }
                        | Type::ParameterBlock { elem, .. }
                        | Type::StructuredBuffer { elem, .. }
                        if matches!(self.m.ty(elem), Type::Struct(_)));
                match lang {
                    Lang::Metal => Expr::deref(buffer),
                    Lang::Glsl if !is_struct => buffer.member(lang, "_data"),
                    Lang::Hlsl if !is_struct && global.is_some_and(|g| self.names_content(g)) => {
                        buffer.member(lang, "_data")
                    }
                    _ => buffer.clone(),
                }
                .stored(how)
            }
            Op::BufPtr => {
                let how = self.target_stored(types[0], traits);
                let index = self.index_text(&args[1], body.args(i)[1]);
                let base = if lang == Lang::Glsl {
                    buffer.member(lang, "_data")
                } else {
                    buffer.clone()
                };
                base.index(&index).stored(how)
            }
            Op::BufLen => match lang {
                Lang::Wgsl => {
                    let n = Expr::atom(text!("arrayLength(&{})", buffer.primary()));
                    self.in_bytes(n, types[0])
                }
                Lang::Glsl => {
                    let array = match (self.m.open_member(types[0]), types[0]) {
                        (Some(field), Type::StructuredBuffer { elem, .. }) => {
                            let content = self.m.ty(elem);
                            self.field(buffer, content, field)
                        }
                        _ => buffer.member(lang, "_data"),
                    };
                    let n = Expr::atom(text!("uint({}.length())", array.primary()));
                    self.in_bytes(n, types[0])
                }
                _ => {
                    self.unsupported("the length of a buffer in Metal");
                    Expr::atom("0U")
                }
            },
            Op::BufCount if lang == Lang::Hlsl => {
                let f = match inst.data as i32 {
                    1 => "IncrementCounter",
                    -1 => "DecrementCounter",
                    _ => {
                        self.unsupported("changing a counter by more than one");
                        "IncrementCounter"
                    }
                };
                Expr::atom(text!("{}.{f}()", buffer.primary()))
            }
            Op::BufAppend if lang == Lang::Hlsl => {
                Expr::atom(text!("{}.Append({})", buffer.primary(), args[1].arg(lang)))
            }
            Op::BufConsume if lang == Lang::Hlsl => {
                Expr::atom(text!("{}.Consume()", buffer.primary()))
            }
            Op::BufCount if let (Lang::Glsl, Some(g)) = (lang, global) => {
                let counter = self.view_glsl(g, buffer, Scalar::U32, 1);
                let place = counter.member(lang, "_data").index("0").text;
                let by = inst.data as i32;
                let step = super::literal::scalar(lang, Scalar::U32, inst.data as u64).text;
                let old = Expr::atom(text!("atomicAdd({place}, {step})"));
                // An increment gives the number before it, a decrement the one after it.
                if by < 0 {
                    let by = Expr::atom(text!("{}U", by.unsigned_abs()));
                    Expr::infix(lang, "-", Prec::Additive, &old, &by)
                } else {
                    old
                }
            }
            Op::BufCount | Op::BufAppend | Op::BufConsume => {
                self.unsupported(format_args!(
                    "{}, which needs a second buffer for the counter, in {}",
                    inst.op.name(),
                    lang.title()
                ));
                Expr::atom("0")
            }
            Op::BytePtr => {
                let how = self.target_stored(types[0], traits);
                match lang {
                    Lang::Metal => {
                        let Type::Ptr { to, .. } = t else {
                            return buffer.clone();
                        };
                        let name = self.type_name(to);
                        self.raw_metal(global, &name, buffer, &args[1], types[0])
                    }
                    // Atomic instructions on raw buffers are methods of the buffer. `threads` writes them.
                    Lang::Hlsl => buffer.clone(),
                    _ => {
                        let to = match t {
                            Type::Ptr { to, .. } => self.m.ty(to),
                            t => t,
                        };
                        if to == Type::Scalar(Scalar::U32) {
                            return self.word(buffer, &args[1], 0).stored(how);
                        }
                        if let (Lang::Glsl, Some(s), Some(n), Some(g)) =
                            (lang, to.scalar(), to.width(), global)
                        {
                            // The address of a vector is that of an element that is one, because GLSL has no other for the whole.
                            let view = self.view_glsl(g, buffer, s, n).member(lang, "_data");
                            return view.index(&self.element_at(&args[1], s.bits() / 8 * n, 0));
                        }
                        self.unsupported(format_args!(
                            "atomic instructions on a raw buffer that are not on uint in {}",
                            lang.title()
                        ));
                        Expr::atom("0")
                    }
                }
            }
            Op::ByteLoad => self.byte_load(global, buffer, &args[1], types[0], t),
            _ => self.byte_store(global, buffer, args, types),
        }
    }

    fn in_bytes(&mut self, n: Expr, t: Type) -> Expr {
        if matches!(t, Type::ByteBuffer { .. }) {
            let four = super::literal::scalar(self.lang, Scalar::U32, 4);
            Expr::infix(self.lang, "*", Prec::Multiplicative, &n, &four)
        } else {
            n
        }
    }

    /// The place of a value in a raw buffer in MSL.
    fn raw_metal(
        &mut self,
        global: Option<GlobalId>,
        ty: &str,
        buffer: &Expr,
        offset: &Expr,
        t: Type,
    ) -> Expr {
        let read = matches!(
            t,
            Type::ByteBuffer {
                access: Access::Read
            }
        );
        let c = if read { "const " } else { "" };
        // The compiler looks at the type of the pointer that is used in the end.
        let seen = self.coherent_metal(global);
        Expr::new(
            text!(
                "*({c}{ty} {seen}device*)(({c}uchar {seen}device*){} + {})",
                buffer.primary(),
                offset.at(Prec::Multiplicative)
            ),
            Prec::Prefix,
        )
    }

    /// The 32-bit word of a raw buffer that contains the byte `offset + 4 * k`.
    fn word(&mut self, buffer: &Expr, offset: &Expr, k: u32) -> Expr {
        let base = if self.lang == Lang::Glsl {
            buffer.member(self.lang, "_data")
        } else {
            buffer.clone()
        };
        base.index(&self.element_at(offset, 4, k))
    }
    /// An element of a raw buffer of GLSL that is seen as an array of another type.
    fn viewed(&mut self, g: GlobalId, buffer: &Expr, s: Scalar, offset: &Expr, k: u32) -> Expr {
        let view = self.view_glsl(g, buffer, s, 1).member(self.lang, "_data");
        view.index(&self.element_at(offset, s.bits() / 8, k))
    }
    /// The index of the element of some size that is `k` elements behind an offset.
    fn element_at(&mut self, offset: &Expr, bytes: u32, k: u32) -> Text {
        let lang = self.lang;
        if let Some(n) = literal_offset(offset) {
            // An index that is added up while the shader runs also starts again at zero.
            let n = (n / bytes).wrapping_add(k);
            return super::literal::scalar(lang, Scalar::U32, n as u64).text;
        }
        let number = |n: u32| super::literal::scalar(lang, Scalar::U32, n as u64);
        let index = match bytes {
            1 => offset.clone(),
            n => Expr::infix(lang, "/", Prec::Multiplicative, offset, &number(n)),
        };
        if k == 0 {
            index.text
        } else {
            Expr::infix(lang, "+", Prec::Additive, &index, &number(k)).text
        }
    }

    /// The offset that is some bytes behind another one.
    fn further(&mut self, offset: &Expr, bytes: u32) -> Expr {
        let number = |n: u32| super::literal::scalar(self.lang, Scalar::U32, n as u64);
        match (literal_offset(offset), bytes) {
            (Some(n), _) => number(n.wrapping_add(bytes)),
            (None, 0) => offset.clone(),
            (None, n) => Expr::infix(self.lang, "+", Prec::Additive, offset, &number(n)),
        }
    }

    fn byte_load(
        &mut self,
        global: Option<GlobalId>,
        buffer: &Expr,
        offset: &Expr,
        from: Type,
        t: Type,
    ) -> Expr {
        let lang = self.lang;
        let n = t.width().unwrap_or(1);
        let Some(s) = t.scalar() else {
            self.internal("'byte_load' gives something other than a scalar or a vector");
            return Expr::atom("0");
        };
        let name = self.shape_name(t);
        match lang {
            // The bytes of a raw buffer are aligned like words, and a pointer to a longer number would promise more.
            Lang::Metal if s.bits() == 64 => {
                let parts = halves(n).map(|(k, count)| {
                    let words = text!("uint{}", 2 * count);
                    let at = self.further(offset, 8 * k);
                    let place = self.raw_metal(global, &text!("packed_{words}"), buffer, &at, from);
                    let ty = super::types::vector_name(lang, s, count);
                    text!("as_type<{ty}>({words}({}))", place.text)
                });
                let parts: List<Text> = parts.collect();
                match &parts[..] {
                    [one] => Expr::atom(one.clone()),
                    all => Expr::call(&name, all),
                }
            }
            Lang::Metal => {
                if n == 1 {
                    return self.raw_metal(global, &name, buffer, offset, from);
                }
                // A packed vector needs only the alignment of its components.
                let place = self.raw_metal(global, &text!("packed_{name}"), buffer, offset, from);
                Expr::call(&name, &[place.text])
            }
            Lang::Hlsl => {
                let o = offset.arg(lang);
                let b = buffer.primary();
                let name = as_argument(name);
                if s.bits() != 32 || t.width().is_none() {
                    return Expr::atom(text!("{b}.Load<{name}>({o})"));
                }
                let count = if n == 1 { Text::new() } else { text!("{n}") };
                let words = Expr::atom(text!("{b}.Load{count}({o})"));
                match s {
                    Scalar::U32 => words,
                    Scalar::I32 => Expr::call("asint", &[words.text]),
                    _ => Expr::call("asfloat", &[words.text]),
                }
            }
            _ => {
                let mut parts: List<Text> = List::new();
                for k in 0..n {
                    let part = match (s.bits(), global) {
                        (32, _) => {
                            let w = self.read_word(buffer, offset, k, from);
                            self.word_as(&w, s)
                        }
                        (64, _) if lang == Lang::Glsl => {
                            let [a, b] =
                                [0, 1].map(|j| self.read_word(buffer, offset, 2 * k + j, from));
                            let pair = text!("packUint2x32(uvec2({}, {}))", a.text, b.text);
                            match s {
                                Scalar::U64 => pair,
                                Scalar::I64 => text!("int64_t({pair})"),
                                _ => text!("uint64BitsToDouble({pair})"),
                            }
                        }
                        (16, _) if lang == Lang::Wgsl && s == Scalar::F16 => {
                            self.half_wgsl(buffer, offset, 2 * k, from)
                        }
                        (8 | 16, Some(g)) if lang == Lang::Glsl => {
                            self.viewed(g, buffer, s, offset, k).text
                        }
                        _ => {
                            self.unsupported(format_args!(
                                "reading {} from a raw buffer in {}",
                                s.name(),
                                lang.title()
                            ));
                            "0".into()
                        }
                    };
                    parts.push(part);
                }
                if n == 1 {
                    Expr::atom(parts[0].clone())
                } else {
                    Expr::call(&name, &parts)
                }
            }
        }
    }
    /// A 16-bit float of a raw buffer in WGSL, which has only 32-bit words, `more` bytes behind an offset.
    fn half_wgsl(&mut self, buffer: &Expr, offset: &Expr, more: u32, from: Type) -> Text {
        let lang = self.lang;
        let number = |n: u32| super::literal::scalar(lang, Scalar::U32, n as u64);
        let at = self.further(offset, more);
        let w = self.read_word(buffer, &at, 0, from);
        let which = match literal_offset(&at) {
            Some(n) => text!(".{}", LETTERS[(n / 2 % 2) as usize]),
            None => {
                let half = Expr::infix(lang, "/", Prec::Multiplicative, &at, &number(2));
                let odd = Expr::infix(lang, "%", Prec::Multiplicative, &half, &number(2));
                text!("[{}]", odd.text)
            }
        };
        // `unpack2x16float` would go through 32 bits, which can change the bits of what is no number.
        text!("bitcast<vec2<f16>>({}){which}", w.text)
    }
    fn read_word(&mut self, buffer: &Expr, offset: &Expr, k: u32, from: Type) -> Expr {
        let w = self.word(buffer, offset, k);
        // A buffer with atomic elements is read with atomic functions everywhere.
        let atomic = self.lang == Lang::Wgsl && self.is_atomic_buffer(buffer) && from.is_resource();
        if atomic {
            Expr::atom(text!("atomicLoad(&{})", w.text))
        } else {
            w
        }
    }
    fn is_atomic_buffer(&self, buffer: &Expr) -> bool {
        self.globals
            .iter()
            .any(|(g, e)| e.text == buffer.text && self.traits.get(g).is_some_and(|t| t.atomic))
    }
    /// The bits of a `uint` as another 32-bit type.
    fn word_as(&self, w: &Expr, s: Scalar) -> Text {
        match (self.lang, s) {
            (_, Scalar::U32) => w.text.clone(),
            (Lang::Wgsl, s) => text!(
                "bitcast<{}>({})",
                super::types::scalar_name(self.lang, s),
                w.text
            ),
            (_, Scalar::I32) => text!("int({})", w.text),
            _ => text!("uintBitsToFloat({})", w.text),
        }
    }

    fn byte_store(
        &mut self,
        global: Option<GlobalId>,
        buffer: &Expr,
        args: &[Expr],
        types: &[Type],
    ) -> Expr {
        let lang = self.lang;
        let (offset, value, t) = (&args[1], &args[2], types[2]);
        let n = t.width().unwrap_or(1);
        let Some(s) = t.scalar() else {
            self.internal("'byte_store' takes something other than a scalar or a vector");
            return Expr::atom("0");
        };
        let name = self.shape_name(t);
        match lang {
            Lang::Metal if s.bits() == 64 => {
                let mut lines: List<Text> = List::new();
                for (k, count) in halves(n) {
                    let words = text!("uint{}", 2 * count);
                    let at = self.further(offset, 8 * k);
                    let place =
                        self.raw_metal(global, &text!("packed_{words}"), buffer, &at, types[0]);
                    let part = match (n, k) {
                        (1 | 2, _) => value.clone(),
                        (3, 2) => value.member(lang, "z"),
                        (_, 0) => value.member(lang, "xy"),
                        _ => value.member(lang, "zw"),
                    };
                    lines.push(text!("{} = as_type<{words}>({})", place.text, part.text));
                }
                let last = lines.pop().unwrap_or_default();
                for l in &lines {
                    self.put(text!("{l};"));
                }
                Expr::new(last, Prec::Braces)
            }
            Lang::Metal => {
                let ty = if n == 1 { name } else { text!("packed_{name}") };
                let place = self.raw_metal(global, &ty, buffer, offset, types[0]);
                Expr::new(text!("{} = {}", place.text, value.text), Prec::Braces)
            }
            Lang::Hlsl => {
                let b = buffer.primary();
                let name = as_argument(name);
                let (o, v) = (offset.arg(lang), value.arg(lang));
                if s.bits() != 32 || t.width().is_none() {
                    return Expr::atom(text!("{b}.Store<{name}>({o}, {v})"));
                }
                let count = if n == 1 { Text::new() } else { text!("{n}") };
                let v = if s == Scalar::U32 {
                    v
                } else {
                    text!("asuint({v})")
                };
                Expr::atom(text!("{b}.Store{count}({o}, {v})"))
            }
            _ => {
                let mut lines: List<Text> = List::new();
                for k in 0..n {
                    let part = if n == 1 {
                        value.clone()
                    } else {
                        value.member(lang, LETTERS[k as usize])
                    };
                    if let (Lang::Glsl, 8 | 16, Some(g)) = (lang, s.bits(), global) {
                        let place = self.viewed(g, buffer, s, offset, k);
                        lines.push(text!("{} = {}", place.text, part.text));
                        continue;
                    }
                    let words: List<Text> = match (s, s.bits()) {
                        (Scalar::U32, _) => List::from([part.text]),
                        (_, 32) if lang == Lang::Wgsl => {
                            List::from([text!("bitcast<u32>({})", part.text)])
                        }
                        (Scalar::I32, _) => List::from([text!("uint({})", part.text)]),
                        (_, 32) => List::from([text!("floatBitsToUint({})", part.text)]),
                        (_, 64) if lang == Lang::Glsl => {
                            let bits = match s {
                                Scalar::F64 => text!("doubleBitsToUint64({})", part.text),
                                Scalar::I64 => text!("uint64_t({})", part.text),
                                _ => part.text,
                            };
                            List::from([
                                text!("unpackUint2x32({bits}).x"),
                                text!("unpackUint2x32({bits}).y"),
                            ])
                        }
                        _ if lang == Lang::Wgsl && s.bits() < 32 => {
                            let message = "byte-address buffer stores of 8- or 16-bit values are not supported in WGSL";
                            let help = "write four bytes at once";
                            self.lacks(56112, message.into(), help.into());
                            List::new()
                        }
                        _ => {
                            self.unsupported(format_args!(
                                "writing {} to a raw buffer in {}",
                                s.name(),
                                lang.title()
                            ));
                            List::new()
                        }
                    };
                    let size = words.len() as u32;
                    for (j, w) in words.iter().enumerate() {
                        let place = self.word(buffer, offset, k * size + j as u32);
                        lines.push(if lang == Lang::Wgsl && self.is_atomic_buffer(buffer) {
                            text!("atomicStore(&{}, {w})", place.text)
                        } else {
                            text!("{} = {w}", place.text)
                        });
                    }
                }
                let last = lines.pop().unwrap_or_default();
                for l in &lines {
                    self.put(text!("{l};"));
                }
                Expr::new(last, Prec::Braces)
            }
        }
    }

    /// Instructions on resources that are a statement in some language. Tells whether it was one.
    pub fn resource_statement(&mut self, i: InstId) -> bool {
        let body = self.body();
        let op = body.insts[i].op;
        if matches!(op, Op::Atomic | Op::TexAtomic) {
            return self.atomic_statement(i);
        }
        if self.lang != Lang::Hlsl
            || !matches!(
                op,
                Op::TexSize | Op::TexLevels | Op::TexSamples | Op::BufLen
            )
        {
            return false;
        }
        self.dimensions_hlsl(i);
        true
    }
}

/// The pairs that a vector of 64-bit components has in MSL, where bits change their type for at most four words at once.
/// Each has the first component and their number.
fn halves(n: u32) -> impl Iterator<Item = (u32, u32)> {
    (0..n).step_by(2).map(move |k| (k, (n - k).min(2)))
}

/// The number, if an offset is one. Offsets are often constants, and then the index is one too.
fn literal_offset(offset: &Expr) -> Option<u32> {
    let digits = offset.text.trim_start_matches("u32(");
    digits.trim_end_matches([')', 'U']).parse().ok()
}
