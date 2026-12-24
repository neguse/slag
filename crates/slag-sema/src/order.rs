//! The order in which the constraints of a declaration are read.
//!
//! A constraint builds on the ones that are written before it: `A : IAddress<T>` needs `T.Differential == T` when the interface asks for that.
//! What a constraint reaches through a type, as in `T.Element`, may also be promised behind it.

use slag_base::{List, Name};
use slag_syntax::{Ast, Expr, ExprId};

/// What a constraint is about, and what it says about that.
/// Without the first it stands at the parameter itself.
pub(crate) type Constraint = (usize, ExprId, Option<ExprId>);

/// Puts each constraint behind the ones that promise the types through which it reaches others, and leaves the rest in the order of the program.
pub(crate) fn put_in_order(ast: &Ast, all: &mut List<Constraint>) {
    let mut subjects: List<List<Name>> = List::new();
    let mut reached: List<List<List<Name>>> = List::new();
    for &(_, right, left) in all.iter() {
        subjects.push(left.and_then(|e| path(ast, e)).unwrap_or_default());
        let mut paths = List::new();
        for e in left.into_iter().chain([right]) {
            collect_paths(ast, e, &mut paths);
        }
        reached.push(paths);
    }
    let needs = |i: usize, j: usize| {
        let subject = &subjects[j];
        let builds_on = |p: &List<Name>| p.len() > subject.len() && p.starts_with(subject);
        i != j && !subject.is_empty() && reached[i].iter().any(builds_on)
    };
    let n = all.len();
    if reached.iter().all(|r| r.is_empty()) {
        return;
    }
    let mut open: List<usize> = (0..n)
        .map(|i| (0..n).filter(|&j| needs(i, j)).count())
        .collect();
    let mut is_done: List<bool> = (0..n).map(|_| false).collect();
    let mut sorted = List::new();
    for _ in 0..n {
        // Constraints that need each other are read as they are written.
        let ready = (0..n).find(|&i| !is_done[i] && open[i] == 0);
        let Some(next) = ready.or_else(|| (0..n).find(|&i| !is_done[i])) else {
            break;
        };
        is_done[next] = true;
        sorted.push(all[next]);
        for i in 0..n {
            if needs(i, next) {
                open[i] -= 1;
            }
        }
    }
    *all = sorted;
}

/// The names in `T.A.B`, or nothing when it starts with something else than a name.
fn path(ast: &Ast, mut e: ExprId) -> Option<List<Name>> {
    let mut names = List::new();
    loop {
        match ast.exprs[e] {
            Expr::Member { base, name, .. } => {
                names.push(name);
                e = base;
            }
            Expr::Name(n) => {
                names.push(n);
                names.reverse();
                return Some(names);
            }
            _ => return None,
        }
    }
}

/// Finds all paths with more than one name inside of an expression.
fn collect_paths(ast: &Ast, e: ExprId, out: &mut List<List<Name>>) {
    let mut todo = List::from([e]);
    while let Some(e) = todo.pop() {
        if matches!(ast.exprs[e], Expr::Member { .. })
            && let Some(p) = path(ast, e)
        {
            out.push(p);
            continue;
        }
        let (parts, args) = ast.exprs[e].parts();
        todo.extend(parts.into_iter().flatten());
        todo.extend(ast.args(args).iter().copied());
    }
}
