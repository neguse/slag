//! Capabilities: what a target offers, and what code needs.
//!
//! A [`Need`] says for each target and stage which features have to be there.
//! `raytracing` needs a shader model from HLSL, an extension from SPIR-V, and does not exist for WGSL.
//! The names and their meaning are data, see `tools/capabilities.py`.

use crate::caps_table::{ATOMS, NAMES, ROWS, SETS, STAGES, TARGETS, WORDS};
use crate::module::Stage;
use crate::target::Lang;
use core::fmt;
use slag_base::{List, Text, list, text};

/// A name for a capability, which is its position in the order of the names.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct Cap(pub u16);

impl Cap {
    /// The number that stands for `default` among those of capabilities.
    pub const DEFAULT: i64 = -1;
    pub fn find(name: &str) -> Option<Cap> {
        let i = NAMES.binary_search_by(|(n, ..)| (*n).cmp(name)).ok()?;
        Some(Cap(i as u16))
    }
    /// All of them, in the order of their names.
    pub fn all() -> impl Iterator<Item = Cap> {
        (0..NAMES.len()).map(|i| Cap(i as u16))
    }
    pub fn name(self) -> &'static str {
        NAMES[self.0 as usize].0
    }
    /// Names that start with `_` are for the library. Users have a name without it.
    pub fn is_internal(self) -> bool {
        self.name().starts_with('_')
    }
    /// The name in messages.
    pub fn public_name(self) -> &'static str {
        self.name().trim_start_matches('_')
    }
    /// The language that this is a version of. The versions of one language also mean something for the others.
    pub fn language(self) -> Option<Lang> {
        let families = [
            ("sm_", Lang::Hlsl),
            ("GLSL_", Lang::Glsl),
            ("glsl_spirv_", Lang::Glsl),
            ("spirv_", Lang::Spirv),
            ("metallib_", Lang::Metal),
            ("METAL_", Lang::Metal),
        ];
        let name = self.public_name();
        let family = families.iter().find(|(start, _)| name.starts_with(start));
        family.map(|&(_, lang)| lang)
    }
    /// Whether this is a version of the language, or of the other one that Direct3D has.
    pub fn is_version_of(self, lang: Lang) -> bool {
        self.language()
            .is_some_and(|l| l == lang || l.is_d3d() && lang.is_d3d())
    }
    /// How the profile for a version is written. Only the capabilities of GLSL have large letters.
    pub fn profile_name(self) -> Text {
        let name = self.public_name();
        match name.strip_prefix("GLSL_") {
            Some(v) => text!("glsl_{v}"),
            None => Text::from(name),
        }
    }
    pub fn need(self) -> Need {
        let mut out = Need::default();
        for &(targets, stages, atoms) in self.rows() {
            for target in Bits(targets) {
                out.cells.push(Cell {
                    target,
                    stages,
                    atoms: Atoms(SETS[atoms as usize]),
                });
            }
        }
        out.tidy();
        out
    }
    /// The targets that the name stands for when it says nothing else about them. `cpp` stands for two, `sm_6_6` for none.
    pub fn whole_targets(self) -> List<Cap> {
        let own = self.need();
        let targets: List<Cap> = own.by_target().filter_map(|n| n.only_target()).collect();
        let all = targets
            .iter()
            .fold(Need::default(), |all, t| all.or(&t.need()));
        if all == own { targets } else { List::new() }
    }
    /// The stage alone. A name such as `raygen` also asks for a target that has ray tracing.
    pub fn stage(self) -> Option<Cap> {
        let is_stage = |c: &Cap| STAGES.contains(&c.0);
        let alone = || Cap::find(&text!("_{}", self.name()));
        Some(self)
            .filter(is_stage)
            .or_else(|| alone().filter(is_stage))
    }
    fn rows(self) -> &'static [(u16, u16, u16)] {
        let (_, start, len) = NAMES[self.0 as usize];
        &ROWS[start as usize..][..len as usize]
    }
    /// All atoms that the name can bring with it.
    fn brings(self) -> Atoms {
        let sets = self.rows().iter().map(|&(_, _, a)| Atoms(SETS[a as usize]));
        sets.fold(Atoms::default(), Atoms::or)
    }
}

/// The numbers of the bits that are set.
struct Bits(u16);

