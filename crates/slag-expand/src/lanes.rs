//! Vectors and matrices that no target has: with too many components, or with components that are no numbers.

use crate::Expansion;
use slag_base::{Diag, Span, Text, text};
use slag_ir::*;
use slag_sema::{Res, World};

/// The most components of a vector, and the most rows and columns of a matrix.
const MOST: i64 = 4;

fn is_known(count: i64) -> bool {
    (1..=MOST).contains(&count)
}

impl Expansion {
    /// Reports a vector or a matrix whose elements are of the type `elem`.
    pub(crate) fn refuse_elements(&mut self, w: &mut World, t: TermId, elem: TermId) -> Res<()> {
        let what = text!(
            "a vector or matrix cannot have elements of type '{}'",
            w.show(elem)
        );
        let at = self.declared_as(w, t)?;
        w.diags.push(
            Diag::error(38203, at, what).help("use an array, or a matrix for a vector of vectors"),
        );
        Ok(())
    }
    /// Whether a vector has a number of components that targets have. Any other is reported.
    ///
    /// One without components takes no space, and Slang leaves it out of the code, so it is not called wrong.
    pub(crate) fn check_width(&mut self, w: &mut World, t: TermId, n: i64) -> Res<bool> {
        if is_known(n) {
            return Ok(true);
        }
        let shown = w.show(t);
        if n == 0 {
            self.unsupported(w, text!("'{shown}' and other types without components"));
            return Ok(false);
        }
        let what = text!("a vector has 1 to {MOST} components, but '{shown}' has {n}");
        self.refuse_count(w, t, what)?;
        Ok(false)
    }
    /// The same for the rows and columns of a matrix.
    pub(crate) fn check_sides(&mut self, w: &mut World, t: TermId, sides: [i64; 2]) -> Res<bool> {
        let is_fine = sides.into_iter().all(is_known);
        if sides.contains(&0) {
            let shown = w.show(t);
            self.unsupported(w, text!("'{shown}' and other types without components"));
        } else if !is_fine {
            let [rows, cols] = sides;
            let shown = w.show(t);
            let what = text!(
                "a matrix has 1 to {MOST} rows and columns, but '{shown}' has {rows} rows and {cols} columns"
            );
            self.refuse_count(w, t, what)?;
        }
        Ok(is_fine)
    }
    fn refuse_count(&mut self, w: &mut World, t: TermId, what: Text) -> Res<()> {
        let at = self.declared_as(w, t)?;
        w.diags
            .push(Diag::error(38206, at, what).help("use an array for more values"));
        Ok(())
    }
    /// Whether a type has sizes that have been reported, so that nothing else about them matters.
    pub(crate) fn has_wrong_size(w: &World, t: TermId) -> bool {
        let is_wrong = |n| w.terms.as_int(n).is_some_and(|n| !is_known(n));
        match (w.as_vector(t), w.as_matrix(t)) {
            (Some((_, n)), _) => is_wrong(n),
            (_, Some(m)) => is_wrong(m[1]) || is_wrong(m[2]),
            _ => false,
        }
    }
    /// The first parameter or variable of the present function that is declared with a type.
    ///
    /// The type is looked at when the first value of it appears, which is often a part of the initial value.
    fn declared_as(&mut self, w: &mut World, t: TermId) -> Res<Span> {
        let owner = self.owner.map(|o| w.terms.get(o));
        let Some(Term::Ref { sym, args }) = owner.filter(|_| self.is_in_function(w)) else {
            return Ok(self.at);
        };
        let sig = w.sig(sym)?;
        for p in w.sig_table[sig].params.clone() {
            if w.fill(p.ty, args)? == t {
                return Ok(p.span);
            }
        }
        // The body has no variables any more that never change, so the source has to be asked again. What is wrong in it has been said.
        let before = w.diags.len();
        let checked = w.check_body(sym);
        w.diags.truncate(before);
        let tree = checked?.unwrap_or_default().tree;
        for (_, l) in tree.locals.iter() {
            if w.fill(l.ty, args)? == t {
                return Ok(l.span);
            }
        }
        Ok(self.at)
    }
    fn is_in_function(&self, w: &World) -> bool {
        let owner = self.owner.map(|o| w.terms.get(o));
        matches!(owner, Some(Term::Ref { sym, .. }) if w.kind(sym).is_callable())
    }
}
