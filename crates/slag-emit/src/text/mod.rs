//! Text in MSL, WGSL, HLSL and GLSL.
//!
//! The languages share how a function is written: which values get a name, where parentheses go, and how regions become statements.
//! What differs is mostly spelling and stands in tables. The rest is in a file for each subject, side by side for all languages.
//!
//! | File | Subject |
//! |---|---|
//! | `names` | Unique names |
//! | `expr`, `literal` | Texts of expressions and numbers |
//! | `types`, `memory` | Names of types, and declarations whose bytes the host sees |
//! | `plan` | Which values are written where they are used |
//! | `body` | Statements |
//! | `ops`, `spelling` | Instructions without effects, and the table of their names |
//! | `texture`, `threads`, `buffers` | Instructions on resources and between threads |
//! | `coop` | Products of cooperative vectors with matrices in memory |
//! | `matrix` | Cooperative matrices |
//! | `rays` | Queries and what a ray hits |
//! | `late` | Arrays whose length the host sets |
//! | `globals`, `entry` | Declarations of resources, entry points and their inputs and outputs |
//! | `chosen` | Names and forms of declarations that a host asks for |

mod blocks;
mod body;
mod buffers;
mod chosen;
mod coop;
mod entry;
mod expr;
mod globals;
mod hits;
mod instruction;
mod late;
mod literal;
mod matrix;
mod memory;
pub(crate) mod names;
mod native;
mod nodes;
mod numbers;
mod ops;
mod own;
mod passed;
mod plan;
mod print;
mod rays;
mod references;
mod setup;
mod spelling;
mod stage;
mod texture;
mod threads;
mod types;

use crate::exported::{self, Exported};
use crate::hits::Vendor;
use blocks::{Block, Member, Shape};
use body::Frame;
use core::fmt;
use expr::Expr;
use globals::{Hidden, Traits};
use memory::{Abi, Element, Stored, StructForm};
pub(crate) use names::{Namer, is_usable, is_usable_for_function};
pub(crate) use own::{Kind, Renamed};
use references::Reference;
use slag_base::{
    Code, Diag, Diags, List, Map, Name, Names, Set, Severity, Sources, Span, Table, Text, text,
};
use slag_ir::*;
use types::Extent;

/// How `#line` names a file.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Files {
    /// As every compiler of the language takes it.
    #[default]
    Usual,
    /// By its name. A compiler of GLSL needs an extension for that.
    Names,
    /// By a number, as in GLSL. Compilers of the other languages do not take it.
    Numbers,
}

/// What the host may choose about the text.
#[derive(Clone, Copy, Default)]
pub struct Options<'a> {
    /// Set to write `#line` directives, with the files that they name. WGSL has no such directive.
    pub lines: Option<&'a Sources>,
    /// How the directives name the files.
    pub files: Files,
    /// Parameters, and the members of constant buffers, keep their names where the language allows it.
    pub keeps_names: bool,
    /// HLSL gets the members of constant buffers without a struct around them, unless something takes the whole buffer.
    pub spreads_buffers: bool,
    /// The host has promised `GL_NV_shader_invocation_reorder`, which GLSL then uses for hit objects instead of the extension for all devices.
    pub has_nv_hits: bool,
    /// What the code calls its entry points, if not as the source does. Diagnostics say the name in the source.
    pub entry_name: Option<Name>,
}

/// Writes the entry points, with everything they need, as one source file.
///
/// Gives nothing when the module contains something that the language cannot express or that is not handled.
/// The diagnostics then say what and where.
pub fn emit(
    module: &Module<Target>,
    platform: &Platform,
    entries: &[EntryId],
    options: &Options,
    room: &mut Room,
    names: &Names,
    diags: &mut Diags,
) -> Option<Text> {
    let before = diags.errors();
    // A GLSL file has no second entry point, whatever its name is.
    if platform.lang != Lang::Glsl {
        exported::check_entries(
            module,
            platform.lang,
            entries,
            options.entry_name,
            names,
            diags,
        );
    }
    match platform.lang {
        Lang::Glsl => crate::pushed::check(module, entries, "Vulkan", names, diags),
        Lang::Wgsl => {
            crate::pushed::check(module, entries, "WGSL", names, diags);
            crate::limits::check_bindings(module, entries, names, diags);
        }
        Lang::Hlsl => crate::limits::nodes_beside_matrices(module, entries, diags),
        _ => {}
    }
    let mut e = Emitter::new(module, platform, options, names, diags);
    e.most = room.code(module);
    if platform.lang == Lang::Hlsl && borders::halves_of_host(module).is_some() {
        // Without the option they would have 32 bits, and nothing would lie where the host puts it.
        e.head(
            "#ifndef __HLSL_ENABLE_16_BIT\n#error \"compile this with the option -enable-16bit-types\"\n#endif",
        );
    }
    e.module(entries);
    if e.is_full() {
        room.overflow();
        return None;
    }
    let (text, renamed) = e.finish();
    let is_written = diags.errors() == before;
    match platform.lang {
        _ if !is_written => {}
        Lang::Hlsl => crate::limits::warn(module, entries, names, diags),
        Lang::Wgsl => {
            crate::limits::warn_for_browsers(module, entries, names, diags);
            crate::limits::warn_about_tests(module, entries, names, diags);
        }
        _ => {}
    }
    // Nobody can meet the new name of a function that is not written.
    if is_written {
        for d in renamed {
            diags.push(d);
        }
    }
    is_written.then_some(text)
}

