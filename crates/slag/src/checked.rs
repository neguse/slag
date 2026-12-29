//! What the check of a module has found, for the next program with the same module.
//!
//! Programs import the same modules again and again, and to check these takes longer than all the rest.
//! Nothing but messages comes out of it, because whatever a program uses of a module is worked out when it is used.
//! So the check can be left out where its result is known.
//!
//! No answer depends on that.
//! A result only counts for the same text, the same imports and the same options, and it is not kept when the rest of the program had a part in it.
//! Two kinds of programs are checked once more without any known results:
//!
//! - Those with mistakes. The checker reports a mistake together with what it knows at that time, and it knows less when it has left something out.
//! - Those whose modules make one type fit the same interface in different ways. The whole program decides which way counts, also for what is said about a module.

use crate::Front;
use crate::checks::{Checked, Checks};
use slag_base::digest::{Digest, Hasher};
use slag_base::{Diag, Diags, List, Map, Name, Set, Stop, Text, bytes_in};
use slag_image::Numbering;
use slag_sema::{ModuleId, Unit};
use slag_syntax::{Dialect, Options};

/// The results for the modules of one program, in bytes. They get their digests when somebody else wants them.
pub(crate) type Found = List<(ModuleId, List<u8>)>;

pub(crate) fn bytes_of(found: &Found) -> usize {
    found.bytes() + bytes_in(found.iter().map(|(_, result)| result))
}

/// How much the check has left behind that others look at, besides its messages.
#[derive(Clone, Copy, PartialEq, Eq)]
struct Traces([usize; 4]);

/// What there was before the check of a module.
#[derive(Clone, Copy)]
pub(crate) struct Before {
    pub messages: usize,
    pub texts: usize,
    traces: Traces,
}

