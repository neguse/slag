//! What the attributes of an entry point say about its stage.

use crate::{Entry, Expansion, Instance};
use slag_base::{Code, Diag, Diags, List, Name, Severity, text};
use slag_ir::*;
use slag_sema::{Res, World, attributes};

const INDICES: Code = Code::own(802);
const NO_ROOM: Code = Code::own(804);

impl Expansion {
    /// The argument of an attribute that is a number. It can depend on the generic arguments and on constants of other modules.
    fn number_of(
        &mut self,
        w: &mut World,
        (s, args): (Sym, ListId),
        attr: Name,
    ) -> Res<Option<u32>> {
        let Some((v, place)) = w.attribute_number(s, attr)? else {
            return Ok(None);
        };
        let v = w.fill(v, args)?;
        if v.is_error() {
            return Ok(None);
        }
        self.at = place;
        let n = self.number(w, Some(v))?;
        if n < 0 {
            let name = w.name(attr);
            let what = text!("'[{name}]' takes a number that is not negative, but this one is {n}");
            w.diags.push(Diag::error(39999, self.at, what));
        }
        Ok(u32::try_from(n).ok())
    }
    /// Reads the attributes. `types` are those of the parameters, and `uniforms` has what the host gives instead of a stage.
    pub(crate) fn setup(
        &mut self,
        w: &mut World,
        e: Entry,
        types: &[TypeId],
        uniforms: &[Option<GlobalId>],
    ) -> Res<Setup> {
        let Term::Ref { sym, args } = w.terms.get(e.func) else {
            return Ok(Setup::default());
        };
        let a = w.attrs;
        let (mut gives, mut vertices, mut primitives) = (None, 0, 0);
        for (k, &t) in types.iter().enumerate() {
            let Type::Outlet { of, kind } = self.module.types.get(t) else {
                continue;
            };
            let len = match self.module.types.get(of) {
                Type::Array { len, .. } => len,
                _ => 0,
            };
            match kind {
                Outlet::Points => gives = Some(Primitive::Point),
                Outlet::Lines => gives = Some(Primitive::Line),
                Outlet::Triangles => gives = Some(Primitive::Triangle),
                Outlet::Vertices => vertices = len,
                // DXC and Vulkan want one number for both lists.
                Outlet::Indices | Outlet::Primitives => primitives = primitives.max(len),
            }
            if len == 0 && matches!(kind, Outlet::Vertices | Outlet::Indices) {
                let sig = w.sig(sym)?;
                let p = &w.sig_table[sig].params[k];
                let (name, (one, all)) = (
                    w.name(p.name),
                    match kind {
                        Outlet::Vertices => ("a vertex", "vertices"),
                        _ => ("a primitive", "primitives"),
                    },
                );
                let what =
                    text!("'{name}' has no room for {one}, so this mesh shader draws nothing");
                let d = Diag::new(Severity::Warning, NO_ROOM, p.span, what);
                w.diags.push(d.help(text!(
                    "write the number of {all} that a group makes at most between the brackets"
                )));
            }
        }
        // What a mesh can be made of depends on the target.
        self.uses_target = true;
        let mut out = Setup {
            vertices,
            primitives,
            ..w.setup_of(sym, e.stage, &self.program.target.has, gives)
        };
        match e.stage {
            Stage::Geometry => {
                let sig = w.sig(sym)?;
                let params = w.sig_table[sig].params.iter();
                let received: List<Option<Primitive>> = params
                    .map(|p| p.decl.and_then(|d| w.primitive_of(sym, d)))
                    .collect();
                out.takes = received.iter().find_map(|&p| p);
                for (k, &own) in received.iter().enumerate() {
                    // Every array that the vertices bring has an element for each of them.
                    let is_list = matches!(self.module.types.get(types[k]), Type::Array { .. });
                    let others = out.takes.filter(|_| is_list && uniforms[k].is_none());
                    if let Some(takes) = own.or(others) {
                        self.check_corners(w, sym, (k, types[k]), takes)?;
                    }
                }
                out.vertices = self.number_of(w, (sym, args), a.max_vertices)?.unwrap_or(0);
                out.instances = self.number_of(w, (sym, args), a.instances)?.unwrap_or(1);
            }
            Stage::Mesh => {
                // Vulkan refuses a shader that has no room for any, and one with room that it does not use draws the same.
                out.vertices = out.vertices.max(1);
                out.primitives = out.primitives.max(1);
                if let Some(gives) = out.gives {
                    self.check_indices(w, sym, types, gives)?;
                }
            }
            Stage::Hull | Stage::Domain => {
                out.vertices = self
                    .number_of(w, (sym, args), a.control_points)?
                    .unwrap_or(0);
                if e.stage == Stage::Domain {
                    // The hardware always divides a patch in some way, and a missing word means this one.
                    out.partitioning = out.partitioning.or(Some(Partitioning::Integer));
                }
                if e.stage == Stage::Hull {
                    out.patch = self.patch_function(w, sym)?;
                }
            }
            Stage::Fragment => {
                if let Some(at) = w.attribute_place(sym, a.post_depth)
                    && !self.is_for(&["spirv", "glsl"])
                {
                    let d = Diag::warning(
                        50062,
                        at,
                        "'[postdepthcoverage]' has no effect on this target",
                    )
                    .here("SV_Coverage tells all covered samples there, also those that the depth test removes")
                    .help("use this attribute only for SPIR-V and GLSL");
                    w.diags.push(d);
                    out.post_depth = false;
                }
            }
            _ => {}
        }
        if matches!(e.stage, Stage::Compute | Stage::Node) {
            out.lanes = self.lanes(w, (sym, args))?;
        } else {
            self.check_no_lanes(w, sym, e.stage);
        }
        if !self.is_for(&["spirv", "glsl"]) {
            (out.quad_slopes, out.reconverges) = (false, false);
        }
        Ok(out)
    }
    /// A primitive needs a number for each of its vertices. The targets take any type here, and then draw something else.
    fn check_indices(
        &mut self,
        w: &mut World,
        s: Sym,
        types: &[TypeId],
        gives: Primitive,
    ) -> Res<()> {
        let table = &self.module.types;
        let found = types.iter().enumerate().find_map(|(k, &t)| {
            let Type::Outlet {
                of,
                kind: Outlet::Indices,
            } = table.get(t)
            else {
                return None;
            };
            match table.get(of) {
                Type::Array { elem, len, .. } => Some((k, len, table.get(elem).width()?)),
                _ => None,
            }
        });
        let needs = gives.vertices();
        let Some((k, len, has)) = found.filter(|f| f.2 != needs) else {
            return Ok(());
        };
        let sig = w.sig(s)?;
        let p = &w.sig_table[sig].params[k];
        let (name, primitive) = (w.name(p.name), gives.name());
        let (elem, corners) = match needs {
            1 => (text!("uint"), text!("one vertex")),
            n => (text!("uint{n}"), text!("{n} vertices")),
        };
        let d = Diag::new(
            Severity::Error,
            INDICES,
            p.span,
            text!("each {primitive} has {corners}, but '{name}' has room for {has}"),
        )
        .help(text!(
            "write 'OutputIndices<{elem}, {len}>', or change '[outputtopology(\"{primitive}\")]'"
        ));
        w.diags.push(d);
        Ok(())
    }
    /// A geometry shader gets one value for each vertex of its primitive.
    /// Most targets take any length here, and then the shader reads values that no vertex has given.
    fn check_corners(
        &mut self,
        w: &mut World,
        s: Sym,
        (k, ty): (usize, TypeId),
        takes: Primitive,
    ) -> Res<()> {
        let has = self.module.types.get(ty);
        let needs = takes.vertices();
        if matches!(has, Type::Array { len, .. } if len == needs) {
            return Ok(());
        }
        let sig = w.sig(s)?;
        let p = &w.sig_table[sig].params[k];
        let name = w.name(p.name);
        let primitive = match takes {
            Primitive::Point => "point has one vertex",
            Primitive::Line => "line has 2 vertices",
            Primitive::LineAdj => "line with its neighbours has 4 vertices",
            Primitive::TriangleAdj => "triangle with its neighbours has 6 vertices",
            _ => "triangle has 3 vertices",
        };
        let what = match has {
            Type::Array { len, .. } => text!("a {primitive}, but '{name}' has room for {len}"),
            Type::RuntimeArray { .. } => text!("a {primitive}, but '{name}' has no length"),
            _ => text!("a {primitive}, but '{name}' is no array"),
        };
        let d = Diag::new(Severity::Error, INDICES, p.span, what);
        w.diags.push(d.help(text!("write '{name}[{needs}]'")));
        Ok(())
    }
    /// How many points a patch of the type `t` has, for which `len` is written.
    /// Without any there is nothing that the shader could read, and an array that no target has.
    pub(crate) fn points(&mut self, w: &mut World, t: TermId, len: i64) -> Res<u32> {
        if let Some(len) = u32::try_from(len).ok().filter(|&len| len > 0) {
            return Ok(len);
        }
        let name = w.show(t);
        let at = self.declared_as(w, t)?;
        let what = text!("a patch has at least one point, but '{name}' has {len}");
        let d = Diag::new(Severity::Error, INDICES, at, what);
        w.diags.push(d.help("write how many points each patch has"));
        Ok(1)
    }
    /// Whether the target is one of those with these names.
    fn is_for(&mut self, names: &[&str]) -> bool {
        self.uses_target = true;
        let target = self.program.target.has.only_target();
        names.iter().any(|n| target == Cap::find(n))
    }
    /// Warns that only compute shaders can ask for a number of lanes on the target.
    ///
    /// On Vulkan the host asks for it when it makes the pipeline, whatever the stage is.
    fn check_no_lanes(&mut self, w: &mut World, s: Sym, stage: Stage) {
        let Some(at) = w.attribute_place(s, w.attrs.lane) else {
            return;
        };
        if !self.is_for(&["metal", "hlsl", "wgsl"]) {
            return;
        }
        let what = text!(
            "'WaveSize' has no effect in {} on this target",
            stage.title()
        );
        let d = Diag::warning(56113, at, what)
            .here("the device chooses the number of lanes, and WaveGetLaneCount() tells it")
            .help("write the shader so that it works with any number of lanes");
        w.diags.push(d);
    }
    /// How many lanes each wave has to have.
    fn lanes(&mut self, w: &mut World, f: (Sym, ListId)) -> Res<Lanes> {
        let attr = w.attrs.lane;
        let Some(at) = w.attribute_place(f.0, attr) else {
            return Ok(Lanes::Any);
        };
        let written = w.lane_numbers(f.0)?;
        let mut numbers = List::new();
        for &(v, place) in written.iter() {
            let v = w.fill(v, f.1)?;
            if v.is_error() {
                break;
            }
            self.at = place;
            numbers.push((self.number(w, Some(v))?, place));
        }
        // What no argument changes has been checked already.
        let is_told = written.iter().all(|&(v, _)| w.terms.as_int(v).is_some());
        let lanes = match is_told {
            true => attributes::lanes(&numbers, at, &mut Diags::new()),
            false => attributes::lanes(&numbers, at, &mut w.diags),
        };
        if lanes == Lanes::Any {
            return Ok(lanes);
        }
        if self.is_for(&["metal"]) {
            let d = Diag::warning(56113, at, "'WaveSize' has no effect on the target 'metal'")
                .here("the device chooses the number of lanes, and WaveGetLaneCount() tells it")
                .help("write the shader so that it works with any number of lanes");
            w.diags.push(d);
            return Ok(Lanes::Any);
        }
        if !self.is_for(&["wgsl"]) {
            return Ok(lanes);
        }
        let Lanes::Exactly(n) = lanes else {
            let what = "WGSL can ask only for one number of lanes, so 'WaveSize' has no effect";
            let d = Diag::warning(56113, at, what)
                .here("the device chooses the number of lanes, and WaveGetLaneCount() tells it")
                .help("write a single number, or write the shader so that it works with any number of lanes");
            w.diags.push(d);
            return Ok(Lanes::Any);
        };
        let [across, ..] = self.threads(w, f.0, f.1)?;
        // WebGPU checks a number that the host sets when it makes the pipeline.
        if let Some(across) = across.known()
            && !across.is_multiple_of(n)
        {
            let what = text!(
                "a group with {across} threads in the direction of x cannot have waves of {n} lanes in WGSL"
            );
            let d = Diag::error(56114, at, what)
                .help("make the first number of 'numthreads' a multiple of 'WaveSize'");
            w.diags.push(d);
        }
        Ok(lanes)
    }
    /// Copies the function that a hull shader names for what a patch has only once.
    fn patch_function(&mut self, w: &mut World, s: Sym) -> Res<Option<FuncId>> {
        let Some(func) = w.patch_function(s)? else {
            return Ok(None);
        };
        let Some(mut f) = self.copy(w, &Instance::new(func, slag_base::List::new()), &[])? else {
            return Ok(None);
        };
        let Term::Ref { sym, args } = w.terms.get(func) else {
            return Ok(None);
        };
        self.exchanged(w, sym, args, &mut f)?;
        Ok(Some(self.module.funcs.push(f)))
    }
}
