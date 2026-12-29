//! What only a stage or a device has: inputs computed for another place, clocks, and the end of a program.

use super::*;
use crate::limits::{BEYOND, refusal};

impl Emitter<'_> {
    /// Instructions with a result.
    pub fn stage_value(&mut self, i: &Inst, args: &[Expr], t: Type) -> Expr {
        let mut texts: List<Text> = args.iter().map(|a| a.arg(self.lang)).collect();
        if let (Op::Attribute, Type::Matrix { rows, cols, .. }) = (i.op, t)
            && self.platform.is_old_hlsl()
        {
            // FXC breaks off without a message unless each value lies in one register.
            let parts = (0..rows).flat_map(|r| (0..cols).map(move |c| (r, c)));
            let parts: List<Text> = parts
                .map(|(r, c)| {
                    let one = Expr::atom(text!("{}._m{r}{c}", args[0].primary()));
                    let mut all: List<Expr> = args.iter().cloned().collect();
                    all[0] = one;
                    let one = Type::Scalar(t.scalar().unwrap_or(Scalar::F32));
                    self.stage_value(i, &all, one).text
                })
                .collect();
            return Expr::call(&self.shape_name(t), &parts);
        }
        let name = match (i.op, self.lang) {
            (Op::Attribute, Lang::Hlsl) => match Attribute::from_bits(i.data) {
                // Unlike the other two, it has no `At` in the compiler, although descriptions of the language write one.
                Attribute::Centroid => "EvaluateAttributeCentroid",
                Attribute::Sample => "EvaluateAttributeAtSample",
                Attribute::Snapped => "EvaluateAttributeSnapped",
                Attribute::Vertex => "GetAttributeAtVertex",
            },
            (Op::Attribute, Lang::Glsl) => match Attribute::from_bits(i.data) {
                Attribute::Centroid => "interpolateAtCentroid",
                Attribute::Sample => "interpolateAtSample",
                Attribute::Snapped => {
                    if t.scalar() == Some(Scalar::F16) {
                        // For small numbers it takes the offset in small ones too, and any other is ambiguous.
                        texts[1] = text!("f16vec2({})", texts[1]);
                    }
                    "interpolateAtOffset"
                }
                // Passes read it from an array.
                Attribute::Vertex => "",
            },
            (Op::IsHelper, Lang::Hlsl) => "IsHelperLane",
            (Op::IsHelper, Lang::Metal) => "simd_is_helper_thread",
            (Op::IsHelper, Lang::Glsl) => {
                // `gl_HelperInvocation` is an input, which a `discard` before does not change.
                self.extension("GL_EXT_demote_to_helper_invocation");
                "helperInvocationEXT"
            }
            (Op::TargetSamples, Lang::Hlsl) => "GetRenderTargetSampleCount",
            (Op::TargetSamples, Lang::Metal) => "get_num_samples",
            (Op::SamplePosition, Lang::Hlsl) => "GetRenderTargetSamplePosition",
            (Op::SamplePosition, Lang::Metal) => "get_sample_position",
            (Op::Clock, Lang::Glsl) => {
                let wide = t.scalar() == Some(Scalar::U64);
                if wide {
                    self.extension("GL_ARB_gpu_shader_int64");
                }
                let device = Scope::from_bits(i.data) == Scope::Device;
                self.extension(match device {
                    true => "GL_EXT_shader_realtime_clock",
                    false => "GL_ARB_shader_clock",
                });
                match (device, wide) {
                    (true, false) => "clockRealtime2x32EXT",
                    (true, true) => "clockRealtimeEXT",
                    (false, false) => "clock2x32ARB",
                    (false, true) => "clockARB",
                }
            }
            (Op::UniformLoad, Lang::Wgsl) => {
                let place = self.address(&args[0]);
                return Expr::call("workgroupUniformLoad", &[place]);
            }
            _ => "",
        };
        if name.is_empty() {
            match refusal(i.op).filter(|_| self.lang.is_d3d()) {
                Some((what, help)) => self.lacks(BEYOND, what.into(), help.into()),
                None => self.lacks_operation(i.op.name()),
            }
            return Expr::atom("0");
        }
        Expr::call(name, &texts)
    }

    /// Whether threads of the same pixel run a part of the entry point one after the other.
    pub fn has_interlock(&self, f: FuncId) -> bool {
        let b = &self.m.funcs[f].body;
        let mut all = b.order.as_slice().iter();
        all.any(|&i| b.insts[i].op == Op::Interlock)
    }

    /// Instructions that do something and give nothing.
    pub fn stage_statement(&mut self, i: InstId) {
        let body = self.body();
        let inst = &body.insts[i];
        let mut args: List<Text> = List::new();
        for &a in body.args(i) {
            let text = self.val(a).arg(self.lang);
            // Messages have no format for a truth value.
            let ty = self.val_type(body, a);
            args.push(match ty.scalar() {
                Some(Scalar::Bool) => {
                    let name = self.shape_name(ops::with_scalar(ty, Scalar::U32));
                    Expr::call(&name, &[text]).text
                }
                _ => text,
            });
        }
        let line = match (inst.op, self.lang) {
            (Op::Interlock, Lang::Glsl) => {
                self.extension("GL_ARB_fragment_shader_interlock");
                match inst.data {
                    0 => text!("beginInvocationInterlockARB();"),
                    _ => text!("endInvocationInterlockARB();"),
                }
            }
            (Op::DebugBreak, Lang::Glsl) => {
                self.extension("GL_EXT_spirv_intrinsics");
                let name = match self.helpers.get("glslDebugBreak") {
                    Some(name) => name.clone(),
                    None => {
                        let name = self.namer.fresh("glslDebugBreak");
                        self.decls.push_str(&text!(
                            "spirv_instruction(id = 1, set = \"NonSemantic.DebugBreak\")\nvoid {name}();\n\n"
                        ));
                        self.helpers.insert("glslDebugBreak", name.clone());
                        name
                    }
                };
                text!("{name}();")
            }
            (Op::DebugBreak, Lang::Hlsl) if self.platform.version >= (6, 10) => {
                text!("DebugBreak();")
            }
            // Before that no shader could stop a debugger, and a program without one goes on.
            (Op::DebugBreak, Lang::Hlsl) => return,
            (Op::Abort, Lang::Hlsl) if args.is_empty() => text!("abort();"),
            (Op::Abort, Lang::Glsl) if !args.is_empty() => {
                self.extension("GL_EXT_shader_abort");
                text!("{};", Expr::call("abortEXT", &args).text)
            }
            _ => {
                self.lacks_operation(inst.op.name());
                return;
            }
        };
        self.put(line);
    }
}