/// How deep types and regions may be nested. Each level takes some of the stack.
const MAX_DEPTH: u32 = 300;

struct Emitter<'a> {
    m: &'a Module<Target>,
    names: &'a Names,
    platform: &'a Platform,
    lang: Lang,
    options: &'a Options<'a>,
    diags: &'a mut Diags,
    /// The place in the source that messages are about.
    span: Span,
    depth: u32,

    namer: Namer,
    /// What keeps its name from the source.
    own: List<own::Own>,
    /// Lines that have to stand before everything else.
    heads: Set<Text>,
    /// The texts that the program wants before its code, in the order in which it asks for them.
    preludes: Set<Text>,
    /// Whether some ray leaves out a kind of primitives, which a file of GLSL says once for all of them.
    skips_primitives: bool,
    /// The version of GLSL that the file needs, whatever extensions a compiler has.
    glsl_version: u32,
    /// Where the file has its hit objects from, once it needs them.
    hits_of: Option<Vendor>,
    /// The blocks of GLSL with the built-in values of vertices and primitives.
    vertices: List<setup::Vertices>,
    /// Types, resources, constants and helper functions, each after what it needs.
    decls: Text,
    /// The functions that are complete.
    funcs: Text,
    /// The statements of the function being written.
    out: Text,
    /// How many bytes all of these may have.
    most: usize,
    indent: u32,
    /// The line and file that the last `#line` directive has set.
    line: Option<(u32, Text)>,
    /// The files in `#line` directives. GLSL names them by their position here.
    files: List<Text>,
    /// The place in the source that the next line of the text comes from.
    place: Option<slag_base::Loc>,

    fields: Map<StructId, List<Text>>,
    /// The names that the host wants to find again, and the structs whose fields have such names.
    kept: Map<GlobalId, Text>,
    kept_fields: Set<StructId>,
    /// The constant buffers without a struct around their members, and the names of these by that of the buffer.
    spread: Set<GlobalId>,
    /// The resources that come in through a parameter of an exported function, so nothing declares them.
    taken: Set<GlobalId>,
    members_of: Map<Text, List<Text>>,
    forms: Map<(StructId, Abi), StructForm>,
    /// How arrays are declared, by the type and distance of their elements and how they are stored.
    elements: Map<(TypeId, u32, Stored), Element>,
    /// The structs around the contents of constant buffers for which HLSL wants a struct.
    contents: Map<(TypeId, Stored), Text>,
    extents: Table<TypeId, Extent>,
    /// The place of each global that has been declared.
    globals: Map<GlobalId, Expr>,
    /// Constants that needed a declaration.
    constants: Map<ConstId, Text>,
    helpers: Map<&'static str, Text>,
    /// The functions that are one instruction of SPIR-V, by all that their declaration says.
    instructions: Map<Text, Text>,
    /// The functions of GLSL that copy values with arrays whose length the host sets, and those that return such values of zeros.
    late_copiers: Map<TypeId, Text>,
    late_zeros: Map<TypeId, Text>,
    functions: Map<FuncId, Text>,
    /// For each function what it needs from the entry point.
    hidden: Map<FuncId, List<Hidden>>,
    effects: Map<FuncId, Effect>,
    traits: Map<GlobalId, Traits>,
    /// The names under which GLSL has a raw buffer once more, with elements of another type, by its scalar and the number of them.
    views: Map<(GlobalId, Scalar, u32), Text>,
    /// The globals that the entry points reach.
    used: Set<GlobalId>,
    atomic_fields: Set<(StructId, u32)>,
    /// The structs with atomic fields, also those further inside.
    atomic_structs: Set<StructId>,
    /// The structs that others see. In HLSL they say how their matrices lie and what their members mean.
    seen: Set<StructId>,
    exported: Exported,
    /// The structs that have the names of exported ones, with the text of their fields.
    declared: Map<Text, (StructId, Text)>,
    /// The structs whose size decides where something else is, because they are elements of arrays or parts of structs.
    repeated: Set<StructId>,
    blocks: List<Block>,
    /// The outermost block of each global that is in one.
    roots: Map<GlobalId, u32>,
    /// What the structs of blocks have besides numbers, by offset.
    members: Map<Shape, List<Member>>,
    /// The structs of blocks without numbers: what they are named after, and the name once they are declared.
    own_structs: List<(Text, Option<Text>)>,
    /// The types of pointers in GLSL, by what they lead to.
    references: Map<TypeId, Reference>,
    /// The targets whose blocks are declared at the end.
    waiting: List<TypeId>,
    /// What the rules of storage buffers make of a struct, where they agree with its layout.
    standard: Map<StructId, Option<(u32, u32)>>,
    /// The warnings about what the host or others look for by a name that it could not keep.
    renamed: List<Diag>,
    /// Types that the language lacks and that have been reported.
    missing: Set<Scalar>,
    /// Elements of buffers that take another distance than the layout says, which has been reported.
    misplaced: Set<TypeId>,
    /// The struct that an entry point returns, with the stage whose attributes it carries.
    returned: Map<StructId, Stage>,
    /// The names of the parameters for system values.
    systems: Map<System, Text>,
    /// The stages that each function runs in, one bit for each.
    stages: Map<FuncId, u32>,
    /// The stage of all entry points, if it is the same.
    stage: Option<Stage>,
    frame: Frame,
}

