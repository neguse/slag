//! The values that specialization constants have when the host sets none.
//!
//! A pipeline does not exist yet when it needs them, so no code runs that could compute them.
//! They are found here by following the function that computes the initial value.
//! What depends on other specialization constants stays a calculation, which some targets can take.

use crate::Expansion;
use slag_base::{Diag, List, Map, Set, text};
use slag_ir::*;
use slag_sema::{Res, World};

/// The most default values of which each needs the next one.
const MAX_CHAIN: u32 = 64;

impl Expansion {
    /// The value that a specialization constant has unless the host sets it. It is undefined when it cannot be found without running code.
    pub(crate) fn default_value(&mut self, w: &mut World, g: GlobalId, f: FuncId) -> Res<ConstId> {
        if let Some(c) = self.returned_by(w, f)? {
            return Ok(c);
        }
        let ty = self.module.globals[g].ty;
        Ok(self.module.consts.add(Const::Undef(ty)))
    }
    /// The initial value of a `static` variable, if it is known before the program runs. `f` computes it.
    pub(crate) fn first_value(&mut self, w: &mut World, f: FuncId) -> Res<Option<ConstId>> {
        let found = self.returned_by(w, f)?;
        // What the host sets when it makes the pipeline comes too late for the value of a variable.
        Ok(found.filter(|&c| !self.is_calculated_later(c)))
    }
    /// Whether a constant contains a calculation with specialization constants.
    fn is_calculated_later(&self, c: ConstId) -> bool {
        let mut open = List::from([c]);
        let mut seen = Set::new();
        while let Some(c) = open.pop() {
            if !seen.insert(c) {
                continue;
            }
            match self.module.consts.get(c) {
                Const::Calc { .. } => return true,
                Const::Composite(_, parts) => open.extend(parts.iter().copied()),
                _ => {}
            }
        }
        false
    }
    /// Reports the default values that nobody can calculate, if an entry point needs them.
    pub(crate) fn check_defaults(&mut self, w: &mut World) {
        let circles = self.report_circles(w);
        let mut used: Set<GlobalId> = Set::new();
        let mut open: List<GlobalId> = List::new();
        for f in self.module.roots() {
            open.extend(self.reached_globals(f).iter().copied());
        }
        for (_, e) in self.module.entries.iter() {
            open.extend(e.threads.iter().filter_map(|t| match t {
                Count::Constant(g, _) => Some(*g),
                Count::Known(_) => None,
            }));
        }
        while let Some(g) = open.pop() {
            if used.insert(g)
                && let Some(c) = self.module.globals[g].init
            {
                let mut inside = Set::new();
                self.globals_in(c, &mut |g| _ = inside.insert(g));
                open.extend(inside.iter().copied());
            }
        }
        for (g, global) in self.module.globals.iter() {
            let is_unknown = |c| matches!(self.module.consts.get(c), Const::Undef(_));
            if matches!(global.kind, GlobalKind::Specialization(_))
                && global.init.is_some_and(is_unknown)
                && used.contains(&g)
                && !circles.contains(&g)
            {
                let name = w.name(global.name);
                let what = text!(
                    "the default value of '{name}' cannot be calculated before the shader runs"
                );
                let d = Diag::error(57008, global.span, what);
                w.diags.push(d.help(
                    "write the number, or use only operators, conversions and other constants",
                ));
            }
        }
    }
    /// Reports default values that need themselves, and takes these values away. Gives the constants to which they belong.
    fn report_circles(&mut self, w: &mut World) -> Set<GlobalId> {
        let mut out = Set::new();
        // What each value needs, and how many others it needs one after the other.
        let mut needs: List<(GlobalId, Set<GlobalId>)> = List::new();
        let mut chains: Map<GlobalId, u32> = Map::new();
        for (g, global) in self.module.globals.iter() {
            if let (GlobalKind::Specialization(_), Some(c)) = (global.kind, global.init) {
                let mut found = Set::new();
                self.globals_in(c, &mut |g| _ = found.insert(g));
                needs.push((g, found));
                chains.insert(g, 0);
            }
        }
        for _ in 0..=MAX_CHAIN {
            let mut changed = false;
            for (g, found) in &needs {
                let lengths = found.iter().filter_map(|n| chains.get(n));
                let longest = lengths.map(|n| n + 1).max().unwrap_or(0);
                changed |= chains.insert(*g, longest) != Some(longest);
            }
            if !changed {
                return out;
            }
        }
        for (g, _) in needs {
            if chains.get(&g).is_none_or(|n| *n <= MAX_CHAIN) {
                continue;
            }
            let global = &mut self.module.globals[g];
            let name = w.name(global.name);
            let d = Diag::error(
                57008,
                global.span,
                text!(
                    "the default value of '{name}' needs itself, or more than {MAX_CHAIN} other constants one after the other"
                ),
            );
            w.diags
                .push(d.help("give one of these constants a number as its default value"));
            global.init = Some(self.module.consts.add(Const::Undef(global.ty)));
            out.insert(g);
        }
        out
    }
}