impl Iterator for Bits {
    type Item = u8;
    fn next(&mut self) -> Option<u8> {
        let i = self.0.trailing_zeros();
        self.0 &= self.0.wrapping_sub(1);
        (i < 16).then_some(i as u8)
    }
}

/// A set of features, without targets and stages.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Default, Debug)]
pub struct Atoms([u64; WORDS]);

impl Atoms {
    fn map(self, other: Atoms, f: impl Fn(u64, u64) -> u64) -> Atoms {
        Atoms(core::array::from_fn(|i| f(self.0[i], other.0[i])))
    }
    fn or(self, other: Atoms) -> Atoms {
        self.map(other, |a, b| a | b)
    }
    fn without(self, other: Atoms) -> Atoms {
        self.map(other, |a, b| a & !b)
    }
    fn covers(self, other: Atoms) -> bool {
        other.without(self) == Atoms::default()
    }
    fn len(self) -> u32 {
        self.0.iter().map(|w| w.count_ones()).sum()
    }
    fn has(self, atom: usize) -> bool {
        self.0[atom / 64] >> (atom % 64) & 1 != 0
    }
    /// The names of the atoms that no other one of the set brings with it, in the order of their definition.
    fn essence(self) -> List<Cap> {
        let all: List<(usize, Atoms)> = (0..ATOMS.len())
            .filter(|&i| self.has(i))
            .map(|i| (i, Cap(ATOMS[i]).brings()))
            .collect();
        let implied = |a: usize| all.iter().any(|&(b, brings)| b != a && brings.has(a));
        let own = all.iter().filter(|(a, _)| !implied(*a));
        own.map(|&(a, _)| Cap(ATOMS[a])).collect()
    }
}

/// What some stages of one target need.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
struct Cell {
    target: u8,
    /// One bit for each stage.
    stages: u16,
    atoms: Atoms,
}

/// What code needs from the target that runs it, or what a target has.
///
/// The default says nothing: the code runs everywhere.
/// Otherwise it runs only for the targets and stages that are listed.
/// Equal needs have equal fields, because cells are sorted and those that only differ in the stages are one.
#[derive(Clone, PartialEq, Eq, Hash, Default)]
pub struct Need {
    cells: List<Cell>,
    /// Parts of the code exclude each other, so it runs nowhere.
    impossible: bool,
}

/// Why a declaration does not allow what its code needs.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Lack {
    /// The code does not run for a target that the declaration promises.
    Target(Cap),
    /// The code does not run in a stage that the declaration promises for a target.
    Stage { stage: Cap, target: Cap },
    /// The code runs for a target or stage that the declaration does not name.
    Beyond(Cap),
    /// The code needs features that the declaration does not name.
    Features(List<Cap>),
}