impl<'a> Emitter<'a> {
    fn new(
        m: &'a Module<Target>,
        platform: &'a Platform,
        options: &'a Options<'a>,
        names: &'a Names,
        diags: &'a mut Diags,
    ) -> Self {
        Emitter {
            m,
            names,
            platform,
            lang: platform.lang,
            options,
            diags,
            span: Span::NONE,
            depth: 0,
            namer: Namer::default(),
            own: List::new(),
            heads: Set::new(),
            preludes: Set::new(),
            skips_primitives: false,
            glsl_version: 450,
            hits_of: None,
            vertices: List::new(),
            decls: Text::new(),
            funcs: Text::new(),
            out: Text::new(),
            most: usize::MAX,
            indent: 0,
            line: None,
            files: List::new(),
            place: None,
            fields: Map::new(),
            kept: Map::new(),
            kept_fields: Set::new(),
            spread: Set::new(),
            taken: Set::new(),
            members_of: Map::new(),
            forms: Map::new(),
            elements: Map::new(),
            contents: Map::new(),
            extents: Table::new(),
            globals: Map::new(),
            constants: Map::new(),
            helpers: Map::new(),
            instructions: Map::new(),
            late_copiers: Map::new(),
            late_zeros: Map::new(),
            functions: Map::new(),
            hidden: Map::new(),
            effects: Map::new(),
            traits: Map::new(),
            views: Map::new(),
            used: Set::new(),
            atomic_fields: Set::new(),
            atomic_structs: Set::new(),
            seen: Set::new(),
            exported: Exported::default(),
            declared: Map::new(),
            repeated: Set::new(),
            blocks: List::new(),
            roots: Map::new(),
            members: Map::new(),
            own_structs: List::new(),
            references: Map::new(),
            waiting: List::new(),
            standard: Map::new(),
            renamed: List::new(),
            missing: Set::new(),
            misplaced: Set::new(),
            returned: Map::new(),
            systems: Map::new(),
            stages: Map::new(),
            stage: None,
            frame: Frame::default(),
        }
    }

