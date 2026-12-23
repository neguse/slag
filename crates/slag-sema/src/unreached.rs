//! Finds statements that follow a jump, which never run.
//!
//! Only what directly follows a `return`, `break`, `continue` or `throw` counts.
//! Where both sides of an `if` end the function, upstream goes on behind it without a word.

use crate::world::World;
use slag_base::{Diag, List, Loc, Range, Span};
use slag_syntax::{Ast, DeclId, DeclKind, Expr, ItemId, Stmt, StmtId};

/// A statement that never runs.
#[derive(Clone, Copy, Debug)]
pub struct Unreached {
    /// Where its first token starts.
    pub at: Loc,
    /// The statement that jumps away before it. `None` when it stands before the first `case` of a `switch`.
    pub after: Option<Span>,
}

/// What a statement does with the ones that follow it.
#[derive(Clone, Copy)]
enum Before {
    /// They run.
    Goes,
    /// They do not run, because this statement jumps away.
    Leaves(Span),
    /// They stand before the first `case`.
    NoCase,
}

impl Unreached {
    pub fn message(self, w: &World) -> Diag {
        let d = Diag::warning(41000, w.sources.token(self.at), "this never runs");
        match self.after {
            Some(jump) => d
                .label(jump, "nothing after this is reached")
                .help("remove what follows the jump, or move it in front of it"),
            None => d
                .here("no 'case' stands before it")
                .help("move it into a 'case', or in front of the 'switch'"),
        }
    }
}

/// The statements of a body that never run, in the order of the source.
///
/// Of several in a row only the first one is reported.
pub(crate) fn unreached(ast: &Ast, root: StmtId) -> List<Unreached> {
    let mut search = Search {
        ast,
        rest: List::new(),
        waiting: List::from([(Body::One(root), Before::Goes)]),
        found: List::new(),
    };
    for e in ast.exprs.as_slice() {
        if let Expr::Lambda { body, .. } = *e {
            search.start(body);
        }
    }
    while let Some((body, before)) = search.waiting.pop() {
        search.sequence(body, before);
    }
    let mut found = search.found;
    found.sort_by_key(|u| u.at);
    found
}

/// Statements that begin something of their own.
#[derive(Clone, Copy)]
enum Body {
    /// As the body of a loop.
    One(StmtId),
    Case(Range<ItemId>),
}

struct Search<'a> {
    ast: &'a Ast,
    /// What is left of the statements that are being read, the next one last.
    rest: List<StmtId>,
    waiting: List<(Body, Before)>,
    found: List<Unreached>,
}

impl Search<'_> {
    fn start(&mut self, s: StmtId) {
        self.waiting.push((Body::One(s), Before::Goes));
    }
    fn sequence(&mut self, body: Body, before: Before) {
        let mut before = before;
        match body {
            Body::One(s) => self.rest.push(s),
            Body::Case(items) => self
                .rest
                .extend(self.ast.items(items).iter().rev().copied()),
        }
        while let Some(s) = self.rest.pop() {
            let start = self.ast.stmt_spans[s].start;
            let mut at = Some(start);
            let mut after = Before::Goes;
            match self.ast.stmts[s] {
                Stmt::Error | Stmt::Empty => continue,
                // Its statements continue those around it.
                Stmt::Block(items) => {
                    self.rest
                        .extend(self.ast.items(items).iter().rev().copied());
                    continue;
                }
                Stmt::Attributed { body, .. } | Stmt::Label { body, .. } => {
                    self.rest.push(body);
                    continue;
                }
                Stmt::Decl(decls) => {
                    at = self.first_token(self.ast.members(decls), start);
                }
                Stmt::If { yes, no, .. } => {
                    self.start(yes);
                    no.into_iter().for_each(|s| self.start(s));
                }
                Stmt::Switch { cases, .. }
                | Stmt::TargetSwitch(cases)
                | Stmt::StageSwitch(cases) => {
                    for c in self.ast.cases.slice(cases) {
                        let has_label = c.default || !c.values.is_empty();
                        let before = match has_label {
                            true => Before::Goes,
                            false => Before::NoCase,
                        };
                        self.waiting.push((Body::Case(c.body), before));
                    }
                }
                Stmt::For { body, .. }
                | Stmt::ForIn { body, .. }
                | Stmt::While { body, .. }
                | Stmt::DoWhile { body, .. }
                | Stmt::CompileTimeFor { body, .. }
                | Stmt::Defer(body) => self.start(body),
                Stmt::Catch { body, handler, .. } => {
                    self.start(body);
                    self.start(handler);
                }
                Stmt::Break(_) | Stmt::Continue(_) | Stmt::Return(_) | Stmt::Throw(_) => {
                    after = Before::Leaves(self.ast.stmt_spans[s]);
                }
                Stmt::Expr(_)
                | Stmt::Discard
                | Stmt::GpuForeach { .. }
                | Stmt::IntrinsicAsm(_)
                | Stmt::RequireCapability(_) => {}
            }
            // Declarations of types do nothing at run time.
            let Some(at) = at else {
                continue;
            };
            let after_jump = match before {
                Before::Goes => None,
                Before::Leaves(jump) => Some(Some(jump)),
                Before::NoCase => Some(None),
            };
            self.found
                .extend(after_jump.map(|after| Unreached { at, after }));
            before = after;
        }
    }
    /// Where the first variable of a declaration begins, behind the words before its type. `None` when it only declares types.
    fn first_token(&self, decls: &[DeclId], whole: Loc) -> Option<Loc> {
        let is_type = |d: &DeclId| {
            use DeclKind::*;
            let kind = self.ast.decls[*d].kind;
            matches!(kind, Struct | Class | Interface | Enum | TypeAlias | Func)
        };
        let first = decls.iter().position(|d| !is_type(d))?;
        let decl = &self.ast.decls[decls[first]];
        if first > 0 {
            return Some(decl.name_span.start);
        }
        let Some(mut ty) = decl.ty.filter(|_| decl.kind == DeclKind::Var) else {
            return Some(whole);
        };
        while let Expr::ModType { base, .. } | Expr::Index { base, .. } = self.ast.exprs[ty] {
            ty = base;
        }
        // Behind `var` the name comes first, and the type may be missing.
        let start = self.ast.expr_spans[ty].start;
        Some(if start < decl.name_span.start {
            start
        } else {
            whole
        })
    }
}
