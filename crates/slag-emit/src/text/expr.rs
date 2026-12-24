//! Expressions as text that knows how tightly it binds.

use super::memory::Stored;
use slag_base::{Text, text};
use slag_ir::{Lang, Type};

/// The operator that is outermost in an expression, from loose to tight.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Prec {
    /// A list in braces, which is allowed only where a variable is initialized.
    Braces,
    Conditional,
    Or,
    And,
    BitOr,
    BitXor,
    BitAnd,
    Equality,
    Relational,
    Shift,
    Additive,
    Multiplicative,
    Prefix,
    Postfix,
    /// A name, a literal or a call.
    Atom,
}

/// The text of a value, or of the place that a pointer points to.
#[derive(Clone, Debug)]
pub struct Expr {
    pub text: Text,
    pub prec: Prec,
    pub stored: Stored,
    /// The scalar that fills the vector, in languages where a scalar can take the place of such a vector.
    pub filled_with: Option<(Text, Prec)>,
    /// Set in Metal, which gives no address of a component, if this is one of a vector in memory.
    pub component: Option<Component>,
}

/// Where a component of a vector is.
#[derive(Clone, Debug)]
pub struct Component {
    pub vector: Text,
    /// The type of the pointer to the vector.
    pub of: Type,
    pub index: (Text, Prec),
    /// Whether the vector is only as aligned as its components, and they are read and written one by one.
    pub is_packed: bool,
}

impl Expr {
    pub fn new(text: impl Into<Text>, prec: Prec) -> Expr {
        Expr {
            text: text.into(),
            prec,
            stored: Stored::default(),
            filled_with: None,
            component: None,
        }
    }
    pub fn atom(text: impl Into<Text>) -> Expr {
        Expr::new(text, Prec::Atom)
    }
    pub fn stored(mut self, how: Stored) -> Expr {
        self.stored = how;
        self
    }
    /// What a pointer variable points to.
    pub fn deref(pointer: &Expr) -> Expr {
        Expr::new(text!("*{}", pointer.primary()), Prec::Prefix)
    }
    /// The text for a position that takes everything down to `min` without parentheses.
    pub fn at(&self, min: Prec) -> Text {
        if self.prec >= min {
            self.text.clone()
        } else {
            text!("({})", self.text)
        }
    }
    /// The text as an argument of a call.
    ///
    /// WGSL reads `f(a < b, c > d)` as a call of the template `a<b, c>`, so comparisons get parentheses there.
    pub fn arg(&self, lang: Lang) -> Text {
        self.at(if lang == Lang::Wgsl {
            Prec::Shift
        } else {
            Prec::Conditional
        })
    }
    /// The text as an operand of a postfix operator such as `.x` or `[i]`.
    pub fn primary(&self) -> Text {
        self.at(Prec::Postfix)
    }
    /// The pointer whose target this place is, when the place is written with a star.
    pub fn pointer(&self) -> Option<&str> {
        if self.prec == Prec::Prefix {
            self.text.strip_prefix('*')
        } else {
            None
        }
    }
    /// A member of the struct at this place.
    pub fn member(&self, lang: Lang, name: &str) -> Expr {
        let text = match self.pointer() {
            Some(p) if lang == Lang::Metal => text!("{p}->{name}"),
            _ => text!("{}.{name}", self.primary()),
        };
        Expr::new(text, Prec::Postfix)
    }
    pub fn index(&self, i: &str) -> Expr {
        Expr::new(text!("{}[{i}]", self.primary()), Prec::Postfix)
    }
    pub fn call(name: &str, args: &[Text]) -> Expr {
        let mut t = Text::from(name);
        t.push('(');
        for (i, a) in args.iter().enumerate() {
            if i > 0 {
                t.push_str(", ");
            }
            t.push_str(a);
        }
        t.push(')');
        Expr::atom(t)
    }
    /// Joins two operands. Operators of one level are read from left to right.
    pub fn infix(lang: Lang, op: &str, prec: Prec, a: &Expr, b: &Expr) -> Expr {
        let (mut left, mut right) = if lang == Lang::Wgsl {
            wgsl_operands(prec, a.prec)
        } else {
            (prec, tighter(prec))
        };
        // The compilers behind the languages take `a | b & c` or `a << b + c` for mistakes and warn about them.
        if (Prec::Or..=Prec::Shift).contains(&prec) {
            if a.prec != prec {
                left = left.max(Prec::Prefix);
            }
            right = right.max(Prec::Prefix);
        }
        Expr::new(text!("{} {op} {}", a.at(left), b.at(right)), prec)
    }
    /// Whether the text is only a name or a literal, so that repeating it costs nothing.
    pub fn is_word(&self) -> bool {
        self.text
            .as_bytes()
            .iter()
            .all(|&b| b.is_ascii_alphanumeric() || b == b'_' || b == b'.')
    }
}

