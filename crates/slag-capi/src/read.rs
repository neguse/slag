//! Reads what the host passes, and says what is wrong with it.

use crate::types::*;
use core::mem::{MaybeUninit, size_of};
use slag::base::{List, Text};
use slag::emit::spirv::HeapStride;
use slag::emit::text::Files;
use slag::interp::{self, Address, Compare, Filter, Geometry, Instance, Primitives, Scene};
use slag::ir::{
    BindClass, Cap, Denormal, Denormals, Lang, Major, Platform, Rules, Stage, TexShape,
};
use slag::{
    CodeTarget, ConformanceRequest, Dialect, EntryRequest, Language, Limits, Lines, ModuleRequest,
    Packing, Profile, Request, Target, WarningRules,
};

/// What the host did wrong.
pub struct Wrong(pub String);

type Result<T> = core::result::Result<T, Wrong>;

pub fn wrong<T>(what: impl Into<String>) -> Result<T> {
    Err(Wrong(what.into()))
}

/// No struct of this interface will ever be larger. A larger size is a sign that the host did not set it.
const MAX_SIZE: usize = 1 << 16;

/// Reads a struct that may be of an older or newer version of the header.
///
/// What an older one lacks is zero. What a newer one has more must be zero, because it would be ignored.
///
/// # Safety
/// `p` is NULL, or points to as many bytes as the size at its start says.
pub unsafe fn record<T: FromHost>(p: *const T, name: &str) -> Result<T> {
    if p.is_null() {
        return wrong(format!("{name} is NULL"));
    }
    let given = unsafe { p.cast::<usize>().read() };
    if given < size_of::<usize>() || given > MAX_SIZE {
        return wrong(format!("{name}.size is not set to the size of the struct"));
    }
    let known = size_of::<T>();
    let bytes = p.cast::<u8>();
    let mut out = MaybeUninit::<T>::zeroed();
    unsafe {
        core::ptr::copy_nonoverlapping(bytes, out.as_mut_ptr().cast::<u8>(), given.min(known));
    }
    if (known..given).any(|i| unsafe { bytes.add(i).read() } != 0) {
        return wrong(format!(
            "{name} sets something that this version of slag does not know"
        ));
    }
    // The contract of `FromHost` makes every bit pattern a value.
    Ok(unsafe { out.assume_init() })
}

/// Reads an array of such structs. Each says where the next one starts.
///
/// # Safety
/// As for [`record`], for each of them.
pub unsafe fn records<T: FromHost>(p: *const T, count: usize, name: &str) -> Result<Vec<T>> {
    let mut at = p.cast::<u8>();
    let mut out = Vec::new();
    if count > 0 && p.is_null() {
        return wrong(format!("{name} is NULL, but there should be {count}"));
    }
    for i in 0..count {
        let name = format!("{name}[{i}]");
        out.push(unsafe { record(at.cast::<T>(), &name) }?);
        at = unsafe { at.add(at.cast::<usize>().read()) };
    }
    Ok(out)
}

/// # Safety
/// `p` is NULL or points to `count` values.
pub unsafe fn plain<'a, T>(p: *const T, count: usize, name: &str) -> Result<&'a [T]> {
    match count {
        0 => Ok(&[]),
        _ if p.is_null() => wrong(format!("{name} is NULL, but there should be {count}")),
        _ if count > isize::MAX as usize / size_of::<T>().max(1) => {
            wrong(format!("{name} cannot have {count} elements"))
        }
        _ => Ok(unsafe { core::slice::from_raw_parts(p, count) }),
    }
}

/// # Safety
/// The bytes exist as long as the result is used.
pub unsafe fn bytes<'a>(b: slag_bytes, name: &str) -> Result<&'a [u8]> {
    unsafe { plain(b.data.cast::<u8>(), b.size, name) }
}

/// # Safety
/// As for [`bytes`].
pub unsafe fn text<'a>(s: slag_str, name: &str) -> Result<&'a str> {
    let bytes = unsafe { plain(s.data.cast::<u8>(), s.size, name) }?;
    match core::str::from_utf8(bytes) {
        Ok(t) => Ok(t),
        Err(_) => wrong(format!("{name} is not UTF-8")),
    }
}