impl Need {
    pub fn bytes(&self) -> usize {
        let Need {
            cells,
            impossible: _,
        } = self;
        cells.bytes()
    }
    /// What is known when all that is said is a target.
    pub fn of_lang(lang: Lang) -> Need {
        let name = match lang {
            Lang::Spirv => "spirv",
            Lang::Glsl => "glsl",
            Lang::Hlsl | Lang::Dxil => "hlsl",
            Lang::Metal => "metal",
            Lang::Wgsl => "wgsl",
            // The interpreter runs a program like upstream's target for functions that run on the CPU.
            Lang::Interp => "cpu_kernel_cpp",
        };
        Need::named(name)
    }
    pub fn of_stage(stage: Stage) -> Need {
        Need::named(match stage {
            Stage::RayGeneration => "_raygen",
            Stage::Intersection => "_intersection",
            Stage::AnyHit => "_anyhit",
            Stage::ClosestHit => "_closesthit",
            Stage::Miss => "_miss",
            Stage::Callable => "_callable",
            Stage::Mesh => "_mesh",
            Stage::Amplification => "_amplification",
            Stage::Node => "_node",
            s => s.name(),
        })
    }
    /// What a name of the table needs.
    pub fn named(name: &str) -> Need {
        Cap::find(name).map(Cap::need).unwrap_or_default()
    }
    pub fn is_empty(&self) -> bool {
        self.cells.is_empty() && !self.impossible
    }
    pub fn is_impossible(&self) -> bool {
        self.impossible
    }
    fn tidy(&mut self) {
        self.cells.retain(|c| c.stages != 0);
        let mut out: List<Cell> = List::new();
        for c in &self.cells {
            match out
                .iter_mut()
                .find(|o| o.target == c.target && o.atoms == c.atoms)
            {
                Some(o) => o.stages |= c.stages,
                None => out.push(*c),
            }
        }
        out.sort_unstable_by_key(|c| (c.target, c.stages.trailing_zeros()));
        self.cells = out;
    }
    fn targets(&self) -> u16 {
        self.cells.iter().fold(0, |m, c| m | 1 << c.target)
    }
    fn stages(&self, target: u8) -> u16 {
        let of = self.cells.iter().filter(|c| c.target == target);
        of.fold(0, |m, c| m | c.stages)
    }
    /// The targets that this has and the other one lacks.
    pub fn targets_beyond(&self, other: &Need) -> Need {
        let more = self.targets() & !other.targets();
        self.filtered(|c| more >> c.target & 1 != 0)
    }
    /// The stages that this has and the other one lacks, for the targets of both.
    pub fn stages_beyond(&self, other: &Need) -> Need {
        let both = self.targets() & other.targets();
        let mut out = self.filtered(|c| both >> c.target & 1 != 0);
        for c in out.cells.iter_mut() {
            c.stages &= !other.stages(c.target);
        }
        out.tidy();
        out
    }
    fn filtered(&self, keep: impl Fn(&Cell) -> bool) -> Need {
        Need {
            cells: self.cells.iter().filter(|c| keep(c)).copied().collect(),
            impossible: false,
        }
    }
    /// One need for each target.
    pub fn by_target(&self) -> impl Iterator<Item = Need> {
        Bits(self.targets()).map(|t| self.filtered(|c| c.target == t))
    }
    pub fn target_names(&self) -> List<Cap> {
        let all = Bits(self.targets());
        all.map(|t| Cap(TARGETS[t as usize])).collect()
    }
    /// Whether some part needs this feature.
    pub fn mentions(&self, feature: Cap) -> bool {
        let atom = ATOMS.iter().position(|&a| a == feature.0);
        atom.is_some_and(|a| self.cells.iter().any(|c| c.atoms.has(a)))
    }
    /// The target, if there is only one.
    pub fn only_target(&self) -> Option<Cap> {
        let t = self.targets();
        t.is_power_of_two()
            .then(|| Cap(TARGETS[t.trailing_zeros() as usize]))
    }
    /// The stages that all targets have in common.
    pub fn common_stages(&self) -> List<Cap> {
        let common = Bits(self.targets()).fold(u16::MAX, |m, t| m & self.stages(t));
        let common = if self.cells.is_empty() { 0 } else { common };
        Bits(common).map(|s| Cap(STAGES[s as usize])).collect()
    }

