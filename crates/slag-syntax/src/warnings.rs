//! What `#pragma warning` says about each warning.

use slag_base::{Code, Diag, Diags, List, Loc, Map, Set, Severity, Sources, Span, bytes_in, text};

/// The effects of `#pragma warning` in one translation unit.
///
/// Later stages know nothing of it. They report every warning, and [`Warnings::filter`] takes out the ones that the source has turned off.
#[derive(Clone, Default, Debug)]
pub struct Warnings {
    /// Pieces of files in the order in which they were read.
    /// Positions do not give this order, because an included file is read in the middle of another one.
    pieces: List<Piece>,
    changes: Map<Code, List<Change>>,
    pushed: List<(u32, Span)>,
}

impl Warnings {
    pub fn bytes(&self) -> usize {
        let Warnings {
            pieces,
            changes,
            pushed,
        } = self;
        let changes = changes.bytes() + bytes_in(changes.values());
        pieces.bytes() + changes + pushed.bytes()
    }
}

#[derive(Clone, Copy, Debug)]
struct Piece {
    start: Loc,
    /// How many bytes had been read when this piece began.
    time: u32,
}

#[derive(Clone, Copy, Debug)]
struct Change {
    time: u32,
    effect: Effect,
    span: Span,
    /// This change belongs to a `suppress`, which nothing else may interrupt.
    suppress: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Effect {
    Default,
    Disable,
    Error,
    /// Shows a warning one time. The number tells apart the directives that asked for it.
    Once(u32),
}

impl Warnings {
    /// What a file starts with that the same module reads after this one: the state at its end.
    fn at_the_end(&self) -> Warnings {
        let mut next = Warnings::default();
        for (&code, changes) in self.changes.iter() {
            if let Some(&c) = changes.last()
                && c.effect != Effect::Default
            {
                let start = Change {
                    time: 0,
                    suppress: false,
                    ..c
                };
                next.changes.insert(code, List::from([start]));
            }
        }
        next
    }
    /// The state for a file that a module reads after `before`, and for its first file.
    pub(crate) fn following(before: Option<&Warnings>) -> Warnings {
        before.map_or_else(Warnings::default, Warnings::at_the_end)
    }
    /// Applies the directives to warnings, which have to be in the order in which they will be shown.
    pub fn filter(&self, diags: Diags, sources: &Sources) -> Diags {
        if self.changes.is_empty() {
            return diags;
        }
        let mut shown = Set::new();
        let mut out = Diags::new();
        for d in diags.iter() {
            let mut d = d.clone();
            if d.severity == Severity::Warning {
                let start = sources.visible(d.span()).start;
                match self.effect(d.code, start, sources) {
                    Effect::Default => {}
                    Effect::Disable => continue,
                    Effect::Error => d.severity = Severity::Error,
                    Effect::Once(which) => {
                        if !shown.insert((d.code, which)) {
                            continue;
                        }
                    }
                }
            }
            out.push(d);
        }
        out
    }
    fn effect(&self, code: Code, loc: Loc, sources: &Sources) -> Effect {
        match (self.changes.get(&code), self.time(loc, sources)) {
            (Some(changes), Some(time)) => effect_at(changes, time),
            _ => Effect::Default,
        }
    }
    fn time(&self, loc: Loc, sources: &Sources) -> Option<u32> {
        let source = sources.find(loc)?;
        let start = sources.start_of(source);
        let piece = self
            .pieces
            .iter()
            .filter(|p| p.start >= start && p.start <= loc)
            .max_by_key(|p| p.start)?;
        Some(piece.time + (loc.0 - piece.start.0))
    }

    /// Reading goes on at `to` after it has reached `from`, at the start or the end of an included file.
    pub(crate) fn jump(&mut self, from: Loc, to: Loc) {
        let time = self.now(from);
        self.pieces.push(Piece { start: to, time });
    }
    /// The time of a position in the piece that is being read.
    fn now(&self, loc: Loc) -> u32 {
        self.pieces
            .last()
            .map_or(0, |p| p.time + loc.0.saturating_sub(p.start.0))
    }
    /// `end` is where a `suppress` ends.
    pub(crate) fn change(
        &mut self,
        number: u32,
        effect: Effect,
        span: Span,
        end: Option<Loc>,
        diags: &mut Diags,
    ) {
        let time = self.now(span.start);
        let until = end.map(|e| self.now(e));
        let changes = self
            .changes
            .get_or_insert_with(Code::upstream(number), List::new);
        let before = changes.last().map_or(Effect::Default, |c| c.effect);
        let suppress = until.is_some();
        if !add(changes, time, effect, span, suppress, diags) {
            return;
        }
        if let Some(time) = until {
            add(changes, time, before, span, suppress, diags);
        }
    }
    pub(crate) fn push(&mut self, span: Span) {
        self.pushed.push((self.now(span.start), span));
    }
    pub(crate) fn pop(&mut self, span: Span, diags: &mut Diags) {
        let Some((pushed, _)) = self.pushed.pop() else {
            let d = Diag::warning(
                15611,
                span,
                "`pop` without a `#pragma warning(push)` before it",
            )
            .help("remove the `pop`, or add `#pragma warning(push)` before the changes it should undo");
            return diags.push(d);
        };
        let time = self.now(span.start);
        for changes in self.changes.values_mut() {
            let effect = effect_at(changes, pushed);
            add(changes, time, effect, span, false, diags);
        }
    }
    /// Reports every `push` that is still open at the end.
    pub(crate) fn finish(&mut self, diags: &mut Diags) {
        for (_, span) in core::mem::take(&mut self.pushed) {
            diags.push(
                Diag::warning(
                    15612,
                    span,
                    "`push` without a `#pragma warning(pop)` after it",
                )
                .help("add `#pragma warning(pop)` where the old state should come back"),
            );
        }
    }
}

fn effect_at(changes: &[Change], time: u32) -> Effect {
    let i = changes.partition_point(|c| c.time <= time);
    i.checked_sub(1)
        .map_or(Effect::Default, |i| changes[i].effect)
}

fn add(
    changes: &mut List<Change>,
    time: u32,
    effect: Effect,
    span: Span,
    suppress: bool,
    diags: &mut Diags,
) -> bool {
    if let Some(last) = changes.last() {
        if time <= last.time && last.suppress {
            diags.push(
                Diag::warning(
                    15615,
                    span,
                    "this `#pragma warning` is inside the line that a `suppress` is about",
                )
                .here("this has no effect")
                .note_code(15616, last.span, text!("the `suppress` is here")),
            );
            return false;
        }
        if last.effect == effect && !suppress {
            return true;
        }
    }
    changes.push(Change {
        time,
        effect,
        span,
        suppress,
    });
    true
}
