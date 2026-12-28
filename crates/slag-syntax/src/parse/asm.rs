//! `spirv_asm { ... }`.

use super::{Kind, Parser, Place};
use crate::asm::*;
use crate::ast::*;
use slag_base::List;

/// What an instruction begins with, for somebody who has written something else.
const START: &str = "a SPIR-V instruction, such as `OpIAdd`";

impl Parser<'_, '_> {
    pub(super) fn spirv_asm(&mut self) -> ExprId {
        let start = self.place.at;
        self.advance();
        let mut assume_valid = false;
        if self.kind == Kind::LBracket {
            let open = self.place.at;
            self.advance();
            assume_valid = self.cx.names.get(self.name()) == "__assumeValidResourceOperands";
            if !assume_valid {
                self.unexpected(20004, "`__assumeValidResourceOperands`");
            }
            self.advance();
            self.close(open);
        }
        if self.kind != Kind::LBrace {
            self.unexpected(20001, "`{` with SPIR-V instructions");
            return self.error_expr();
        }
        let open = self.place;
        // The braces are matched first, so that nothing inside can lead out of the block.
        let Some(tokens) = self.braces() else {
            return self.error_expr();
        };
        let after = self.place;
        let close = tokens.end as usize - 1;
        self.go_to(open);
        self.advance();
        let args = self.args.len();
        let mut insts = List::new();
        self.inside_brackets(|p| {
            while p.place.at < close && p.stopped.is_none() {
                insts.extend(p.asm_instruction());
                p.go_to_semicolon(close);
                if p.place.at < close {
                    p.expect(Kind::Semi);
                }
            }
        });
        let insts = self.ast.asm.insts.extend(insts);
        let block = self.ast.asm.blocks.push(AsmBlock {
            insts,
            assume_valid,
        });
        let args = self.take_args(args);
        if self.stopped.is_none() {
            self.go_to(after);
        }
        self.add_from(start, Expr::SpirvAsm { block, args })
    }

    /// Goes on after an error in an instruction, if there was one.
    fn go_to_semicolon(&mut self, close: usize) {
        if self.trying > 0 || self.halted.is_some() {
            return;
        }
        let Some(error) = self.stopped.take() else {
            return;
        };
        let rest = error.at.min(close)..close;
        let semicolon = rest.clone().find(|&at| self.tokens[at].kind == Kind::Semi);
        self.go_to(Place {
            at: semicolon.unwrap_or(rest.end),
            half: false,
        });
    }

    fn asm_instruction(&mut self) -> Option<AsmInst> {
        let first = self.asm_operand(START)?;
        let mut i = AsmInst {
            result: None,
            ty: None,
            opcode: first,
            operands: Default::default(),
            is_broken: false,
        };
        if self.eat(Kind::Colon) {
            i.ty = Some(self.asm_operand("the type of the result, such as `$$float4`")?);
            if self.kind != Kind::Assign {
                self.unexpected(20001, "`=`");
                return None;
            }
        }
        if self.eat(Kind::Assign) {
            i.result = Some(first);
            i.opcode = self.asm_operand(START)?;
        }
        let mut operands = List::new();
        let mut is_joined = false;
        while is_joined || !matches!(self.kind, Kind::Semi | Kind::RBrace | Kind::End) {
            let Some(mut o) = self.asm_operand("an operand of a SPIR-V instruction") else {
                break;
            };
            o.is_joined = is_joined;
            operands.push(o);
            is_joined = self.eat(Kind::Pipe);
        }
        i.is_broken = self.stopped.is_some();
        i.operands = self.ast.asm.operands.extend(operands);
        Some(i)
    }

