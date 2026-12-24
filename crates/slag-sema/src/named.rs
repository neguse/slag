//! Operators that are called like functions, as in `operator+(a, b)`.

use crate::check::Fx;
use crate::tree::*;
use crate::world::Res;
use slag_base::Span;
use slag_syntax::{BinaryOp, Expr, ExprId, UnaryOp};

const BINARY: [BinaryOp; 18] = [
    BinaryOp::Add,
    BinaryOp::Sub,
    BinaryOp::Mul,
    BinaryOp::Div,
    BinaryOp::Rem,
    BinaryOp::Shl,
    BinaryOp::Shr,
    BinaryOp::BitAnd,
    BinaryOp::BitOr,
    BinaryOp::BitXor,
    BinaryOp::Lt,
    BinaryOp::Le,
    BinaryOp::Gt,
    BinaryOp::Ge,
    BinaryOp::Eq,
    BinaryOp::Ne,
    BinaryOp::And,
    BinaryOp::Or,
];
const UNARY: [UnaryOp; 4] = [UnaryOp::Plus, UnaryOp::Neg, UnaryOp::Not, UnaryOp::BitNot];

impl Fx<'_> {
    /// Whether an expression is the name of an operator.
    pub(crate) fn names_operator(&self, func: ExprId) -> bool {
        match self.ast.exprs[func] {
            Expr::Name(n) => {
                let name = self.w.names.get(n);
                BINARY.iter().any(|op| op.text() == name)
                    || UNARY.iter().any(|op| op.text() == name)
            }
            _ => false,
        }
    }
    /// Calculates with numbers, for which the library has no functions with such names.
    pub(crate) fn operate_by_name(
        &mut self,
        func: ExprId,
        args: &[NodeId],
        span: Span,
    ) -> Res<Option<NodeId>> {
        let Expr::Name(name) = self.ast.exprs[func] else {
            return Ok(None);
        };
        if args.iter().any(|&n| self.is_error(n)) {
            return Ok(Some(self.error_node(span)));
        }
        if !args.iter().all(|&n| self.w.shape(self.ty(n)).is_some()) {
            return Ok(None);
        }
        let name = self.w.names.get(name);
        let (unary, binary) = (
            UNARY.iter().find(|op| op.text() == name),
            BINARY.iter().find(|op| op.text() == name),
        );
        // Messages about the operator belong to the word that stands for it here.
        let outer = core::mem::replace(&mut self.current, (span, self.ast.expr_spans[func].start));
        let n = match *args {
            [n] => unary.map(|&op| self.unary_of(op, n, span)).transpose()?,
            [l, r] => binary.map(|&op| self.binary(op, l, r, span)).transpose()?,
            _ => None,
        };
        self.current = outer;
        Ok(n)
    }
}