unsafe fn texts(p: *const slag_str, count: usize, name: &str) -> Result<List<Text>> {
    let all = unsafe { plain(p, count, name) }?;
    let one = |(i, &s)| unsafe { text(s, &format!("{name}[{i}]")) }.map(Text::from);
    all.iter().enumerate().map(one).collect()
}

fn unknown<T>(name: &str, value: u32) -> Result<T> {
    wrong(format!("{name} is {value}, which has no meaning"))
}

pub fn flag(value: slag_bool, name: &str) -> Result<bool> {
    match value {
        SLAG_FALSE => Ok(false),
        SLAG_TRUE => Ok(true),
        slag_bool(n) => wrong(format!("{name} is {n}, but it has to be 0 or 1")),
    }
}

/// # Safety
/// All pointers in the request are as its header says.
pub unsafe fn request(p: *const slag_request) -> Result<Request> {
    let r = unsafe { record(p, "request") }?;
    let modules = unsafe { records(r.modules, r.module_count, "request->modules") }?;
    if modules.is_empty() {
        return wrong("request->modules is empty, so there is nothing to compile");
    }
    let entries = unsafe { records(r.entries, r.entry_count, "request->entries") }?;
    let targets = unsafe { records(r.targets, r.target_count, "request->targets") }?;
    let defines = unsafe { plain(r.defines, r.define_count, "request->defines") }?;
    let mut out = Request {
        search: unsafe { texts(r.search_paths, r.search_path_count, "request->search_paths") }?,
        major: match r.matrix_order {
            SLAG_ROW_MAJOR => Major::Row,
            SLAG_COLUMN_MAJOR => Major::Column,
            n => return unknown("request->matrix_order", n.0),
        },
        complete: flag(r.is_complete, "request->is_complete")?,
        warnings: WarningRules {
            all_are_errors: flag(
                r.all_warnings_are_errors,
                "request->all_warnings_are_errors",
            )?,
            errors: unsafe { plain(r.errors, r.error_count, "request->errors") }?.into(),
            hidden: unsafe { plain(r.hidden, r.hidden_count, "request->hidden") }?.into(),
            shown: unsafe { plain(r.shown, r.shown_count, "request->shown") }?.into(),
            pedantic: flag(
                r.shows_pedantic_warnings,
                "request->shows_pedantic_warnings",
            )?,
            essential_only: flag(r.only_essential_checks, "request->only_essential_checks")?,
        },
        limits: Limits {
            work_per_call: (r.work_per_call > 0).then_some(r.work_per_call),
            work_per_request: (r.work_per_request > 0).then_some(r.work_per_request),
        },
        report_sites: flag(r.reports_choices, "request->reports_choices")?,
        ignore_capabilities: flag(r.ignores_capabilities, "request->ignores_capabilities")?,
        evaluate_both: flag(
            r.evaluates_both_operands,
            "request->evaluates_both_operands",
        )?,
        leave_formats_open: flag(r.leaves_formats_open, "request->leaves_formats_open")?,
        packing: match r.bit_packing {
            SLAG_PACKING_DENSE => Packing::Dense,
            SLAG_PACKING_MSVC => Packing::Msvc,
            SLAG_PACKING_MSVC_FROM_TOP => Packing::MsvcFromTop,
            n => return unknown("request->bit_packing", n.0),
        },
        experimental: flag(
            r.allows_experimental_modules,
            "request->allows_experimental_modules",
        )?,
        restrict_capabilities: flag(r.restricts_capabilities, "request->restricts_capabilities")?,
        denormals: Denormals {
            f16: denormal(r.denormals_16, "request->denormals_16")?,
            f32: denormal(r.denormals_32, "request->denormals_32")?,
            f64: denormal(r.denormals_64, "request->denormals_64")?,
        },
        reports_kept: flag(r.reports_kept_values, "request->reports_kept_values")?,
        checks_uniformity: flag(r.checks_uniformity, "request->checks_uniformity")?,
        dialect: Dialect {
            mutable_parameters: flag(
                r.allows_assigned_parameters,
                "request->allows_assigned_parameters",
            )?,
            unscoped_enums: flag(r.has_unscoped_enums, "request->has_unscoped_enums")?,
            mutating_methods: flag(r.has_mutating_methods, "request->has_mutating_methods")?,
            annotations: flag(r.skips_annotations, "request->skips_annotations")?,
            free_dyn: flag(r.allows_any_dyn, "request->allows_any_dyn")?,
            named_blocks: flag(r.has_named_blocks, "request->has_named_blocks")?,
        },
        ..Request::default()
    };
    if r.language_version != 0 {
        out.version = r.language_version;
    }
    for (i, m) in modules.iter().enumerate() {
        let name = format!("request->modules[{i}]");
        let files = unsafe { texts(m.files, m.file_count, &format!("{name}.files")) }?;
        if files.is_empty() {
            return wrong(format!("{name}.files is empty"));
        }
        out.modules.push(ModuleRequest {
            name: unsafe { text(m.name, &format!("{name}.name")) }?.into(),
            files,
            language: match m.language {
                SLAG_LANGUAGE_FROM_NAME => None,
                SLAG_LANGUAGE_SLANG => Some(Language::Slang),
                SLAG_LANGUAGE_HLSL => Some(Language::Hlsl),
                SLAG_LANGUAGE_GLSL => Some(Language::Glsl),
                n => return unknown(&format!("{name}.language"), n.0),
            },
            arguments: unsafe {
                texts(m.arguments, m.argument_count, &format!("{name}.arguments"))
            }?,
        });
    }
    for (i, e) in entries.iter().enumerate() {
        let name = format!("request->entries[{i}]");
        module(e.module, modules.len(), &name)?;
        out.entries.push(EntryRequest {
            module: e.module,
            name: unsafe { text(e.name, &format!("{name}.name")) }?.into(),
            stage: stage(e.stage, &format!("{name}.stage"))?,
            arguments: unsafe {
                texts(e.arguments, e.argument_count, &format!("{name}.arguments"))
            }?,
        });
    }
    let all = (r.conformances, r.conformance_count);
    let conformances = unsafe { records(all.0, all.1, "request->conformances") }?;
    for (i, c) in conformances.iter().enumerate() {
        let name = format!("request->conformances[{i}]");
        module(c.module, modules.len(), &name)?;
        let has_number = flag(c.has_number, &format!("{name}.has_number"))?;
        out.conformances.push(ConformanceRequest {
            module: c.module,
            ty: unsafe { text(c.r#type, &format!("{name}.type")) }?.into(),
            interface: unsafe { text(c.interface_name, &format!("{name}.interface_name")) }?.into(),
            number: has_number.then_some(c.number),
        });
    }
    for (i, t) in targets.iter().enumerate() {
        let t = unsafe { target(t, &format!("request->targets[{i}]")) }?;
        out.targets.push(t);
    }
    for (i, d) in defines.iter().enumerate() {
        let name = format!("request->defines[{i}]");
        let key = unsafe { text(d.name, &format!("{name}.name")) }?;
        let value = unsafe { text(d.value, &format!("{name}.value")) }?;
        out.defines.push((key.into(), value.into()));
    }
    Ok(out)
}

fn module(module: u32, count: usize, name: &str) -> Result<()> {
    if module as usize >= count {
        return wrong(format!(
            "{name}.module is {module}, but the request has {count} modules"
        ));
    }
    Ok(())
}

fn stage(s: slag_stage, name: &str) -> Result<Option<Stage>> {
    match s.0 {
        0 => Ok(None),
        n => match Stage::ALL.get(n as usize - 1) {
            Some(&s) => Ok(Some(s)),
            None => unknown(name, n),
        },
    }
}

fn denormal(d: slag_denormals, name: &str) -> Result<Denormal> {
    Ok(match d {
        SLAG_DENORMALS_ANY => Denormal::Any,
        SLAG_DENORMALS_PRESERVE => Denormal::Preserve,
        SLAG_DENORMALS_FLUSH => Denormal::Flush,
        n => return unknown(name, n.0),
    })
}

/// The language of a format, for those that are one.
pub fn language(f: slag_format) -> Option<Lang> {
    Some(match f {
        SLAG_SPIRV => Lang::Spirv,
        SLAG_METAL => Lang::Metal,
        SLAG_WGSL => Lang::Wgsl,
        SLAG_HLSL => Lang::Hlsl,
        SLAG_GLSL => Lang::Glsl,
        SLAG_DXIL => Lang::Dxil,
        _ => return None,
    })
}

fn rules(r: slag_rules, name: &str) -> Result<Option<Rules>> {
    Ok(Some(match r {
        SLAG_RULES_DEFAULT => return Ok(None),
        SLAG_RULES_STD140 => Rules::Std140,
        SLAG_RULES_STD430 => Rules::Std430,
        SLAG_RULES_SCALAR => Rules::Scalar,
        SLAG_RULES_D3D_CONSTANT_BUFFER => Rules::D3dConstant,
        SLAG_RULES_D3D_STRUCTURED_BUFFER => Rules::D3dStructured,
        SLAG_RULES_METAL => Rules::Metal,
        SLAG_RULES_WGSL => Rules::Wgsl,
        SLAG_RULES_C => Rules::C,
        n => return unknown(name, n.0),
    }))
}

unsafe fn target(t: &slag_target_desc, name: &str) -> Result<Target> {
    let storage = rules(t.storage_rules, &format!("{name}.storage_rules"))?;
    let lang = match t.format {
        SLAG_CHECK_ONLY => return Ok(Target::None),
        SLAG_PREPROCESSED => return Ok(Target::Preprocessed),
        SLAG_INTERPRETER if t.stands_for != SLAG_CHECK_ONLY => {
            if language(t.stands_for).is_none() {
                return unknown(&format!("{name}.stands_for"), t.stands_for.0);
            }
            let other = slag_target_desc {
                format: t.stands_for,
                stands_for: SLAG_CHECK_ONLY,
                ..*t
            };
            return Ok(match unsafe { target(&other, name) }? {
                Target::Code(t) => Target::Interpreter(t),
                other => other,
            });
        }
        SLAG_INTERPRETER => {
            let own = |raw| Ok(Target::Interpreter(CodeTarget::interpreter(raw)));
            return match storage {
                None => own(Rules::Scalar),
                Some(r @ (Rules::Scalar | Rules::Std430)) => own(r),
                Some(_) => wrong(format!(
                    "{name}.storage_rules has to be scalar or std430 for the interpreter"
                )),
            };
        }
        f => match language(f) {
            Some(l) => l,
            None => return unknown(&format!("{name}.format"), f.0),
        },
    };
    let mut platform = Platform::new(lang);
    platform.constant_rules = rules(t.constant_rules, &format!("{name}.constant_rules"))?;
    platform.storage_rules = storage;
    let mut profile = None;
    if (t.version_major, t.version_minor) != (0, 0) {
        let (Ok(major), Ok(minor)) = (u8::try_from(t.version_major), u8::try_from(t.version_minor))
        else {
            return wrong(format!("{name} asks for a version that does not exist"));
        };
        platform.version = (major, minor);
        profile = Profile::of_version(lang, platform.version);
    }
    let mut out = CodeTarget::new(platform);
    out.profile = profile;
    let has = (t.capabilities, t.capability_count);
    let has = unsafe { texts(has.0, has.1, &format!("{name}.capabilities")) }?;
    for (i, c) in has.iter().enumerate() {
        match Cap::find(c) {
            Some(c) => out.capabilities.push(c),
            None => {
                return wrong(format!(
                    "{name}.capabilities[{i}] is '{c}', which slag does not know"
                ));
            }
        }
    }
    out.separate = flag(t.separate, &format!("{name}.separate"))?;
    out.library = flag(t.library, &format!("{name}.library"))?;
    out.only_layout = flag(t.only_reflection, &format!("{name}.only_reflection"))?;
    out.lines = match t.lines {
        SLAG_LINES_NONE => Lines::None,
        SLAG_LINES_FILES_AND_LINES => Lines::Lines,
        SLAG_LINES_FULL => Lines::Full,
        n => return unknown(&format!("{name}.lines"), n.0),
    };
    let entry = unsafe { text(t.entry_name, &format!("{name}.entry_name")) }?;
    out.entry_name = (!entry.is_empty()).then(|| entry.into());
    let shifts = unsafe { plain(t.shifts, t.shift_count, &format!("{name}.shifts")) }?;
    for (i, s) in shifts.iter().enumerate() {
        out.layout.shifts.push(slag::layout::Shift {
            class: match s.space {
                SLAG_SPACE_B_REGISTER => BindClass::ConstantRegister,
                SLAG_SPACE_T_REGISTER => BindClass::ResourceRegister,
                SLAG_SPACE_U_REGISTER => BindClass::UnorderedRegister,
                SLAG_SPACE_S_REGISTER => BindClass::SamplerRegister,
                n => return unknown(&format!("{name}.shifts[{i}].space"), n.0),
            },
            set: (s.set != SLAG_ALL_SETS).then_some(s.set),
            by: s.by,
        });
    }
    if flag(
        t.has_globals_binding,
        &format!("{name}.has_globals_binding"),
    )? {
        out.layout.globals = Some((t.globals_binding, t.globals_set));
    }
    if flag(t.has_bindless_set, &format!("{name}.has_bindless_set"))? {
        out.layout.bindless_set = Some(t.bindless_set);
    }
    out.files = match t.line_files {
        SLAG_LINE_FILES_USUAL => Files::Usual,
        SLAG_LINE_FILES_NAMES => Files::Names,
        SLAG_LINE_FILES_NUMBERS => Files::Numbers,
        n => return unknown(&format!("{name}.line_files"), n.0),
    };
    let set = |value, field: &str| flag(value, &format!("{name}.{field}"));
    out.is_exact = set(t.exact_arithmetic, "exact_arithmetic")?;
    out.keeps_names = set(t.keeps_names, "keeps_names")?;
    out.spreads_buffers = set(t.spreads_buffers, "spreads_buffers")?;
    out.layout.only_named = set(t.only_named_registers, "only_named_registers")?;
    out.keeps_params = set(t.keeps_parameters, "keeps_parameters")?;
    out.turns_y = set(t.turns_y, "turns_y")?;
    out.inverts_w = set(t.inverts_w, "inverts_w")?;
    out.tells_types = set(t.tells_types, "tells_types")?;
    out.has_sources = set(t.has_sources, "has_sources")?;
    out.separates_debug = set(t.separates_debug, "separates_debug")?;
    out.hides_names = set(t.hides_names, "hides_names")?;
    let stride = |bytes| match bytes {
        0 => HeapStride::Size,
        n => HeapStride::Bytes(n),
    };
    out.heap_strides.resource = match set(t.has_unified_heap_stride, "has_unified_heap_stride")? {
        false => stride(t.resource_heap_stride),
        true if t.resource_heap_stride == 0 => HeapStride::Largest,
        true => {
            return wrong(format!(
                "{name}.resource_heap_stride has to be 0 with has_unified_heap_stride, which also chooses it"
            ));
        }
    };
    out.heap_strides.sampler = stride(t.sampler_heap_stride);
    Ok(Target::Code(out))
}

pub fn shape(s: slag_shape, name: &str) -> Result<TexShape> {
    match s {
        SLAG_SHAPE_1D => Ok(TexShape::D1),
        SLAG_SHAPE_2D => Ok(TexShape::D2),
        SLAG_SHAPE_3D => Ok(TexShape::D3),
        SLAG_SHAPE_CUBE => Ok(TexShape::Cube),
        SLAG_SHAPE_BUFFER => Ok(TexShape::Buffer),
        n => unknown(name, n.0),
    }
}

/// # Safety
/// `p` is NULL or points to a struct with its size set.
pub unsafe fn sampler(p: *const slag_sampler_desc, name: &str) -> Result<interp::Sampler> {
    let mut out = interp::Sampler::default();
    if p.is_null() {
        return Ok(out);
    }
    let s = unsafe { record(p, name) }?;
    let filter = |f| match f {
        SLAG_FILTER_NEAREST => Ok(Filter::Nearest),
        SLAG_FILTER_LINEAR => Ok(Filter::Linear),
        slag_filter(n) => unknown(&format!("a filter of {name}"), n),
    };
    (out.min, out.mag, out.mip) = (filter(s.min)?, filter(s.mag)?, filter(s.mip)?);
    for (to, from) in out.address.iter_mut().zip(s.address) {
        *to = match from {
            SLAG_ADDRESS_WRAP => Address::Wrap,
            SLAG_ADDRESS_MIRROR => Address::Mirror,
            SLAG_ADDRESS_CLAMP => Address::Clamp,
            SLAG_ADDRESS_BORDER => Address::Border,
            SLAG_ADDRESS_MIRROR_ONCE => Address::MirrorOnce,
            n => return unknown(&format!("{name}.address"), n.0),
        };
    }
    out.border = s.border;
    out.compare = match s.compare {
        SLAG_COMPARE_NEVER => Compare::Never,
        SLAG_COMPARE_LESS => Compare::Less,
        SLAG_COMPARE_EQUAL => Compare::Equal,
        SLAG_COMPARE_LESS_EQUAL => Compare::LessEqual,
        SLAG_COMPARE_GREATER => Compare::Greater,
        SLAG_COMPARE_NOT_EQUAL => Compare::NotEqual,
        SLAG_COMPARE_GREATER_EQUAL => Compare::GreaterEqual,
        SLAG_COMPARE_ALWAYS => Compare::Always,
        n => return unknown(&format!("{name}.compare"), n.0),
    };
    (out.lod_bias, out.min_lod) = (s.lod_bias, s.min_lod);
    if s.max_lod != 0.0 {
        out.max_lod = s.max_lod;
    }
    out.max_anisotropy = s.max_anisotropy.max(1);
    Ok(out)
}

/// Corners with three numbers each, in groups of `N`.
fn corners<const N: usize>(bytes: &[u8], name: &str) -> Result<List<[[f32; 3]; N]>> {
    let (floats, rest) = bytes.as_chunks::<4>();
    let floats: Vec<f32> = floats.iter().map(|b| f32::from_le_bytes(*b)).collect();
    let (points, more) = floats.as_chunks::<3>();
    let (groups, others) = points.as_chunks::<N>();
    if !rest.is_empty() || !more.is_empty() || !others.is_empty() {
        return wrong(format!(
            "{name} has {} bytes, but the corners of one need {}",
            bytes.len(),
            N * 12
        ));
    }
    Ok(List::from(groups))
}

/// # Safety
/// `p` is NULL or points to a scene as the header describes it.
pub unsafe fn scene(p: *const slag_scene_desc, name: &str) -> Result<Scene> {
    let s = unsafe { record(p, name) }?;
    let mut out = Scene::default();
    let models = unsafe { records(s.models, s.model_count, &format!("{name}->models")) }?;
    for (i, m) in models.iter().enumerate() {
        let name = format!("{name}->models[{i}].geometries");
        let mut model = List::new();
        for (k, g) in unsafe { records(m.geometries, m.geometry_count, &name) }?
            .iter()
            .enumerate()
        {
            let name = format!("{name}[{k}]");
            let of = format!("{name}.corners");
            let data = unsafe { bytes(g.corners, &of) }?;
            model.push(Geometry {
                primitives: match g.kind {
                    SLAG_GEOMETRY_TRIANGLES => Primitives::Triangles(corners(data, &of)?),
                    SLAG_GEOMETRY_BOXES => Primitives::Boxes(corners(data, &of)?),
                    n => return unknown(&format!("{name}.kind"), n.0),
                },
                is_opaque: flag(g.is_opaque, &format!("{name}.is_opaque"))?,
            });
        }
        out.models.push(model);
    }
    let of = format!("{name}->instances");
    let instances = unsafe { records(s.instances, s.instance_count, &of) }?;
    for (i, given) in instances.iter().enumerate() {
        let name = format!("{of}[{i}]");
        let own = Instance::default();
        let (rows, _) = given.transform.as_chunks::<4>();
        out.instances.push(Instance {
            model: given.model,
            transform: match given.transform.iter().all(|x| *x == 0.0) {
                true => own.transform,
                false => [0, 1, 2].map(|r| rows[r]),
            },
            id: given.id,
            mask: match given.mask {
                0 => own.mask,
                m => match u8::try_from(m) {
                    Ok(m) => m,
                    Err(_) => return wrong(format!("{name}.mask is {m}, but it has only 8 bits")),
                },
            },
            record_offset: given.record_offset,
            is_opaque: match given.opacity {
                SLAG_OPACITY_OF_MODEL => None,
                SLAG_OPACITY_OPAQUE => Some(true),
                SLAG_OPACITY_NOT_OPAQUE => Some(false),
                n => return unknown(&format!("{name}.opacity"), n.0),
            },
            is_two_sided: flag(given.is_two_sided, &format!("{name}.is_two_sided"))?,
            is_flipped: flag(given.is_flipped, &format!("{name}.is_flipped"))?,
        });
    }
    Ok(out)
}