impl Front {
    /// The digest of everything that decides what the check of a module finds, which is the same in every session. Those of the modules that it imports have to be known.
    fn basis(&self, m: ModuleId, checks: &mut Checks) -> Digest {
        let w = &self.world;
        let module = &w.modules[m];
        let mut h = Hasher::new();
        let count = |h: &mut Hasher, n: usize| h.update(&(n as u64).to_le_bytes());
        h.update(&[
            w.ignores_needs.into(),
            w.evaluates_both.into(),
            w.packing as u8,
            self.reading.shows_variables.into(),
        ]);
        h.field(w.names.get(module.name).as_bytes());
        let files = self.loaded.files_of(m);
        count(&mut h, files.len());
        for (f, unit) in files.iter().zip(self.units_of(m)) {
            h.update(&bits_of(&unit.options));
            let inputs = self.loaded.inputs_of(*f);
            // What each line with an `#include` led to is a part of the text.
            let all = core::iter::once(*f).chain(inputs.includes.iter().map(|i| i.1));
            count(&mut h, 1 + inputs.includes.len());
            let mut first = Map::new();
            for (i, file) in all.enumerate() {
                let source = w.sources.get(file);
                let change = self.loaded.change_of(&source.path);
                h.update(&checks.digest_of(&source.path, change, &source.text).0);
                // A file with `#pragma once` is left out the second time, and another one with the same text is not.
                let same = self.loaded.identity_of(file);
                count(&mut h, *first.get_or_insert_with(same, || i));
                if inputs.knows_paths {
                    h.field(source.path.as_bytes());
                }
            }
            let defined = inputs.defined.iter();
            let defined = defined.map(|(name, value)| (w.names.get(*name), value.as_str()));
            let mut defined: List<(&str, &str)> = defined.collect();
            // They are in the order in which the host names its macros, which means nothing.
            defined.sort_unstable();
            count(&mut h, defined.len());
            for (name, value) in defined {
                h.field(name.as_bytes());
                h.field(value.as_bytes());
            }
        }
        count(&mut h, module.imports.len());
        for i in &module.imports {
            h.update(&[module.exports.contains(i).into()]);
            match self.bases.get(i) {
                Some(basis) => h.field(&basis.0),
                None => h.field(w.names.get(w.modules[*i].name).as_bytes()),
            }
        }
        h.finish()
    }
    /// Finds the digests of all modules. In the order of the checks, a module comes after those that it imports.
    fn find_bases(&mut self, checks: &mut Checks) {
        while let Some(&m) = self.loaded.order.get(self.bases.len()) {
            let basis = self.basis(m, checks);
            self.bases.insert(m, basis);
        }
    }
    /// The files of a module as they were read.
    fn units_of(&self, m: ModuleId) -> impl Iterator<Item = &Unit> {
        // The declarations in bodies have units of their own, which come later.
        let all = self.world.units.iter().map(|(_, u)| u);
        all.filter(move |u| u.module == m)
            .take(self.loaded.files_of(m).len())
    }
    /// The places of a module, as every session can find them again.
    fn numbering(&self, m: ModuleId) -> Numbering {
        let (sources, mut n) = (&self.world.sources, Numbering::default());
        for f in self.loaded.files_of(m) {
            n.add(sources, *f);
            for i in &self.loaded.inputs_of(*f).includes {
                n.add(sources, i.1);
            }
        }
        for u in self.units_of(m) {
            n.add_all(sources, u.tokens.iter().map(|(_, t)| t.loc));
        }
        n
    }
    fn traces(&self) -> Traces {
        let w = &self.world;
        Traces([
            self.bodies.told_others(),
            w.given_by_ref.len(),
            w.never_set.len(),
            w.told_disputed(),
        ])
    }
    /// Whether modules that a module does not import can give derivatives to its functions. Those up to `last` count.
    fn is_offered_others(&self, m: ModuleId, last: ModuleId) -> bool {
        let offering = self.world.offering();
        let mut strangers = offering.iter().filter(|o| **o <= last).peekable();
        if strangers.peek().is_none() {
            return false;
        }
        let own = self.world.modules_behind(&[m]);
        strangers.any(|o| !own.contains(o))
    }
    pub(crate) fn before(&self) -> Before {
        Before {
            messages: self.messages.len(),
            texts: self.texts.len(),
            traces: self.traces(),
        }
    }
    /// Takes over the result of the check of a module, if it is known.
    pub(crate) fn recall(&mut self, m: ModuleId, checks: &mut Checks) -> bool {
        // To read all texts for their digests would be in vain.
        if !self.trusts || checks.is_empty() {
            return false;
        }
        self.find_bases(checks);
        // What a function of the module needs would be looked for when all modules are known, so later ones count as well.
        let last = self.world.modules.next_id();
        if self.is_offered_others(m, last) {
            return false;
        }
        let Some(c) = checks.find(&self.bases[&m]) else {
            return false;
        };
        if !c.messages.is_empty() {
            let (n, sources) = (self.numbering(m), &self.world.sources);
            let back = c.messages.iter().map(|d| n.message_back(sources, d));
            let Some(back) = back.collect::<Option<List<Diag>>>() else {
                return false;
            };
            back.into_iter().for_each(|d| self.messages.push(d));
        }
        let texts = c.texts.iter().map(|t| self.world.names.add(t));
        self.texts.extend(texts);
        self.world.left_out.insert(m);
        true
    }
    /// Leaves out the messages that a module had when it was checked.
    ///
    /// They come up again when somebody uses the part that they are about.
    pub(crate) fn without_known(&self, found: Diags) -> Diags {
        if self.world.left_out.is_empty() || found.is_empty() {
            return found;
        }
        let known: Set<&Diag> = self.messages.iter().collect();
        let mut out = Diags::new();
        for d in found.iter().filter(|d| !known.contains(d)) {
            out.push(d.clone());
        }
        out
    }
    /// Notes what the check of a module has found, if nothing else has a part in it.
    pub(crate) fn note(&mut self, m: ModuleId, before: &Before) {
        if self.traces() != before.traces || self.is_offered_others(m, m) {
            return;
        }
        let mut messages = Diags::new();
        let mut n = None;
        for d in self.messages.iter().skip(before.messages) {
            let n = n.get_or_insert_with(|| self.numbering(m));
            match n.own_message(&self.world.sources, d) {
                Some(d) => messages.push(d),
                None => return,
            }
        }
        if messages.has_errors() {
            return;
        }
        let texts = self.texts[before.texts..].iter();
        let texts = texts.map(|&t: &Name| Text::from(self.world.names.get(t)));
        let texts = texts.collect();
        let result = Checked { messages, texts }.write();
        self.found.push((m, result));
    }
    /// Looks at the whole program, once all of its modules are checked.
    pub(crate) fn look_for_rivals(&mut self) -> Result<(), Stop> {
        let has_rivals = self.world.run(|w| w.has_rivals())?;
        self.has_rivals = Some(has_rivals);
        Ok(())
    }
    /// Gives away what was found in the modules of a program without mistakes, unless one of them can decide what another one means.
    ///
    /// The digests take time, and a session that is only used for one program never gets here.
    pub(crate) fn hand_over(&mut self, checks: &mut Checks) {
        if self.has_rivals != Some(false) {
            return;
        }
        self.find_bases(checks);
        for (m, result) in core::mem::take(&mut self.found) {
            checks.insert(self.bases[&m], result);
        }
    }
}

fn bits_of(o: &Options) -> [u8; 15] {
    let Options {
        version,
        glsl,
        hlsl,
        library,
        experimental,
        dialect,
    } = *o;
    let Dialect {
        mutable_parameters,
        unscoped_enums,
        mutating_methods,
        annotations,
        free_dyn,
        named_blocks,
        zeroed_variables,
    } = dialect;
    let words = [
        glsl,
        hlsl,
        library,
        experimental,
        mutable_parameters,
        unscoped_enums,
        mutating_methods,
        annotations,
        free_dyn,
        named_blocks,
        zeroed_variables,
    ];
    let mut out = [0; 15];
    out[..4].copy_from_slice(&version.to_le_bytes());
    for (o, w) in out[4..].iter_mut().zip(words) {
        *o = w.into();
    }
    out
}
