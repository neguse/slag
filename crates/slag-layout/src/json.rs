//! Writes reflection in the form of upstream's `-reflection-json`, byte for byte.
//!
//! Hosts compare these files or read them with their own parsers, so oddities of upstream are kept:
//! text with characters outside of ASCII is escaped as in C++, and empty lists take up three lines.

use crate::reflect::{Declaration, Reflection};
use crate::types::MAX_DEPTH;
use crate::{Class, LayoutId, Scope, Shape, Size, Var, VarLayout};
use core::fmt::{self, Write};
use slag_base::{Diag, Diags, List, Name, Names, Set, Span, Text, text};
use slag_ir::*;

/// How many bytes are written at most.
///
/// The JSON repeats a type wherever it is used, so structs that contain the same struct twice double it at each level.
const MAX_BYTES: usize = 1 << 28;

/// `None` when a short program would need more memory than hosts have, which is reported.
pub fn write(r: &Reflection, names: &Names, diags: &mut Diags) -> Option<Text> {
    let mut w = Writer {
        r,
        names,
        out: Text::new(),
        indent: 0,
        line_start: true,
        need_comma: false,
        seen: Set::new(),
        depth: 0,
    };
    if w.program().is_ok() {
        return Some(w.out);
    }
    diags.push(
        Diag::unsupported(
            Span::NONE,
            text!("reflection with more than {MAX_BYTES} bytes of JSON"),
        )
        .help("use fewer structs that contain the same struct several times, or read the records instead of the JSON"),
    );
    None
}

/// A type as the host sees it.
type Seen = (TypeId, Origin);

struct Writer<'a> {
    r: &'a Reflection,
    names: &'a Names,
    out: Text,
    indent: usize,
    line_start: bool,
    /// Whether something precedes the next member of the object.
    need_comma: bool,
    /// The structs that have been written. A pointer to one of them is written as a name, or lists would never end.
    seen: Set<Seen>,
    depth: u32,
}

impl Write for Writer<'_> {
    fn write_str(&mut self, s: &str) -> fmt::Result {
        for line in s.split_inclusive('\n') {
            if self.line_start && line != "\n" {
                for _ in 0..self.indent {
                    self.out.push_str("    ");
                }
            }
            self.out.push_str(line);
            self.line_start = line.ends_with('\n');
        }
        if self.out.len() > MAX_BYTES {
            return Err(fmt::Error);
        }
        Ok(())
    }
}

/// A number as JSON. The two amounts that are not numbers are texts.
struct Amount(Size);

impl fmt::Display for Amount {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.0.finite() {
            Some(n) => n.fmt(f),
            None => write!(f, "\"{}\"", self.0),
        }
    }
}

/// A text as JSON writes it.
struct Quoted<'a>(&'a str);

impl fmt::Display for Quoted<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_char('"')?;
        for c in self.0.chars() {
            match c {
                '"' | '\\' => write!(f, "\\{c}")?,
                '\n' => f.write_str("\\n")?,
                '\r' => f.write_str("\\r")?,
                '\t' => f.write_str("\\t")?,
                '\0'..='\x1f' => write!(f, "\\u{:04x}", c as u32)?,
                _ => f.write_char(c)?,
            }
        }
        f.write_char('"')
    }
}

fn class_name(class: Class) -> &'static str {
    match class {
        Class::Bytes => "uniform",
        Class::Bind(BindClass::ConstantRegister | BindClass::MetalBuffer) => "constantBuffer",
        Class::Bind(BindClass::ResourceRegister | BindClass::MetalTexture) => "shaderResource",
        Class::Bind(BindClass::UnorderedRegister) => "unorderedAccess",
        Class::Bind(BindClass::SamplerRegister | BindClass::MetalSampler) => "samplerState",
        Class::Bind(BindClass::Descriptor) => "descriptorTableSlot",
        Class::Bind(BindClass::PushConstant) => "pushConstantBuffer",
        Class::Bind(BindClass::ShaderRecord) => "shaderRecord",
        Class::Bind(BindClass::InputAttachment) => "inputAttachmentIndex",
        Class::Set => "subElementRegisterSpace",
        Class::SetBase => "registerSpace",
        Class::Input => "varyingInput",
        Class::Output => "varyingOutput",
        Class::Specialization => "specializationConstant",
        Class::Slot => "metalArgumentBufferElement",
        Class::RayPayload => "rayPayload",
        Class::HitAttribute => "hitAttributes",
        Class::CallablePayload => "callablePayload",
        Class::ObjectType => "existentialTypeParam",
        Class::Object => "existentialObjectParam",
    }
}