    /// What code needs that needs both.
    pub fn and(&self, other: &Need) -> Need {
        if self.is_empty() || other.impossible {
            return other.clone();
        }
        if other.is_empty() || self.impossible {
            return self.clone();
        }
        let mut out = Need::default();
        for a in &self.cells {
            for b in other.cells.iter().filter(|b| b.target == a.target) {
                out.cells.push(Cell {
                    target: a.target,
                    stages: a.stages & b.stages,
                    atoms: a.atoms.or(b.atoms),
                });
            }
        }
        out.tidy();
        out.impossible = out.cells.is_empty();
        out
    }
    /// Like [`Need::and`], but a target stays as it is when the other side excludes all its stages.
    pub fn and_where_possible(&self, other: &Need) -> Need {
        if self.impossible || other.is_empty() || other.impossible {
            return self.clone();
        }
        if self.is_empty() {
            return other.clone();
        }
        let mut out = Need::default();
        for part in self.by_target() {
            let both = part.and(other);
            let kept = if both.impossible { part } else { both };
            out.cells.extend(kept.cells);
        }
        out
    }
    /// What several declarations allow that stand next to each other: every target and stage of any of them.
    pub fn or(&self, other: &Need) -> Need {
        let mut out = self.clone();
        for new in &other.cells {
            let mut rest = new.stages;
            let mut split: List<Cell> = List::new();
            for c in out.cells.iter_mut().filter(|c| c.target == new.target) {
                let both = c.stages & new.stages;
                c.stages &= !both;
                rest &= !both;
                split.push(Cell {
                    stages: both,
                    atoms: c.atoms.or(new.atoms),
                    ..*new
                });
            }
            split.push(Cell {
                stages: rest,
                ..*new
            });
            out.cells.extend(split);
        }
        out.tidy();
        out.impossible |= other.impossible;
        out
    }
    /// The part for one target and some stages.
    fn part(&self, target: u8, stages: u16) -> Need {
        let mut out = self.filtered(|c| c.target == target);
        out.cells.iter_mut().for_each(|c| c.stages &= stages);
        out.tidy();
        out
    }
    /// Adds a case to those of a switch.
    ///
    /// Of two cases for the same target, or the same stage, the switch needs only what the smaller one needs.
    /// If neither is smaller, the result is what the earlier cases need there.
    pub fn or_weaker(&self, case: &Need, by_stage: bool) -> Result<Need, Need> {
        let mut out = self.clone();
        for t in Bits(case.targets()) {
            let mut left = if by_stage { case.stages(t) } else { u16::MAX };
            while left != 0 {
                let stages = if by_stage {
                    left.isolate_lowest_one()
                } else {
                    left
                };
                left &= !stages;
                let (old, new) = (out.part(t, stages), case.part(t, stages));
                let both = old.or(&new);
                if old.is_empty() || both == old {
                    for c in out.cells.iter_mut().filter(|c| c.target == t) {
                        c.stages &= !stages;
                    }
                    out = out.or(&new);
                } else if both != new {
                    return Err(old);
                }
            }
        }
        Ok(out)
    }
    /// The same without the library of one vendor, where HLSL has the functions itself.
    ///
    /// Hit objects are in Direct3D twice. A target has one set of features here, so a name that stands for either of them has both.
    fn without_vendor(&self) -> Need {
        let atom = |name| {
            let cap = Cap::find(name).map(|c| c.0);
            ATOMS.iter().position(|&a| Some(a) == cap)
        };
        let mut out = self.clone();
        if let (Some(vendor), Some(own)) = (atom("hlsl_nvapi"), atom("ser_hlsl_native")) {
            for c in out.cells.iter_mut().filter(|c| c.atoms.has(own)) {
                c.atoms.0[vendor / 64] &= !(1 << (vendor % 64));
            }
        }
        out
    }
    /// Whether no target and stage is in both.
    pub fn excludes(&self, other: &Need) -> bool {
        let shared = |a: &Cell| {
            let same = |b: &Cell| a.target == b.target && a.stages & b.stages != 0;
            other.cells.iter().any(same)
        };
        !self.is_empty() && !other.is_empty() && !self.cells.iter().any(shared)
    }
    /// Whether a place that has all this can run what needs the other, on all targets of the other.
    pub fn covers(&self, other: &Need) -> bool {
        other.cells.iter().all(|o| {
            let of = self.cells.iter().filter(|c| c.target == o.target);
            let covered = of
                .filter(|c| c.atoms.covers(o.atoms))
                .fold(0, |m, c| m | c.stages);
            o.stages & !covered == 0
        })
    }
    /// Whether some target and stage has what the other needs there.
    pub fn covers_some(&self, other: &Need) -> bool {
        self.cells.iter().any(|a| {
            let fits = |b: &Cell| {
                a.target == b.target && a.stages & b.stages != 0 && a.atoms.covers(b.atoms)
            };
            other.cells.iter().any(fits)
        })
    }
    /// Whether what a declaration says is enough for what its code needs.
    ///
    /// With `exact`, the code may not run anywhere else either.
    pub fn allows(&self, code: &Need, exact: bool) -> Result<(), Lack> {
        if self.is_empty() || code.is_empty() || code.impossible {
            return Ok(());
        }
        let first = |names: &[u16], bits: u16| Cap(names[bits.trailing_zeros() as usize]);
        // With as many on both sides, what is missing counts and not what is there instead.
        let beyond = |own: u16, other: u16| exact && other.count_ones() > own.count_ones();
        let (own, other) = (self.targets(), code.targets());
        if beyond(own, other) {
            return Err(Lack::Beyond(first(&TARGETS, other & !own)));
        }
        for t in Bits(own) {
            if other >> t & 1 == 0 {
                return Err(Lack::Target(Cap(TARGETS[t as usize])));
            }
            let (own, other) = (self.stages(t), code.stages(t));
            if beyond(own, other) {
                return Err(Lack::Beyond(first(&STAGES, other & !own)));
            }
            if own & !other != 0 {
                return Err(Lack::Stage {
                    stage: first(&STAGES, own & !other),
                    target: Cap(TARGETS[t as usize]),
                });
            }
            let missing = self.part(t, u16::MAX).missing(code);
            if !missing.is_empty() {
                return Err(Lack::Features(missing));
            }
        }
        Ok(())
    }
    /// The features that the other one needs and this one lacks, for the first target and stage where there are any.
    pub fn missing(&self, other: &Need) -> List<Cap> {
        for a in &self.cells {
            for b in &other.cells {
                let shared = a.target == b.target && a.stages & b.stages != 0;
                if shared && !a.atoms.covers(b.atoms) {
                    return b.atoms.without(a.atoms).essence();
                }
            }
        }
        List::new()
    }
    /// The case that a target takes, as its position. `None` stands for `default`, which is taken when nothing else fits.
    ///
    /// Of several that fit, it is the one that uses most of what the target has.
    pub fn best_case(&self, cases: &[Option<Cap>]) -> Option<usize> {
        let mut best = cases.iter().position(|c| c.is_none()).map(|i| (0, i));
        for (i, case) in cases.iter().enumerate() {
            let Some(case) = case.map(Cap::need) else {
                continue;
            };
            let score = self.cells.iter().find_map(|a| {
                let fits = |b: &&Cell| {
                    a.target == b.target && a.stages & b.stages != 0 && a.atoms.covers(b.atoms)
                };
                Some(case.cells.iter().find(fits)?.atoms.len() + 1)
            });
            if let Some(s) = score
                && best.is_none_or(|(b, _)| s > b)
            {
                best = Some((s, i));
            }
        }
        best.map(|(_, i)| i)
    }
    /// The targets and stages, as messages name them: `'hlsl' or 'spirv' in the stage 'fragment'`. What is needed there is left out.
    pub fn places(&self) -> Text {
        let mut groups: List<(u16, List<Cap>)> = List::new();
        for t in Bits(self.targets()) {
            let (stages, name) = (self.stages(t), Cap(TARGETS[t as usize]));
            match groups.iter_mut().find(|g| g.0 == stages) {
                Some(g) => g.1.push(name),
                None => groups.push((stages, list![name])),
            }
        }
        let everywhere = Need::named("any_target").targets().count_ones() as usize;
        let mut out = Text::new();
        for (i, (stages, targets)) in groups.iter().enumerate() {
            let some = targets.len() < everywhere;
            out.push_str(if i > 0 { "; " } else { "" });
            if some {
                out.push_str(&listed(targets, " or "));
            }
            if *stages != u16::MAX {
                let names: List<Cap> = Bits(*stages).map(|s| Cap(STAGES[s as usize])).collect();
                out.push_str(if some { " in " } else { "" });
                out.push_str(if names.len() > 1 {
                    "the stages "
                } else {
                    "the stage "
                });
                out.push_str(&listed(&names, " or "));
            }
        }
        match out.is_empty() {
            true => Text::from("every target"),
            false => out,
        }
    }
}