    fn module(&mut self, entries: &[EntryId]) {
        if !matches!(
            self.lang,
            Lang::Metal | Lang::Wgsl | Lang::Hlsl | Lang::Glsl
        ) {
            self.unsupported(format_args!("{} as text", self.lang.title()));
            return;
        }
        if self.lang == Lang::Glsl && entries.len() > 1 {
            self.unsupported(
                "more than one entry point in one GLSL file, where all are called main,",
            );
            return;
        }
        if !self.find_extents() {
            return;
        }
        let Some(order) = self.call_order(entries) else {
            return;
        };
        for &e in entries {
            let entry = &self.m.entries[e];
            self.namer.reserve(
                self.names
                    .get(self.options.entry_name.unwrap_or(entry.name)),
            );
            for f in [Some(entry.func), entry.setup.patch].into_iter().flatten() {
                *self.stages.get_or_insert_with(f, || 0) |= 1 << entry.stage as u32;
            }
            if self.lang == Lang::Glsl {
                let lines = self.setup_glsl(e, entry);
                self.decls.push_str(&lines);
            }
        }
        for (f, stages) in self.exports() {
            self.stages.insert(f, stages);
        }
        self.find_exported();
        if self.lang == Lang::Hlsl {
            exported::check_matrices(self.m, self.lang, self.names, self.diags);
            for &t in seen_by_others(self.m).iter() {
                if let Type::Struct(s) = self.m.ty(t) {
                    self.seen.insert(s);
                }
            }
        }
        self.keep_names();
        self.find_spread(&order);
        let mut stages = entries.iter().map(|&e| self.m.entries[e].stage);
        self.stage = stages.next().filter(|&s| stages.all(|t| s == t));
        self.find_returned(entries);
        self.find_repeated();
        self.find_blocks();
        self.survey(&order, entries);
        self.check_order();
        // Entry points come last, because every function has to stand before its callers.
        for &f in &order {
            let starts = |e: &EntryPoint| e.func == f || e.setup.patch == Some(f);
            if !entries.iter().any(|&e| starts(&self.m.entries[e])) {
                self.function(f);
            }
        }
        for &e in entries {
            self.entry_point(e);
        }
        self.finish_references();
    }