pub fn mentions(text: &str, name: &str) -> bool {
    let word = |b: u8| b.is_ascii_alphanumeric() || b == b'_';
    let t = text.as_bytes();
    text.match_indices(name).any(|(at, _)| {
        !(at > 0 && word(t[at - 1])) && !t.get(at + name.len()).is_some_and(|&b| word(b))
    })
}

fn tighter(p: Prec) -> Prec {
    match p {
        Prec::Braces => Prec::Conditional,
        Prec::Conditional => Prec::Or,
        Prec::Or => Prec::And,
        Prec::And => Prec::BitOr,
        Prec::BitOr => Prec::BitXor,
        Prec::BitXor => Prec::BitAnd,
        Prec::BitAnd => Prec::Equality,
        Prec::Equality => Prec::Relational,
        Prec::Relational => Prec::Shift,
        Prec::Shift => Prec::Additive,
        Prec::Additive => Prec::Multiplicative,
        Prec::Multiplicative => Prec::Prefix,
        Prec::Prefix => Prec::Postfix,
        Prec::Postfix | Prec::Atom => Prec::Atom,
    }
}

/// What WGSL accepts on the left and right of an operator.
///
/// Its grammar has no order between groups such as `&&` and `||`, or `&` and `+`, and asks for parentheses instead.
fn wgsl_operands(op: Prec, left: Prec) -> (Prec, Prec) {
    match op {
        Prec::Or | Prec::And => {
            let l = if left == op { op } else { Prec::Equality };
            (l, Prec::Equality)
        }
        Prec::BitOr | Prec::BitXor | Prec::BitAnd => {
            let l = if left == op { op } else { Prec::Prefix };
            (l, Prec::Prefix)
        }
        // Equality and relational operators are one group and cannot be chained.
        // The language looks for templates before it reads expressions, so the `>` of a shift on the right would close the `<` of `a < b >> c`.
        Prec::Equality | Prec::Relational => (Prec::Shift, Prec::Additive),
        Prec::Shift => (Prec::Prefix, Prec::Prefix),
        p => (p, tighter(p)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn join(lang: Lang, op: &str, prec: Prec, a: &Expr, b: &Expr) -> Text {
        Expr::infix(lang, op, prec, a, b).text
    }

    #[test]
    fn parentheses_appear_only_where_needed() {
        let [a, b, c] = ["a", "b", "c"].map(Expr::atom);
        let sum = Expr::infix(Lang::Metal, "+", Prec::Additive, &a, &b);
        let m = Lang::Metal;
        assert_eq!(
            &*join(m, "*", Prec::Multiplicative, &sum, &c),
            "(a + b) * c"
        );
        assert_eq!(&*join(m, "-", Prec::Additive, &sum, &c), "a + b - c");
        assert_eq!(&*join(m, "-", Prec::Additive, &c, &sum), "c - (a + b)");
        assert_eq!(&*join(m, "<", Prec::Relational, &sum, &c), "(a + b) < c");
    }

    #[test]
    fn wgsl_groups_need_parentheses() {
        let [a, b, c] = ["a", "b", "c"].map(Expr::atom);
        let w = Lang::Wgsl;
        let and = Expr::infix(w, "&&", Prec::And, &a, &b);
        let sum = Expr::infix(w, "+", Prec::Additive, &a, &b);
        assert_eq!(&*join(w, "||", Prec::Or, &and, &c), "(a && b) || c");
        assert_eq!(&*join(w, "&&", Prec::And, &and, &c), "a && b && c");
        assert_eq!(&*join(w, "&&", Prec::And, &c, &and), "c && (a && b)");
        assert_eq!(&*join(w, "<<", Prec::Shift, &sum, &c), "(a + b) << c");
        assert_eq!(&*join(w, "<", Prec::Relational, &sum, &c), "(a + b) < c");
        assert_eq!(
            &*join(Lang::Metal, "||", Prec::Or, &and, &c),
            "(a && b) || c"
        );
        let shift = Expr::infix(w, ">>", Prec::Shift, &a, &b);
        assert_eq!(&*join(w, "<", Prec::Relational, &c, &shift), "c < (a >> b)");
    }

    #[test]
    fn mentioning_a_name_means_the_whole_word() {
        assert!(mentions("a_1 + i_0", "i_0"));
        assert!(!mentions("ai_0 + i_01", "i_0"));
        assert!(mentions("f(i_0)", "i_0"));
    }
}