/// A list for a sentence, such as `'a', 'b' and 'c'` with `last` as ` and `.
pub fn listed(caps: &[Cap], last: &str) -> Text {
    let mut out = Text::new();
    for (i, c) in caps.iter().enumerate() {
        let before = match i {
            0 => "",
            _ if i + 1 == caps.len() => last,
            _ => ", ",
        };
        out.push_str(before);
        out.push_str(&text!("'{}'", c.public_name()));
    }
    out
}

/// Everything: `{vertex/fragment + sm_6_0 || spirv_1_4}`. Without stages it holds for all of them.
impl fmt::Debug for Need {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("{")?;
        for (i, c) in self.cells.iter().enumerate() {
            f.write_str(if i > 0 { " || " } else { "" })?;
            for (k, s) in Bits(c.stages).enumerate().filter(|_| c.stages != u16::MAX) {
                f.write_str(if k > 0 { "/" } else { "" })?;
                f.write_str(Cap(STAGES[s as usize]).public_name())?;
            }
            f.write_str(if c.stages != u16::MAX { " + " } else { "" })?;
            // Every target that is a text brings the first of these atoms, so it says nothing.
            let mut atoms = c.atoms.essence();
            atoms.retain(|a| a.name() != "textualTarget");
            // A feature of one target says already which one it is.
            let bound = |a: &Cap| a.rows().iter().all(|r| r.0 == 1 << c.target);
            if !atoms.iter().any(bound) {
                atoms.insert(0, Cap(TARGETS[c.target as usize]));
            }
            f.write_str(&Text::joined(atoms.iter().map(|a| a.public_name()), " + "))?;
        }
        f.write_str(if self.impossible { "impossible}" } else { "}" })
    }
}