    /// Chooses the names of the functions that others call, and of the structs that go in and out of them.
    fn find_exported(&mut self) {
        let m = self.m;
        // Only what is known about the module decides, so the choice does not depend on the names.
        let mut namer = core::mem::take(&mut self.namer);
        let mut out = Exported::new(m, self.lang, self.names, &mut namer, |s| {
            self.exported_suffix(s)
        });
        self.namer = namer;
        for r in &out.renamed {
            self.renamed.push(r.warning(self.lang));
        }
        for (&f, name) in out.functions.iter_mut() {
            if **name == *self.names.get(m.funcs[f].name) {
                *name = self.keep(Kind::Function, m.funcs[f].span, name);
            }
        }
        let mut kept: Map<Text, Text> = Map::new();
        for (&s, name) in out.structs.iter_mut() {
            if **name == *self.names.get(m.structs[s].name) {
                let keep = || self.keep(Kind::Struct, m.structs[s].span, name);
                *name = kept.get_or_insert_with(name.clone(), keep).clone();
            }
        }
        self.exported = out;
        self.taken = m.taken();
    }
    /// The functions that code outside of the file calls, with their stages.
    fn exports(&self) -> impl Iterator<Item = (FuncId, u32)> + 'a {
        let all = self.m.funcs.iter();
        all.filter_map(|(id, f)| match f.inline {
            Inline::Exported(stages) => Some((id, stages)),
            _ => None,
        })
    }

    /// The whole text, and the warnings about names that it does not have as they are in the source.
    fn finish(mut self) -> (Text, List<Diag>) {
        let mut t = Text::new();
        t.push_str(match self.lang {
            Lang::Metal => {
                "#include <metal_stdlib>\n#include <metal_math>\n#include <metal_texture>\nusing namespace metal;\n"
            }
            _ => "",
        });
        if self.lang == Lang::Glsl {
            t.push_str(&text!("#version {}\n", self.glsl_version));
        }
        for h in self.heads.iter() {
            t.push_str(h);
            t.push('\n');
        }
        for p in self.preludes.iter() {
            t.push_str(p);
            t.push('\n');
        }
        if self.skips_primitives {
            t.push_str("layout(primitive_culling);\n");
        }
        if !t.is_empty() {
            t.push('\n');
        }
        t.push_str(&self.vertex_blocks());
        t.push_str(&self.decls);
        t.push_str(&self.funcs);
        let end = t.trim_end().len();
        t.truncate(end);
        t.push('\n');
        let t = self.settle_names(t);
        (t, self.renamed)
    }

    /// Whether the text has become too long. Then it ends anywhere, and nobody may see it.
    fn is_full(&self) -> bool {
        self.decls.len() + self.funcs.len() + self.out.len() > self.most
    }
    /// Reports something that cannot be written. The text goes on, so that all problems are found at once.
    fn unsupported(&mut self, what: impl fmt::Display) {
        let help = crate::instead::NOTHING;
        self.diags.push(Diag::unsupported(self.span, what, help));
    }
    /// The module breaks a promise of [`slag_ir::target`], which is not the fault of the shader.
    fn internal(&mut self, what: impl fmt::Display) {
        let what = text!("{what}");
        self.diags
            .push(Diag::new(Severity::Error, Code::INTERNAL, self.span, what));
    }
    /// Reports something that the language does not have, with what to write in its place.
    fn absent(&mut self, what: impl fmt::Display, help: &str) {
        let d = Diag::absent(self.span, self.lang.title(), what);
        self.diags.push(d.help(help));
    }
    /// Reports something that the language does not have, and that upstream refuses as well.
    fn lacks(&mut self, code: u32, message: Text, help: Text) {
        self.diags
            .push(Diag::error(code, self.span, message).help(help));
    }
    fn lacks_system(&mut self, s: System) {
        let message = text!(
            "system value semantic '{}' is not supported for the current target",
            s.name()
        );
        let help = text!("leave it out when compiling for {}", self.lang.title());
        self.lacks(55202, message, help);
    }
    fn lacks_operation(&mut self, name: &str) {
        let message = text!("intrinsic operation '{name}' is not supported for the current target");
        let help = text!(
            "give {} other code with '__target_switch'",
            self.lang.title()
        );
        self.lacks(55204, message, help);
    }

    /// Goes one level deeper into a type or a region, or reports that it is too deep.
    fn enter(&mut self, what: &str) -> bool {
        if self.depth >= MAX_DEPTH {
            self.unsupported(format_args!("more than {MAX_DEPTH} levels of {what}"));
            return false;
        }
        self.depth += 1;
        true
    }
    fn leave(&mut self) {
        self.depth -= 1;
    }

    /// Adds a line at the top of the file, once.
    fn head(&mut self, line: &str) {
        if !self.heads.contains(line) {
            self.heads.insert(line.into());
        }
    }
    fn extension(&mut self, name: &str) {
        self.head(&text!("#extension {name} : require"));
    }

    /// Writes one line of the function.
    fn put(&mut self, line: impl fmt::Display) {
        if let Some(loc) = self.place.take() {
            self.source_line(loc);
        }
        for _ in 0..self.indent {
            self.out.push_str("    ");
        }
        let start = self.out.len();
        let _ = fmt::Write::write_fmt(&mut self.out, format_args!("{line}\n"));
        if let Some((n, _)) = &mut self.line {
            // The compiler of the text counts on from the last directive.
            // A program can call a line by the largest number there is, and the lines after it keep this number.
            let more = self.out[start..].bytes().filter(|&b| b == b'\n').count();
            *n = n.saturating_add(more as u32);
        }
    }
    fn open(&mut self) {
        self.put("{");
        self.indent += 1;
    }
    fn close(&mut self) {
        self.indent -= 1;
        self.put("}");
    }

    /// Tells the compiler of the text which line of the source the next line comes from.
    fn source_line(&mut self, loc: slag_base::Loc) {
        let Some(sources) = self.options.lines else {
            return;
        };
        if self.lang == Lang::Wgsl {
            return;
        }
        let Some(place) = sources.place(sources.visible(Span::at(loc, 0)).start) else {
            return;
        };
        let (path, line) = sources.shown(&place);
        if self
            .line
            .as_ref()
            .is_some_and(|(l, p)| *l == line && &**p == path)
        {
            return;
        }
        let is_glsl = self.lang == Lang::Glsl;
        if is_glsl && self.options.files == Files::Names {
            self.extension("GL_GOOGLE_cpp_style_line_directive");
        }
        let has_numbers = match self.options.files {
            Files::Usual => is_glsl,
            files => files == Files::Numbers,
        };
        let file = if has_numbers {
            let old = self.files.iter().position(|f| &**f == path);
            let number = old.unwrap_or_else(|| {
                self.files.push(path.into());
                self.files.len() - 1
            });
            text!("{number}")
        } else {
            let mut quoted = Text::from("\"");
            for c in path.chars() {
                if matches!(c, '"' | '\\') {
                    quoted.push('\\');
                }
                quoted.push(c);
            }
            quoted.push('"');
            quoted
        };
        self.line = Some((line, path.into()));
        let _ = fmt::Write::write_fmt(&mut self.out, format_args!("#line {line} {file}\n"));
    }
}
