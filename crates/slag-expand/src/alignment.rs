//! What a program promises about the address of a load or store in a buffer of bytes.

use crate::func::{Copying, Replace};
use slag_base::{Diag, List, Set, list, text};
use slag_ir::*;

impl Replace<'_> {
    /// Checks a call of a function of the library whose last argument is the alignment.
    ///
    /// In front of it are the buffer, the address and, for a store, the value.
    pub(crate) fn check_promise(&mut self, c: &Copying<'_>, id: InstId, args: &[Val]) {
        let number = |v: Val| match self.x.module.consts.get(v.as_const()?) {
            Const::Scalar(_, n) => Some(*n),
            _ => None,
        };
        let (&[_, address, ..], Some(&align)) = (args, args.last()) else {
            return;
        };
        let address = number(address);
        // 0 promises nothing.
        let Some(align) = number(align).filter(|&a| a != 0) else {
            return;
        };
        let accessed = match args {
            [_, _, value, _] => self.val_type(c, *value),
            _ => self.result_type(c, id),
        };
        let (number, what, help) = if !align.is_power_of_two() {
            self.wrong_alignment();
            return;
        } else if let Some(least) = self.alignment(accessed).filter(|&a| align < a) {
            let what = text!(
                "the alignment {align} is too small, because a part of the value needs {least}"
            );
            (
                41300,
                what,
                text!("write {least} or more, or leave the alignment out"),
            )
        } else if let Some(address) = address.filter(|a| a % align != 0) {
            let what = text!("the address {address} is not a multiple of the alignment {align}");
            let fits = 1u64 << address.trailing_zeros();
            (
                41303,
                what,
                text!("write {fits} or less for the alignment, or leave it out"),
            )
        } else {
            return;
        };
        self.w
            .diags
            .push(Diag::error(number, self.x.at, what).help(help));
    }
    /// The size of the largest number in a type.
    fn alignment(&self, t: TypeId) -> Option<u64> {
        let m = &self.x.module;
        let mut open: List<TypeId> = list![t];
        let mut seen = Set::new();
        let mut most = None;
        while let Some(t) = open.pop() {
            if !seen.insert(t) {
                continue;
            }
            let size = match m.types.get(t) {
                Type::Scalar(s) | Type::Vector(s, _) => s.bits() as u64 / 8,
                Type::Matrix { scalar, .. } => scalar.bits() as u64 / 8,
                Type::Ptr { .. } => 8,
                Type::Array { elem, .. } | Type::RuntimeArray { elem, .. } => {
                    open.push(elem);
                    continue;
                }
                Type::Struct(s) => {
                    open.extend(m.structs[s].fields.iter().map(|f| f.ty));
                    continue;
                }
                _ => continue,
            };
            most = most.max(Some(size));
        }
        most
    }
}
