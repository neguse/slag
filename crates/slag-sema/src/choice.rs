//! `__target_switch` and `__stage_switch`, which take one of their cases while the program is compiled.
//!
//! They become a `switch` over a constant that has a value as soon as the target and the stage are known.
//! The numbers of its cases are those of capabilities, see [`slag_ir::Calc::Target`].

use crate::check::Fx;
use crate::tree::*;
use crate::world::*;
use slag_base::{Diag, List, Name, Range, Span, Text, text};
use slag_ir::{Calc, Cap, Scalar, TermId};
use slag_syntax::{ArgId, CaseId, Expr};

impl Fx<'_> {
    pub(crate) fn choice(
        &mut self,
        cases: Range<CaseId>,
        by_stage: bool,
        span: Span,
    ) -> Res<StepId> {
        // Upstream goes on after a choice without any case, but refuses one whose cases all are for others.
        if cases.is_empty() {
            return Ok(self.nothing());
        }
        let int = TermId::scalar(Scalar::I32);
        let labels = self.labels(cases, by_stage);
        let mut caps: List<TermId> = List::new();
        let mut out: List<Case> = List::new();
        let id = self.push_jump(Name::NONE, false, true);
        for (i, c) in cases.iter().enumerate() {
            let mut values = List::new();
            let mut default = false;
            for l in labels.iter().filter(|l| l.case == i as u32) {
                let number = l.cap.map_or(Cap::DEFAULT, |c| c.0 as i64);
                let k = self.w.terms.value(int, number as u64);
                // Of two cases for the same the first one is taken, as when both fit equally well.
                if caps.contains(&k) {
                    continue;
                }
                caps.push(k);
                match l.cap {
                    Some(_) => values.push(self.constant_node(k, int, l.span)),
                    None => default = true,
                }
            }
            let body = self.scoped_items(self.ast.cases[c].body)?;
            let values = self.refs(&values);
            out.push(Case {
                values,
                default,
                body,
            });
        }
        self.jumps.pop();
        let op = if by_stage { Calc::Stage } else { Calc::Target };
        let value = self.w.terms.calc(op, int, &caps);
        let value = self.constant_node(value, int, span);
        let labels = self.t.labels.extend(labels);
        self.t.choices.push(Choice {
            id,
            by_stage,
            span,
            labels,
        });
        let cases = self.t.cases.extend(out);
        Ok(self.step(Step::Switch {
            id,
            value,
            cases,
            hint: 0,
        }))
    }
    /// `__requireCapability(...)`, which asks for something only where it is reached.
    ///
    /// It becomes a `switch` without cases, whose constant fails to have a value when the target lacks one of the names.
    pub(crate) fn demand(&mut self, names: Range<ArgId>, span: Span) -> Res<StepId> {
        let int = TermId::scalar(Scalar::I32);
        let mut caps: List<TermId> = List::new();
        for e in List::from(self.ast.args(names)) {
            let at = self.ast.expr_spans[e];
            if let Expr::Name(name) = self.ast.exprs[e]
                && let Some(cap) = self.w.capability(name, at)
            {
                caps.push(self.w.terms.value(int, cap.0 as u64));
            }
        }
        let value = self.w.terms.calc(Calc::Demand, int, &caps);
        let value = self.constant_node(value, int, span);
        let id = self.push_jump(Name::NONE, false, true);
        self.jumps.pop();
        let cases = Range::EMPTY;
        Ok(self.step(Step::Switch {
            id,
            value,
            cases,
            hint: 0,
        }))
    }
    /// What the cases name, without the names that cannot stand there.
    ///
    /// A name such as `cpp` stands for several targets and becomes a label for each.
    /// It leaves out those that another case names for itself, and those that an earlier one stands for.
    fn labels(&mut self, cases: Range<CaseId>, by_stage: bool) -> List<Label> {
        let mut written: List<Label> = List::new();
        for (i, c) in cases.iter().enumerate() {
            let c = self.ast.cases[c];
            let label = |cap, span| Label {
                cap,
                written: cap,
                span,
                case: i as u32,
            };
            for e in List::from(self.ast.args(c.values)) {
                let span = self.ast.expr_spans[e];
                if let Expr::Name(name) = self.ast.exprs[e]
                    && let Some(cap) = self.case_name(name, by_stage, span)
                {
                    written.push(label(Some(cap), span));
                }
            }
            if c.default {
                written.push(label(None, c.span));
            }
        }
        if by_stage {
            return written;
        }
        let mut taken: List<Option<Cap>> = written.iter().map(|l| l.cap).collect();
        let mut out = List::new();
        for l in written {
            let targets = l.cap.map(Cap::whole_targets).unwrap_or_default();
            if targets.len() < 2 {
                out.push(l);
                continue;
            }
            for t in targets.into_iter().map(Some) {
                if !taken.contains(&t) {
                    taken.push(t);
                    out.push(Label { cap: t, ..l });
                }
            }
        }
        out
    }
    /// The capability that a name stands for, for a case or for a modifier.
    pub(crate) fn case_name(&mut self, name: Name, by_stage: bool, span: Span) -> Option<Cap> {
        let written = Text::from(self.w.name(name));
        let Some(cap) = Cap::find(&written) else {
            self.report(
                Diag::error(
                    29110,
                    span,
                    text!("there is no target or capability '{written}'"),
                )
                .help("name a target such as 'spirv', 'hlsl', 'glsl', 'metal', 'wgsl' or 'cpp', or a version such as 'sm_6_0'"),
            );
            return None;
        };
        match (by_stage, cap.stage()) {
            (true, None) => {
                self.report(
                    Diag::error(31100, span, text!("'{written}' is not a stage"))
                        .help("the cases of '__stage_switch' are stages such as 'vertex', 'fragment' or 'compute'"),
                );
                None
            }
            (true, stage) => stage,
            (false, Some(_)) => {
                self.report(
                    Diag::error(
                        29115,
                        span,
                        text!(
                            "'{written}' is a stage, and '__target_switch' chooses by the target"
                        ),
                    )
                    .help("use '__stage_switch' for code that differs between stages"),
                );
                None
            }
            (false, None) => {
                let need = cap.need();
                if need.only_target().is_none() && cap.whole_targets().is_empty() {
                    self.report(
                        Diag::error(
                            36109,
                            span,
                            text!("'{written}' cannot be a case of '__target_switch', because it does not belong to one target"),
                        )
                        .here(text!("it stands for {}", need.places()))
                        .help("write a case for each target"),
                    );
                    return None;
                }
                Some(cap)
            }
        }
    }
}