    /// `what` names it for somebody who has written something else.
    fn asm_operand(&mut self, what: &str) -> Option<AsmOperand> {
        use AsmOperandKind as K;
        let start = self.place.at;
        let kind = match self.kind {
            Kind::Int => {
                let e = self.atom();
                match self.ast.exprs[e] {
                    Expr::Int(n, ..) => K::Int(n),
                    // The number is wrong in itself, and that has been reported.
                    _ => K::Int(0),
                }
            }
            Kind::Str => {
                let e = self.atom();
                match self.ast.exprs[e] {
                    Expr::Str(s) => K::Str(s),
                    _ => return None,
                }
            }
            Kind::Percent if matches!(self.next_kind(1), Kind::Int | Kind::Ident) => {
                self.advance();
                let name = self.name();
                self.advance();
                K::Id(name)
            }
            Kind::Amp => {
                self.advance();
                K::Address(self.asm_expression(Self::asm_value))
            }
            Kind::Dollar => {
                self.advance();
                K::Value(self.asm_expression(Self::asm_value))
            }
            Kind::DollarDollar => {
                self.advance();
                K::Type(self.asm_expression(Self::ty))
            }
            Kind::Bang => {
                self.advance();
                K::Immediate(self.asm_expression(Self::atom))
            }
            Kind::Ident => self.asm_word(),
            _ => {
                self.unexpected(20003, what);
                return None;
            }
        };
        if self.stopped.is_some() {
            return None;
        }
        let span = match kind {
            K::Type(e) => self.span_of(e),
            K::Id(_) => self.tokens[start + 1].span(),
            K::BuiltIn { .. } => self.tokens[start + 2].span(),
            _ => self.span_from(start),
        };
        Some(AsmOperand {
            kind,
            span,
            first: self.tokens[start].span(),
            is_joined: false,
        })
    }

    fn asm_word(&mut self) -> AsmOperandKind {
        use AsmOperandKind as K;
        let name = self.name();
        let word = self.cx.names.get(name);
        let location = match word {
            "__rayPayloadFromLocation" => Some(AsmLocation::Payload),
            "__rayAttributeFromLocation" => Some(AsmLocation::Attribute),
            "__rayCallableFromLocation" => Some(AsmLocation::Callable),
            _ => None,
        };
        let in_parentheses: Option<fn(ExprId) -> K> = match word {
            "__sampledType" => Some(K::SampledType),
            "__imageType" => Some(K::ImageType),
            "__sampledImageType" => Some(K::SampledImageType),
            "__convertTexel" => Some(K::ConvertTexel),
            _ => None,
        };
        let plain = match word {
            "result" => K::Result,
            "__truncate" => K::Truncate,
            "__entryPoint" => K::EntryPoint,
            "glsl450" => K::Glsl450,
            "debugPrintf" => K::DebugPrintf,
            _ => K::Word(name),
        };
        let is_type = word == "__sampledType";
        let is_built_in = word == "builtin";
        self.advance();
        if is_built_in {
            let open = self.place.at;
            self.expect(Kind::LParen);
            let name = self.name();
            self.expect_name("the name of a built-in variable");
            self.expect(Kind::Colon);
            self.eat(Kind::DollarDollar);
            let ty = self.asm_expression(Self::ty);
            self.close(open);
            return K::BuiltIn { name, ty };
        }
        if location.is_none() && in_parentheses.is_none() {
            return plain;
        }
        let open = self.place.at;
        self.expect(Kind::LParen);
        let e = match (is_type, location) {
            (true, _) => self.asm_expression(Self::ty),
            (_, Some(_)) => self.asm_expression(Self::atom),
            _ => self.asm_expression(Self::expression),
        };
        self.close(open);
        match (location, in_parentheses) {
            (Some(l), _) => K::Location(l, e),
            (_, Some(kind)) => kind(e),
            _ => plain,
        }
    }

    /// What stands behind `$` or `&`.
    ///
    /// After `$(x)` comes the next operand, which elsewhere would make `x` the type of a cast.
    fn asm_value(&mut self) -> ExprId {
        if self.kind != Kind::LParen || self.hint() {
            return self.postfix_expression();
        }
        let start = self.place.at;
        self.advance();
        let inside = self.inside_brackets(Self::expression_or_type);
        self.close(start);
        let named = match self.ast.exprs[inside] {
            Expr::Generic { base, .. } => base,
            _ => inside,
        };
        let is_type = matches!(
            self.ast.exprs[inside],
            Expr::PtrType(_) | Expr::ModType { .. }
        ) || self.class_of_path(named).is_some_and(|c| c.is_type);
        let e = match is_type {
            true => self.cast(start, inside),
            false => self.add_from(start, Expr::Paren(inside)),
        };
        self.postfix(start, e, true)
    }

    /// Reads an expression of the program inside of the block, and makes it a part of the expression that the block is.
    fn asm_expression(&mut self, read: impl FnOnce(&mut Self) -> ExprId) -> ExprId {
        let e = read(self);
        self.args.push(e);
        e
    }
}