/// What a target has, and what that means for code that needs more.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Offer {
    pub has: Need,
    pub rule: Rule,
    pub platform: crate::Platform,
    /// What the target has for which the interpreter runs the program.
    /// The code of the user then takes the cases for it, while the library keeps those that the interpreter can run.
    pub stands_for: Option<Need>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Rule {
    /// Everything runs. What the target has only decides between the cases of a `__target_switch`.
    Any,
    /// The code needs to be for the target and the stage. What it needs there, the output asks for.
    Open,
    /// Somebody said what the target has, so code that needs more does not run.
    Limit,
}

/// The hit objects of HLSL. The shader model has them, whether or not somebody asks for them by name.
const HITS: (&str, &str) = ("ser_hlsl_native", "_sm_6_9");

impl Offer {
    /// What there is for an entry point.
    fn in_stage(&self, stage: Stage) -> Need {
        let place = self.has.and(&Need::of_stage(stage));
        if !stage.is_of_rays() {
            return place;
        }
        let place = place.and(&Need::named("raytracing"));
        match place.covers_some(&Need::named(HITS.1)) {
            true => place.and(&Need::named(HITS.0)),
            false => place,
        }
    }
    /// How a message names what is missing, so that the host can ask for exactly these names.
    ///
    /// Some functions need all that a shader model stands for, and its one name says more than a list of many.
    pub fn named(&self, missing: &[Cap]) -> List<Cap> {
        let by_version = |&c: &Cap| match c.name() == HITS.0 {
            true => Cap::find(HITS.1).unwrap_or(c),
            false => c,
        };
        let missing: List<Cap> = missing.iter().map(by_version).collect();
        if missing.len() <= 3 {
            return missing;
        }
        let atoms = missing
            .iter()
            .fold(Atoms::default(), |all, c| all.or(c.brings()));
        let targets = self.has.targets();
        // The number of features that a name brings to the target, if it brings all of these.
        let size = |c: Cap| {
            let mut rows = c.rows().iter();
            let &(.., set) = rows.find(|r| r.0 & targets != 0 && r.1 == u16::MAX)?;
            let own = Atoms(SETS[set as usize]);
            own.covers(atoms).then(|| own.len())
        };
        let names = Cap::all().filter(|c| !c.is_internal());
        // Several names mean the same, and those of the versions are the ones that people know.
        let order = |c: Cap| Some((size(c)?, c.language().is_none(), c));
        match names.filter_map(order).min() {
            Some((.., name)) => list![name],
            None => missing,
        }
    }
    /// Whether code runs in a stage, and otherwise what is missing. An empty list says that it is not for this target and stage at all.
    pub fn check(&self, stage: Stage, need: &Need) -> Result<(), List<Cap>> {
        self.check_at(self.in_stage(stage), need)
    }
    /// The same for code that a shader of ray tracing calls. Metal has the stages for these, but no functions that run in them.
    pub fn check_called(&self, stage: Stage, need: &Need) -> Result<(), List<Cap>> {
        let place = self.has.and(&Need::of_stage(stage));
        let on_metal = place.and(&Need::named("metal"));
        match on_metal.is_impossible() {
            true => self.check(stage, need),
            false => self.check_at(on_metal, need),
        }
    }
    fn check_at(&self, place: Need, need: &Need) -> Result<(), List<Cap>> {
        if self.rule == Rule::Any {
            return Ok(());
        }
        let need = &need.without_vendor();
        if place.is_impossible() || need.is_impossible() || place.excludes(need) {
            return Err(List::new());
        }
        if self.rule == Rule::Open || need.is_empty() || place.covers_some(need) {
            return Ok(());
        }
        Err(place.missing(need))
    }
    /// Whether something in the code is what keeps it from running.
    pub fn is_lacking(&self, stage: Stage, need: &Need, missing: &[Cap]) -> bool {
        match missing {
            [] => self.in_stage(stage).excludes(need),
            _ => missing.iter().any(|&c| need.mentions(c)),
        }
    }
}