fn scalar_name(s: Scalar) -> &'static str {
    match s {
        Scalar::Bool => "bool",
        Scalar::I8 => "int8",
        Scalar::I16 => "int16",
        Scalar::I32 => "int32",
        Scalar::I64 => "int64",
        Scalar::U8 => "uint8",
        Scalar::U16 => "uint16",
        Scalar::U32 => "uint32",
        Scalar::U64 => "uint64",
        Scalar::F16 => "float16",
        Scalar::E4M3 => "float_e4m3",
        Scalar::E5M2 => "float_e5m2",
        Scalar::BFloat16 => "bfloat16",
        Scalar::F32 => "float32",
        Scalar::F64 => "float64",
    }
}

/// Upstream has no words for the stages of ray tracing.
fn stage_name(stage: Stage) -> Option<&'static str> {
    use Stage::*;
    match stage {
        Vertex | Hull | Domain | Geometry | Fragment | Compute | Mesh | Amplification | Node => {
            Some(stage.name())
        }
        _ => None,
    }
}

impl Writer<'_> {
    fn comma(&mut self) -> fmt::Result {
        if self.need_comma {
            self.write_str(",\n")?;
        }
        self.need_comma = true;
        Ok(())
    }
    /// Writes an object whose members start with [`Writer::comma`].
    fn object(&mut self, body: impl FnOnce(&mut Self) -> fmt::Result) -> fmt::Result {
        let outer = core::mem::replace(&mut self.need_comma, false);
        self.write_str("{\n")?;
        self.indent += 1;
        body(self)?;
        self.indent -= 1;
        self.need_comma = outer;
        self.write_str("\n}")
    }
    fn list<T>(
        &mut self,
        items: impl IntoIterator<Item = T>,
        mut item: impl FnMut(&mut Self, T) -> fmt::Result,
    ) -> fmt::Result {
        self.write_str("[\n")?;
        self.indent += 1;
        for (i, x) in items.into_iter().enumerate() {
            if i > 0 {
                self.write_str(",\n")?;
            }
            item(self, x)?;
        }
        self.indent -= 1;
        self.write_str("\n]")
    }
    fn name(&mut self, name: Name) -> fmt::Result {
        self.comma()?;
        let text = self.names.get(name);
        write!(self, "\"name\": {}", Quoted(text))
    }

    fn program(&mut self) -> fmt::Result {
        let r = self.r;
        self.object(|w| {
            w.comma()?;
            w.write_str("\"version\": \"1.1\"")?;
            w.comma()?;
            w.write_str("\"parameters\": ")?;
            w.list(&r.params, |w, g| w.parameter(&r.layouts.globals[*g], None))?;
            w.comma()?;
            w.write_str("\"globalScope\": ")?;
            let shared: List<&VarLayout> =
                r.params.iter().map(|&g| &r.layouts.globals[g]).collect();
            w.scope(&r.layouts.scope, &shared)?;
            if !r.entries.is_empty() {
                w.comma()?;
                w.write_str("\"entryPoints\": ")?;
                w.list(r.entries.ids(), |w, id| {
                    // Each entry point starts with an empty memory of what has been written.
                    let seen = core::mem::take(&mut w.seen);
                    w.entry(id)?;
                    w.seen = seen;
                    Ok(())
                })?;
            }
            let shared = r.params.iter().map(|&g| &r.layouts.globals[g]);
            let own = r.layouts.entries.as_slice().iter();
            let all = shared.chain(own.flat_map(|e| e.params.iter()));
            let choosable = all.map(|p| r.layouts.choosable(p.layout)).sum();
            if choosable > 0 {
                w.comma()?;
                w.write_str("\"typeParams\":\n")?;
                // The type of a value of an interface has no name, unlike a generic parameter.
                w.list(0..choosable, |w, _| {
                    w.write_str("{\n")?;
                    w.indent += 1;
                    w.write_str("\"name\": \"\",\n\"constraints\": \n")?;
                    w.list(0..0, |_, _| Ok(()))?;
                    w.indent -= 1;
                    w.write_str("\n}")
                })?;
            }
            if !r.hashed.is_empty() {
                w.comma()?;
                w.write_str("\"hashedStrings\": {\n")?;
                w.indent += 1;
                for (i, h) in r.hashed.iter().enumerate() {
                    if i > 0 {
                        w.write_str(",\n")?;
                    }
                    let text = w.names.get(h.text);
                    write!(w, "{}: {}", Quoted(text), h.hash as i32)?;
                }
                w.indent -= 1;
                w.write_str("\n}\n")?;
            }
            if let Some(set) = r.layouts.bindless_set {
                w.comma()?;
                write!(w, "\"bindlessSpaceIndex\": {set}")?;
            }
            Ok(())
        })?;
        self.write_str("\n")
    }
    fn entry(&mut self, id: EntryId) -> fmt::Result {
        let r = self.r;
        let e = &r.entries[id];
        let layout = &r.layouts.entries[id];
        self.object(|w| {
            w.name(e.name)?;
            if let Some(stage) = stage_name(e.stage) {
                w.comma()?;
                write!(w, "\"stage\": \"{stage}\"")?;
            }
            w.comma()?;
            w.write_str("\"scope\": ")?;
            // A parameter that stands for a variable is not listed again, because the program has the variable.
            let is_own = |p: &&VarLayout| match p.var {
                Var::Param(_, k) => layout.variables.iter().all(|&(i, _)| i != k),
                _ => true,
            };
            let own: List<&VarLayout> = match &r.layouts.types[layout.scope.fields].shape {
                Shape::Struct(fields) => fields.iter().filter(is_own).collect(),
                _ => List::new(),
            };
            w.scope(&layout.scope, &own)?;
            let own: List<&VarLayout> = layout.params.iter().filter(is_own).collect();
            if !own.is_empty() {
                w.comma()?;
                w.write_str("\"parameters\": ")?;
                w.list(&own, |w, p| w.parameter(p, Some(e.stage)))?;
            }
            if layout.sample_rate {
                w.comma()?;
                w.write_str("\"usesAnySampleRateInput\": true")?;
            }
            if let Some(result) = &layout.result {
                w.comma()?;
                w.write_str("\"result\": ")?;
                w.parameter(result, Some(e.stage))?;
            }
            if let Some([x, y, z]) = e.threads {
                w.comma()?;
                write!(w, "\"threadGroupSize\": [{x}, {y}, {z}]")?;
            }
            if e.used.is_some() {
                w.comma()?;
                w.write_str("\"bindings\": ")?;
                w.list(&r.params, |w, g| {
                    w.object(|w| {
                        let var = &r.layouts.globals[*g];
                        if let Some(name) = r.declaration(var.var).and_then(|d| d.name) {
                            w.name(name)?;
                        } else {
                            // Upstream separates the bindings from a name that is not there.
                            w.need_comma = true;
                        }
                        w.binding(var, None, Some(id))
                    })
                })?;
            }
            w.attributes(&e.attrs)
        })
    }
    fn scope(&mut self, scope: &Scope, params: &[&VarLayout]) -> fmt::Result {
        let r = self.r;
        self.object(|w| {
            w.comma()?;
            if let Some(buffer) = scope.buffer
                && let Shape::Container { own, .. } = &r.layouts.types[buffer].shape
            {
                w.write_str("\"kind\": \"constantBuffer\"")?;
                w.binding(own, None, None)?;
            } else {
                w.write_str("\"kind\": \"none\"")?;
            }
            w.comma()?;
            w.write_str("\"parameters\": ")?;
            w.list(params, |w, p| w.parameter(p, w.scope_stage(p)))
        })
    }
    /// The stage of a varying parameter, which only entry points have.
    fn scope_stage(&self, p: &VarLayout) -> Option<Stage> {
        match p.var {
            crate::Var::Param(e, _) => Some(self.r.entries[e].stage),
            _ => None,
        }
    }
    fn parameter(&mut self, p: &VarLayout, stage: Option<Stage>) -> fmt::Result {
        let r = self.r;
        let d = r.declaration(p.var);
        self.object(|w| {
            if let Some(d) = d {
                if let Some(name) = d.name {
                    w.name(name)?;
                }
                w.modifiers(d)?;
            }
            w.binding(p, stage, None)?;
            w.comma()?;
            w.write_str("\"type\": ")?;
            w.layout(p.layout, stage)
        })
    }
    /// A member of a struct, or the contents of a buffer.
    fn member(&mut self, v: &VarLayout, stage: Option<Stage>) -> fmt::Result {
        let r = self.r;
        let d = r.declaration(v.var);
        // For upstream an optional is a tuple, whose parts have no names.
        let is_part =
            matches!(v.var, Var::Field(s, _) if r.structs.get(s).is_some_and(|s| s.is_optional));
        self.object(|w| {
            if let Some(name) = d.and_then(|d| d.name).filter(|_| !is_part) {
                w.name(name)?;
            }
            w.comma()?;
            w.write_str("\"type\": ")?;
            w.layout(w.in_bytes(v), stage)?;
            if let Some(d) = d {
                w.modifiers(d)?;
            }
            w.binding(v, stage, None)
        })
    }
    /// The type of something. In a Metal argument buffer it is the one that counts bytes.
    fn in_bytes(&self, v: &VarLayout) -> LayoutId {
        let layouts = &self.r.layouts;
        let t = &layouts.types[v.layout];
        let bytes = t.ty.filter(|_| !t.count(Class::Slot).is_zero());
        bytes
            .and_then(|ty| layouts.argument_bytes(ty, t.origin))
            .unwrap_or(v.layout)
    }
    fn modifiers(&mut self, d: &Declaration) -> fmt::Result {
        if d.shared {
            self.comma()?;
            self.write_str("\"shared\": true")?;
        }
        self.attributes(&d.attrs)
    }
    fn attributes(&mut self, attrs: &[Attr]) -> fmt::Result {
        if attrs.is_empty() {
            return Ok(());
        }
        // Upstream does not ask whether something precedes it.
        self.write_str(",\n\"userAttribs\": ")?;
        self.need_comma = true;
        self.list(attrs, |w, a| {
            w.write_str("{\n")?;
            w.indent += 1;
            let name = w.names.get(a.name);
            write!(w, "\"name\": \"{name}\",\n\"arguments\": ")?;
            w.list(&a.args, |w, arg| match *arg {
                AttrArg::Int(n) => write!(w, "{}", n as i32),
                // JSON has no other numbers than finite ones.
                AttrArg::Float(x) if (x as f32).is_finite() => write!(w, "{:.6}", x as f32),
                AttrArg::String(text) => {
                    let text = w.names.get(text);
                    write!(w, "{}", Quoted(text))
                }
                AttrArg::Float(_) | AttrArg::Other => w.write_str("\"invalid value\""),
            })?;
            w.indent -= 1;
            w.write_str("\n}")
        })
    }
    fn holds_only_data(&self, block: LayoutId) -> bool {
        let types = &self.r.layouts.types;
        let Shape::Container { contents, .. } = &types[block].shape else {
            return false;
        };
        let uses = &types[contents.layout].uses;
        uses.iter().all(|u| u.class == Class::Bytes)
    }
    /// Whether the first place of a class belongs to a buffer whose data is used.
    ///
    /// For upstream such a buffer uses all resources that it contains.
    fn is_with_used_data(&self, entry: EntryId, v: &VarLayout, class: Class) -> bool {
        let r = self.r;
        let types = &r.layouts.types;
        let takes = |layout: LayoutId, class: Class| {
            let uses = &types[layout].uses;
            uses.iter().any(|u| u.class == class && !u.count.is_zero())
        };
        let mut at = crate::Place::default();
        at.enter(v);
        let mut layout = v.layout;
        loop {
            let shape = &types[layout].shape;
            match shape {
                Shape::Array { elem, .. } => layout = *elem,
                Shape::Struct(fields) => {
                    let Some(first) = fields.iter().find(|f| takes(f.layout, class)) else {
                        return false;
                    };
                    at.enter(first);
                    layout = first.layout;
                }
                Shape::Container { own, contents, .. } => {
                    let mut buffer = at.clone();
                    buffer.enter_own(shape);
                    let is_used = types[own.layout].uses.iter().any(|u| {
                        let (index, set) = buffer.of(u.class);
                        let index = index.small().filter(|_| takes(own.layout, u.class));
                        matches!(u.class, Class::Bind(_))
                            && index.and_then(|i| r.uses(entry, u.class, set, i)) == Some(true)
                    });
                    if is_used || takes(own.layout, class) {
                        return is_used;
                    }
                    at.enter_container(shape);
                    layout = contents.layout;
                }
                _ => return false,
            }
        }
    }
    /// Whether upstream knows which outputs the code uses.
    fn knows_outputs(&self) -> bool {
        self.r.layouts.options.platform.lang.is_khronos()
    }
    /// Where something is. `entry` adds whether that entry point uses it.
    fn binding(
        &mut self,
        v: &VarLayout,
        stage: Option<Stage>,
        entry: Option<EntryId>,
    ) -> fmt::Result {
        let r = self.r;
        if let Some(stage) = stage
            && (v.offset(Class::Input).is_some() || v.offset(Class::Output).is_some())
        {
            self.comma()?;
            write!(
                self,
                "\"stage\": \"{}\"",
                stage_name(stage).unwrap_or("UNKNOWN")
            )?;
        }
        let t = &r.layouts.types[v.layout];
        let one = |w: &mut Self, u: &crate::Use| {
            let name = class_name(u.class);
            let place = v.offset(u.class);
            let index = place.map_or(Size::ZERO, |o| o.index);
            if u.class == Class::Bytes {
                let stride = match t.shape {
                    Shape::Vector { stride } | Shape::Array { stride, .. } => stride,
                    _ => 0,
                };
                let (index, count) = (Amount(index), Amount(u.count));
                return write!(
                    w,
                    "{{\"kind\": \"{name}\", \"offset\": {index}, \"size\": {count}, \"elementStride\": {stride}}}"
                );
            }
            write!(w, "{{\"kind\": \"{name}\"")?;
            let base = v.offset(Class::SetBase).map_or(Size::ZERO, |o| o.index);
            let set = Size::from(place.map_or(0, |o| o.set)) + base;
            if !set.is_zero() {
                write!(w, ", \"space\": {}", Amount(set))?;
            }
            write!(w, ", \"index\": {}", Amount(index))?;
            if u.count != Size::ONE {
                write!(w, ", \"count\": {}", Amount(u.count))?;
            }
            if let Some(entry) = entry
                && let Some(set) = set.small()
                && let Some(index) = index.small()
                && let Some(used) = r.uses(entry, u.class, set, index)
            {
                let known = match u.class {
                    // Upstream only knows about the data of a block. When there are resources beside the data, it looks for the block in the wrong set, and finds only the first one.
                    Class::Set => {
                        let is_found = index == 0 || w.holds_only_data(v.layout);
                        Some(is_found && w.is_with_used_data(entry, v, u.class))
                    }
                    Class::Bind(
                        BindClass::PushConstant
                        | BindClass::ShaderRecord
                        | BindClass::InputAttachment,
                    ) => None,
                    Class::Bind(_) => Some(used || w.is_with_used_data(entry, v, u.class)),
                    // Upstream finds no output that has a semantic in the code.
                    Class::Output => Some(used && w.knows_outputs()),
                    Class::Specialization | Class::Input => Some(used),
                    _ => None,
                };
                if let Some(used) = known {
                    write!(w, ", \"used\": {}", used as u32)?;
                }
            }
            w.write_str("}")
        };
        match &t.uses[..] {
            [] => {}
            [u] => {
                self.comma()?;
                self.write_str("\"binding\": ")?;
                one(self, u)?;
            }
            uses => {
                self.comma()?;
                self.write_str("\"bindings\": ")?;
                self.list(uses, one)?;
            }
        }
        if let Some(s) = v.semantic {
            self.comma()?;
            let mut name = Text::new();
            for c in self.names.get(s.name).chars() {
                name.push(c.to_ascii_uppercase());
            }
            write!(self, "\"semanticName\": {}", Quoted(&name))?;
            if s.index != 0 {
                self.comma()?;
                write!(self, "\"semanticIndex\": {}", s.index as i32)?;
            }
        }
        if let Some(d) = r.declaration(v.var)
            && d.format.is_known()
        {
            self.comma()?;
            write!(self, "\"format\": \"{}\"", d.format.name())?;
        }
        Ok(())
    }

    /// A type with its sizes.
    fn layout(&mut self, id: LayoutId, stage: Option<Stage>) -> fmt::Result {
        let r = self.r;
        let t = &r.layouts.types[id];
        self.object(|w| {
            w.depth += 1;
            w.layout_kind(id, stage)?;
            w.depth -= 1;
            w.comma()?;
            w.write_str("\"sizes\": ")?;
            let uses = t.uses.iter().filter(|u| !u.count.is_zero());
            w.list(uses, |w, u| {
                let name = class_name(u.class);
                write!(w, "{{\"kind\": \"{name}\", \"value\": {}", Amount(u.count))?;
                if u.class == Class::Bytes {
                    write!(w, ", \"alignment\": {}", t.align)?;
                }
                w.write_str("}")
            })
        })
    }
    fn kind(&mut self, kind: &str) -> fmt::Result {
        self.comma()?;
        write!(self, "\"kind\": \"{kind}\"")
    }
    /// How a value of an interface looks in memory is no business of whoever only names the interface.
    fn interface(&mut self, s: &crate::reflect::Struct) -> fmt::Result {
        self.kind("Interface")?;
        match s.name {
            Some(name) => self.name(name),
            None => Ok(()),
        }
    }
    fn layout_kind(&mut self, id: LayoutId, stage: Option<Stage>) -> fmt::Result {
        let r = self.r;
        let t = &r.layouts.types[id];
        let Some(ty) = t.ty else {
            return self.kind("None");
        };
        let origin = t.origin;
        match &t.shape {
            Shape::Struct(fields) => {
                let Type::Struct(s) = r.types.get(ty) else {
                    return self.kind("struct");
                };
                let s = &r.structs[s];
                if s.choices.is_some() {
                    return self.interface(s);
                }
                self.seen.insert((ty, Origin::Same));
                self.kind("struct")?;
                match s.name {
                    _ if s.is_optional => {
                        self.comma()?;
                        self.write_str("\"name\": \"Tuple\"")?;
                    }
                    Some(name) => self.name(name)?,
                    None => {}
                }
                self.comma()?;
                self.write_str("\"fields\": ")?;
                self.list(fields, |w, f| w.member(f, stage))?;
                self.attributes(&s.attrs)
            }
            Shape::Array { elem, stride } => match origin {
                Origin::InputPatch => self.hidden_struct("InputPatch"),
                Origin::OutputPatch => self.hidden_struct("OutputPatch"),
                Origin::Vertices | Origin::Indices => self.kind("MeshOutput"),
                _ => {
                    self.kind("array")?;
                    self.comma()?;
                    let len = match r.types.get(ty) {
                        Type::Array { len, .. } | Type::CoopVec { len, .. } => len,
                        _ => 0,
                    };
                    write!(self, "\"elementCount\": {len}")?;
                    self.comma()?;
                    self.write_str("\"elementType\": ")?;
                    self.layout(*elem, stage)?;
                    if !t.size().is_zero() {
                        self.comma()?;
                        write!(self, "\"uniformStride\": {stride}")?;
                    }
                    Ok(())
                }
            },
            Shape::Container {
                block,
                own,
                contents,
                shifted,
            } => {
                self.kind(match (block, origin) {
                    (true, _) => "parameterBlock",
                    (_, Origin::TextureBuffer) => "textureBuffer",
                    _ => "constantBuffer",
                })?;
                self.comma()?;
                self.write_str("\"elementType\": ")?;
                let bytes = self.in_bytes(contents);
                let elem = if bytes == contents.layout {
                    *shifted
                } else {
                    bytes
                };
                self.layout(elem, stage)?;
                self.comma()?;
                self.write_str("\"containerVarLayout\": ")?;
                self.object(|w| w.binding(own, None, None))?;
                self.comma()?;
                self.write_str("\"elementVarLayout\": ")?;
                self.member(contents, stage)
            }
            Shape::Stream { vertex } => {
                self.kind("outputStream")?;
                self.comma()?;
                self.write_str("\"elementType\": ")?;
                self.layout(*vertex, stage)?;
                // Upstream describes a buffer that does not exist.
                self.comma()?;
                self.write_str("\"containerVarLayout\": ")?;
                self.object(|_| Ok(()))?;
                self.comma()?;
                self.write_str("\"elementVarLayout\": ")?;
                self.object(|w| {
                    w.comma()?;
                    w.write_str("\"type\": ")?;
                    w.object(|w| {
                        w.kind("None")?;
                        w.comma()?;
                        w.write_str("\"sizes\": ")?;
                        w.list([(); 0], |_, _| Ok(()))
                    })
                })
            }
            // Upstream has no layout for the content where the target has such blocks.
            Shape::Buffer { .. }
                if origin == Origin::StorageBlock
                    && matches!(r.types.get(ty), Type::StructuredBuffer { single: true, .. }) =>
            {
                self.kind("shaderStorageBuffer")?;
                self.comma()?;
                self.write_str("\"elementType\": ")?;
                self.object(|w| {
                    w.kind("None")?;
                    w.comma()?;
                    w.write_str("\"sizes\": ")?;
                    w.list([(); 0], |_, _| Ok(()))
                })
            }
            // Upstream knows nothing about the buffer.
            Shape::Buffer { .. } if origin == Origin::Counter => {
                self.kind("struct")?;
                self.comma()?;
                self.write_str("\"name\": \"atomic_uint\"")?;
                self.comma()?;
                self.write_str("\"fields\": ")?;
                self.list([(); 0], |_, _| Ok(()))
            }
            Shape::Buffer { elem } if origin == Origin::StorageBlock => {
                self.kind("shaderStorageBuffer")?;
                self.comma()?;
                self.write_str("\"elementType\": ")?;
                self.layout(*elem, stage)
            }
            Shape::Buffer { elem } => {
                if let Type::StructuredBuffer { access, .. } = r.types.get(ty) {
                    self.resource("structuredBuffer", access)?;
                }
                self.comma()?;
                self.write_str("\"resultType\": ")?;
                self.layout(*elem, stage)
            }
            Shape::Pointer(to, space) => {
                self.kind("pointer")?;
                self.comma()?;
                self.write_str("\"valueType\": ")?;
                match r.layouts.pointee(*to, *space, origin) {
                    Some(target) if self.is_new_struct(*to) && self.depth < 2 * MAX_DEPTH => {
                        self.layout(target, stage)
                    }
                    _ => self.type_name(*to, origin),
                }
            }
            // Between stages upstream says that it is a handle, but not of how many numbers it consists.
            Shape::Leaf | Shape::Vector { .. } if origin == Origin::Handle => {
                self.hidden_struct("DescriptorHandle")
            }
            Shape::Leaf | Shape::Vector { .. } | Shape::Matrix { .. } => self.plain(ty, origin),
        }
    }
    /// A type that upstream describes as a struct without members that anybody may see.
    fn hidden_struct(&mut self, name: &str) -> fmt::Result {
        self.kind("struct")?;
        self.comma()?;
        write!(self, "\"name\": \"{name}\"")?;
        self.comma()?;
        self.write_str("\"fields\": ")?;
        self.list([(); 0], |_, _| Ok(()))
    }
    fn is_new_struct(&self, ty: TypeId) -> bool {
        matches!(self.r.types.get(ty), Type::Struct(_)) && !self.seen.contains(&(ty, Origin::Same))
    }
    /// A type, with `void` where the source has it.
    fn written(&self, ty: TypeId, origin: Origin) -> Type {
        match (self.r.types.get(ty), origin) {
            (Type::Struct(_), Origin::Void) => Type::Void,
            (t, _) => t,
        }
    }
    /// The name of a type without its arguments, as upstream shows what a pointer leads to.
    fn type_name(&mut self, ty: TypeId, origin: Origin) -> fmt::Result {
        let name = match self.written(ty, origin) {
            Type::Struct(s) => match self.r.structs[s].name {
                Some(n) => self.names.get(n),
                None => "",
            },
            Type::Scalar(_) if origin == Origin::Vector1 => "vector",
            Type::Void => "void",
            Type::Scalar(s) => s.name(),
            Type::Vector(..) => "vector",
            Type::Matrix { .. } => "matrix",
            Type::Array { .. } | Type::LateArray { .. } | Type::RuntimeArray { .. } => "Array",
            Type::CoopVec { .. } => "CoopVec",
            Type::CoopMat { .. } => "CoopMat",
            Type::TensorLayout { .. } => "TensorLayout",
            Type::TensorView { .. } => "TensorView",
            Type::Ptr { .. } => "Ptr",
            Type::Texture(t) if t.shape == TexShape::Buffer => "Buffer",
            Type::Texture(_) => "_Texture",
            Type::Sampler { compare: false } => "SamplerState",
            Type::Sampler { compare: true } => "SamplerComparisonState",
            Type::StructuredBuffer { .. } if origin == Origin::StorageBlock => {
                "GLSLShaderStorageBuffer"
            }
            Type::StructuredBuffer { access, .. } => match access {
                Access::Read => "StructuredBuffer",
                Access::Append => "AppendStructuredBuffer",
                Access::Consume => "ConsumeStructuredBuffer",
                Access::Ordered => "RasterizerOrderedStructuredBuffer",
                Access::ReadWrite | Access::Write | Access::MinMip | Access::MipRegion => {
                    "RWStructuredBuffer"
                }
            },
            Type::ByteBuffer { access } => match access {
                Access::Read => "ByteAddressBuffer",
                Access::Ordered => "RasterizerOrderedByteAddressBuffer",
                _ => "RWByteAddressBuffer",
            },
            Type::ConstantBuffer { .. } if origin == Origin::TextureBuffer => "TextureBuffer",
            Type::ConstantBuffer { .. } => "ConstantBuffer",
            Type::ParameterBlock { .. } => "ParameterBlock",
            Type::AccelerationStructure => "RaytracingAccelerationStructure",
            Type::Untyped { .. } => "__DynamicResource",
            Type::RayQuery { .. } => "RayQuery",
            Type::HitObject => "HitObject",
            Type::Outlet { kind, .. } => kind.name(),
            Type::Node { kind, .. } => kind.name(),
            Type::String => "String",
        };
        write!(self, "{}", Quoted(name))
    }
    fn resource(&mut self, shape: &str, access: Access) -> fmt::Result {
        self.kind("resource")?;
        self.comma()?;
        write!(self, "\"baseShape\": \"{shape}\"")?;
        self.access(access)
    }
    fn access(&mut self, access: Access) -> fmt::Result {
        let word = match access {
            Access::Read => return Ok(()),
            Access::Write => "write",
            Access::ReadWrite => "readWrite",
            Access::Ordered => "rasterOrdered",
            Access::Append => "append",
            Access::Consume => "consume",
            Access::MinMip | Access::MipRegion => "feedback",
        };
        self.comma()?;
        write!(self, "\"access\": \"{word}\"")
    }
    /// A type without sizes.
    fn bare(&mut self, ty: TypeId, origin: Origin) -> fmt::Result {
        self.object(|w| {
            w.depth += 1;
            w.plain(ty, origin)?;
            w.depth -= 1;
            Ok(())
        })
    }
    fn scalar(&mut self, s: Scalar) -> fmt::Result {
        self.kind("scalar")?;
        self.comma()?;
        write!(self, "\"scalarType\": \"{}\"", scalar_name(s))
    }
    fn elements(&mut self, s: Scalar) -> fmt::Result {
        self.comma()?;
        self.write_str("\"elementType\": ")?;
        self.object(|w| w.scalar(s))
    }
    fn plain(&mut self, ty: TypeId, origin: Origin) -> fmt::Result {
        let r = self.r;
        if self.depth >= 2 * MAX_DEPTH {
            // Such a type has been reported, and nobody should read this.
            return self.kind("None");
        }
        match self.written(ty, origin) {
            Type::Void => {
                self.kind("scalar")?;
                self.comma()?;
                self.write_str("\"scalarType\": \"void\"")
            }
            Type::Scalar(s) if origin == Origin::Vector1 => {
                self.kind("vector")?;
                self.comma()?;
                self.write_str("\"elementCount\": 1")?;
                self.elements(s)
            }
            Type::Scalar(s) => self.scalar(s),
            Type::Vector(s, n) => {
                self.kind("vector")?;
                self.comma()?;
                write!(self, "\"elementCount\": {n}")?;
                self.elements(s)
            }
            Type::Matrix {
                scalar, rows, cols, ..
            } => {
                self.kind("matrix")?;
                self.comma()?;
                write!(self, "\"rowCount\": {rows}")?;
                self.comma()?;
                write!(self, "\"columnCount\": {cols}")?;
                self.elements(scalar)
            }
            // For a host it is only the numbers in it.
            Type::CoopVec { scalar, len } => {
                self.kind("array")?;
                self.comma()?;
                write!(self, "\"elementCount\": {len}")?;
                self.elements(scalar)
            }
            // No layout has one.
            Type::CoopMat { .. } | Type::TensorLayout { .. } | Type::TensorView { .. } => {
                self.kind("None")
            }
            Type::Array { elem, .. }
            | Type::LateArray { elem, .. }
            | Type::RuntimeArray { elem, .. } => {
                self.kind("array")?;
                self.comma()?;
                let len = match r.types.get(ty) {
                    Type::Array { len, .. } => len,
                    _ => 0,
                };
                write!(self, "\"elementCount\": {len}")?;
                self.comma()?;
                self.write_str("\"elementType\": ")?;
                self.bare(elem, origin)
            }
            Type::Struct(s) if r.structs[s].choices.is_some() => self.interface(&r.structs[s]),
            Type::Struct(s) => {
                self.seen.insert((ty, Origin::Same));
                self.kind("struct")?;
                self.comma()?;
                self.write_str("\"fields\": ")?;
                let s = &r.structs[s];
                self.list(&s.fields, |w, f| {
                    let name = f.name.map_or("", |n| w.names.get(n));
                    write!(w, "\"name\": {}", Quoted(name))?;
                    w.need_comma = true;
                    w.modifiers(f)?;
                    w.write_str(",\n\"type\": ")?;
                    w.bare(f.ty, f.origin)
                })?;
                self.attributes(&s.attrs)
            }
            Type::Ptr { to, .. } => {
                self.kind("pointer")?;
                self.comma()?;
                self.write_str("\"targetType\": ")?;
                let is_struct = matches!(r.types.get(to), Type::Struct(_));
                if !is_struct || self.is_new_struct(to) {
                    self.bare(to, origin)
                } else {
                    self.type_name(to, origin)
                }
            }
            Type::Texture(t) => {
                let shape = match t.shape {
                    TexShape::D1 => "texture1D",
                    TexShape::D2 => "texture2D",
                    TexShape::D3 => "texture3D",
                    TexShape::Cube => "textureCube",
                    TexShape::Buffer => "textureBuffer",
                    TexShape::Subpass => "subpassInput",
                };
                self.resource(shape, Access::Read)?;
                for (is, word) in [
                    (t.array, "array"),
                    (t.multisample, "multisample"),
                    (t.combined, "combined"),
                    (t.access.is_feedback(), "feedback"),
                ] {
                    if is {
                        self.comma()?;
                        write!(self, "\"{word}\": true")?;
                    }
                }
                self.access(t.access)?;
                self.comma()?;
                self.write_str("\"resultType\": ")?;
                if t.access.is_feedback() {
                    return self.object(|w| {
                        w.kind("Feedback")?;
                        w.comma()?;
                        write!(w, "\"name\": \"{}\"", feedback_name(t.access))
                    });
                }
                self.bare(t.elem, Origin::Same)
            }
            Type::Sampler { .. } => self.kind("samplerState"),
            Type::ByteBuffer { access } => self.resource("byteAddressBuffer", access),
            Type::AccelerationStructure => self.resource("accelerationStructure", Access::Read),
            Type::Untyped { .. } => self.kind("DynamicResource"),
            Type::StructuredBuffer { elem, access, .. } => {
                self.resource("structuredBuffer", access)?;
                self.comma()?;
                self.write_str("\"resultType\": ")?;
                self.bare(elem, origin)
            }
            Type::ConstantBuffer { elem, .. } | Type::ParameterBlock { elem, .. } => {
                let kind = match (r.types.get(ty), origin) {
                    (Type::ParameterBlock { .. }, _) => "parameterBlock",
                    (_, Origin::TextureBuffer) => "textureBuffer",
                    _ => "constantBuffer",
                };
                self.kind(kind)?;
                self.comma()?;
                self.write_str("\"elementType\": ")?;
                self.bare(elem, Origin::Same)
            }
            // For upstream these are structs without members that anybody may see.
            Type::Node { .. } => {
                self.kind("struct")?;
                self.comma()?;
                self.write_str("\"name\": ")?;
                self.type_name(ty, origin)?;
                self.comma()?;
                self.write_str("\"fields\": ")?;
                self.list([(); 0], |_, _| Ok(()))
            }
            Type::RayQuery { .. } | Type::HitObject | Type::Outlet { .. } | Type::String => {
                self.kind("None")
            }
        }
    }
}

fn feedback_name(access: Access) -> &'static str {
    match access {
        Access::MinMip => "SAMPLER_FEEDBACK_MIN_MIP",
        _ => "SAMPLER_FEEDBACK_MIP_REGION_USED",
    }
}
