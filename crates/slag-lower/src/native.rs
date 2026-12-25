//! Functions whose declaration has code for a target instead of a body.

use crate::body::{GenericFunc, GenericParam};
use slag_base::{List, Name, Text, text};
use slag_ir::*;
use slag_sema::{Kind, Res, World};

/// A function with parameters whose body is still to be written.
pub struct Written {
    pub params: List<GenericParam>,
    pub result: TermId,
    pub b: Builder<Generic>,
}

impl Written {
    /// Ends the body. `value` is what an instruction for the text gave, which nobody takes from a function without a result.
    pub fn finish(mut self, value: Option<Val>, w: &World, s: Sym) -> GenericFunc {
        self.b.emit(Op::Return, 0, value.as_slice(), &[]);
        GenericFunc {
            params: self.params,
            result: self.result,
            body: self.b.finish(),
            span: w.syms[s].span,
        }
    }
}

/// Starts the body of a function for the text before its declaration `by`.
///
/// `None` for functions that a text cannot stand for.
pub fn written(w: &mut World, s: Sym, by: Sym) -> Res<Option<Written>> {
    if !w.can_be_text(s)? {
        return Ok(None);
    }
    let sig = w.sig(s)?;
    let sig = &w.sig_table[sig];
    let result = match w.kind(s) {
        Kind::Ctor => sig.this_type,
        _ => sig.result,
    };
    let params = w.passed_params(s)?;
    let mut types = List::new();
    for p in &params {
        types.push(match p.pass {
            Pass::In => p.ty,
            _ => w.terms.add(Term::Mode {
                pass: Pass::Ref,
                ty: p.ty,
            }),
        });
    }
    let mut b = Builder::new(&types);
    b.loc = w.syms[s].span.start;
    for (k, p) in params.iter().enumerate() {
        let v = b.param(k);
        b.name(v, p.name);
    }
    add_headers(w, by, &mut b);
    let params = params.iter().map(|p| GenericParam {
        name: p.name,
        loc: p.span.start,
        pass: p.pass,
        ty: p.ty,
    });
    Ok(Some(Written {
        params: params.collect(),
        result,
        b,
    }))
}

/// Appends the text before a declaration as one instruction.
pub fn add_text(w: &mut World, s: Sym, code: Name, to: &mut Written) -> Res<Option<Val>> {
    let name = text!("{}", w.name_in_program(s));
    let params: Text = to.params.iter().map(|_| 'v').collect();
    let data = Native {
        name: &name,
        params: &params,
        extras: "",
        text: w.name(code),
    }
    .write();
    let data = w.names.add(&data).0;
    let op = w.native_op(s)?;
    let args: List<Val> = (0..to.params.len()).map(|k| to.b.param(k)).collect();
    if to.result == TermId::VOID {
        to.b.emit(op, data, &args, &[]);
        return Ok(None);
    }
    Ok(Some(to.b.val(op, data, &args, to.result)))
}

/// Appends what a file with a function needs.
pub fn add_headers(w: &mut World, s: Sym, b: &mut Builder<Generic>) {
    for (header, name) in w.headers_of(s) {
        let text = Val::constant(w.terms.add(Term::Text(name)));
        b.emit(Op::Header, header as u32, &[text], &[]);
    }
}
