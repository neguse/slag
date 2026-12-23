//! Instructions on buffers.

use super::Emitter;
use super::expr::{Expr, Prec};
use super::ops::LETTERS;
use slag_base::{List, Text, text};
use slag_ir::*;

impl Emitter<'_> {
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
        match inst.op {
            Op::ConstPtr => {
                let how = self.target_stored(types[0], traits);
                let is_struct = matches!(types[0],
                    Type::ConstantBuffer { elem, .. } | Type::ParameterBlock { elem, .. }
                        if matches!(self.m.ty(elem), Type::Struct(_)));
                match lang {
                    Lang::Metal => Expr::deref(buffer),
                    Lang::Glsl if !is_struct => buffer.member(lang, "_data"),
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
                    let n = Expr::atom(text!("uint({}._data.length())", buffer.primary()));
                    self.in_bytes(n, types[0])
                }
                _ => {
                    self.unsupported("the length of a buffer in metal");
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
            Op::BufCount | Op::BufAppend | Op::BufConsume => {
                self.unsupported(format_args!(
                    "{}, which needs a second buffer for the counter, in {}",
                    inst.op.name(),
                    lang.name()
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
                        self.raw_metal(&name, buffer, &args[1], types[0])
                    }
                    // Atomic instructions on raw buffers are methods of the buffer. `threads` writes them.
                    Lang::Hlsl => buffer.clone(),
                    _ => {
                        if let Type::Ptr { to, .. } = t
                            && self.m.ty(to) != Type::Scalar(Scalar::U32)
                        {
                            self.unsupported(format_args!(
                                "atomic instructions on a raw buffer that are not on uint in {}",
                                lang.name()
                            ));
                        }
                        self.word(buffer, &args[1], 0).stored(how)
                    }
                }
            }
            Op::ByteLoad => self.byte_load(buffer, &args[1], types[0], t),
            _ => self.byte_store(buffer, args, types),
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
    fn raw_metal(&mut self, ty: &str, buffer: &Expr, offset: &Expr, t: Type) -> Expr {
        let read = matches!(
            t,
            Type::ByteBuffer {
                access: Access::Read
            }
        );
        let c = if read { "const " } else { "" };
        Expr::new(
            text!(
                "*({c}{ty} device*)(({c}uchar device*){} + {})",
                buffer.primary(),
                offset.at(Prec::Multiplicative)
            ),
            Prec::Prefix,
        )
    }

    /// The 32-bit word of a raw buffer that contains the byte `offset + 4 * k`.
    fn word(&mut self, buffer: &Expr, offset: &Expr, k: u32) -> Expr {
        let lang = self.lang;
        let base = if lang == Lang::Glsl {
            buffer.member(lang, "_data")
        } else {
            buffer.clone()
        };
        // Offsets are often constants, and then the index is one too.
        let digits = offset
            .text
            .trim_start_matches("u32(")
            .trim_end_matches([')', 'U']);
        if let Ok(n) = digits.parse::<u32>() {
            let e = super::literal::scalar(lang, Scalar::U32, (n / 4 + k) as u64);
            return base.index(&e.text);
        }
        let number = |n: u32| super::literal::scalar(lang, Scalar::U32, n as u64);
        let index = Expr::infix(lang, "/", Prec::Multiplicative, offset, &number(4));
        let index = if k == 0 {
            index
        } else {
            Expr::infix(lang, "+", Prec::Additive, &index, &number(k))
        };
        base.index(&index.text)
    }

    fn byte_load(&mut self, buffer: &Expr, offset: &Expr, from: Type, t: Type) -> Expr {
        let lang = self.lang;
        let n = t.width().unwrap_or(1);
        let Some(s) = t.scalar() else {
            self.unsupported("reading an aggregate from a raw buffer at once");
            return Expr::atom("0");
        };
        let name = self.shape_name(t);
        match lang {
            Lang::Metal => {
                if n == 1 {
                    return self.raw_metal(&name, buffer, offset, from);
                }
                // A packed vector needs only the alignment of its components.
                let place = self.raw_metal(&text!("packed_{name}"), buffer, offset, from);
                Expr::call(&name, &[place.text])
            }
            Lang::Hlsl => {
                let o = offset.arg(lang);
                let b = buffer.primary();
                if s.bits() != 32 {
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
                    let part = match s.bits() {
                        32 => {
                            let w = self.read_word(buffer, offset, k, from);
                            self.word_as(&w, s)
                        }
                        64 if lang == Lang::Glsl => {
                            let [a, b] =
                                [0, 1].map(|j| self.read_word(buffer, offset, 2 * k + j, from));
                            let pair = text!("packUint2x32(uvec2({}, {}))", a.text, b.text);
                            match s {
                                Scalar::U64 => pair,
                                Scalar::I64 => text!("int64_t({pair})"),
                                _ => text!("uint64BitsToDouble({pair})"),
                            }
                        }
                        _ => {
                            self.unsupported(format_args!(
                                "reading {} from a raw buffer in {}",
                                s.name(),
                                lang.name()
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

    fn byte_store(&mut self, buffer: &Expr, args: &[Expr], types: &[Type]) -> Expr {
        let lang = self.lang;
        let (offset, value, t) = (&args[1], &args[2], types[2]);
        let n = t.width().unwrap_or(1);
        let Some(s) = t.scalar() else {
            self.unsupported("writing an aggregate to a raw buffer at once");
            return Expr::atom("0");
        };
        let name = self.shape_name(t);
        match lang {
            Lang::Metal => {
                let ty = if n == 1 { name } else { text!("packed_{name}") };
                let place = self.raw_metal(&ty, buffer, offset, types[0]);
                Expr::new(text!("{} = {}", place.text, value.text), Prec::Braces)
            }
            Lang::Hlsl => {
                let b = buffer.primary();
                let (o, v) = (offset.arg(lang), value.arg(lang));
                if s.bits() != 32 {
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
                                lang.name()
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
