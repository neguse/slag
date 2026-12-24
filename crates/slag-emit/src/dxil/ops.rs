//! The functions named `dx.op`, which stand for everything LLVM has no instruction for.

use super::build::is_repeatable;
use super::emit::Emitter;
use super::ir::*;
use super::table::{Attr, OPS, Row};
use slag_base::{List, Text, list, text};
use slag_ir::Scalar;

/// Types that are needed all the time.
pub struct Common {
    pub void: TyId,
    pub bit: TyId,
    pub byte: TyId,
    pub short: TyId,
    pub int: TyId,
    pub long: TyId,
    pub half: TyId,
    pub float: TyId,
    pub double: TyId,
}

impl Common {
    pub fn new(m: &mut Module) -> Common {
        Common {
            void: m.add_type(Ty::Void),
            bit: m.int(1),
            byte: m.int(8),
            short: m.int(16),
            int: m.int(32),
            long: m.int(64),
            half: m.add_type(Ty::Half),
            float: m.add_type(Ty::Float),
            double: m.add_type(Ty::Double),
        }
    }
    pub fn scalar(&self, s: Scalar) -> TyId {
        match s {
            Scalar::Bool => self.bit,
            Scalar::I8 | Scalar::U8 => self.byte,
            Scalar::I16 | Scalar::U16 => self.short,
            Scalar::I32 | Scalar::U32 => self.int,
            Scalar::I64 | Scalar::U64 => self.long,
            Scalar::F16 => self.half,
            Scalar::F32 => self.float,
            Scalar::F64 => self.double,
            // Legalization refuses these, because Direct3D has no such types.
            Scalar::E4M3 | Scalar::E5M2 => self.byte,
            Scalar::BFloat16 => self.short,
        }
    }
}

/// The letter that the table has for a type, and the end of the name of a function for it.
pub fn overload(t: &Ty) -> Option<(char, &'static str)> {
    Some(match t {
        Ty::Half => ('h', "f16"),
        Ty::Float => ('f', "f32"),
        Ty::Double => ('d', "f64"),
        Ty::Int(1) => ('1', "i1"),
        Ty::Int(8) => ('8', "i8"),
        Ty::Int(16) => ('w', "i16"),
        Ty::Int(32) => ('i', "i32"),
        Ty::Int(64) => ('l', "i64"),
        _ => return None,
    })
}

impl Row {
    /// Whether the operation exists for a scalar type.
    pub fn takes(&self, letter: char) -> bool {
        self.overloads
            .chars()
            .take_while(|c| *c != '<')
            .any(|c| c == letter)
    }
}

impl Emitter<'_> {
    /// A named structure without a name of its own in the source.
    pub fn known_struct(&mut self, name: &str, fields: List<TyId>) -> TyId {
        self.out.add_type(Ty::Struct {
            name: name.into(),
            fields,
            packed: false,
        })
    }
    pub fn handle_type(&mut self) -> TyId {
        let p = self.out.ptr(self.t.byte, 0);
        self.known_struct("dx.types.Handle", list![p])
    }
    pub fn properties_type(&mut self) -> TyId {
        self.pair_type("ResourceProperties")
    }
    fn node_handle_type(&mut self, name: &str) -> TyId {
        let p = self.out.ptr(self.t.byte, 0);
        self.known_struct(&text!("dx.types.{name}"), list![p])
    }
    /// Two numbers that say something about a handle.
    pub fn pair_type(&mut self, name: &str) -> TyId {
        self.known_struct(&text!("dx.types.{name}"), list![self.t.int, self.t.int])
    }
    pub fn binding_type(&mut self) -> TyId {
        let int = self.t.int;
        self.known_struct("dx.types.ResBind", list![int, int, int, self.t.byte])
    }
    fn special_type(&mut self, letter: u8, of: TyId) -> TyId {
        let (int, bit, byte) = (self.t.int, self.t.bit, self.t.byte);
        let suffix = overload(self.out.ty(of)).map_or("", |o| o.1);
        match letter {
            b'v' => self.t.void,
            b'b' | b'B' => bit,
            b'c' => byte,
            b's' => self.t.short,
            b'i' | b'I' => int,
            b'l' => self.t.long,
            b'h' => self.t.half,
            b'f' => self.t.float,
            b'd' => self.t.double,
            b'o' => of,
            b'H' => self.handle_type(),
            b'O' => self.hit_type(),
            b'N' => self.node_handle_type("NodeHandle"),
            b'W' => self.node_handle_type("NodeRecordHandle"),
            b'n' => self.pair_type("NodeInfo"),
            b'w' => self.pair_type("NodeRecordInfo"),
            b'R' => {
                let name = text!("dx.types.ResRet.{suffix}");
                self.known_struct(&name, list![of, of, of, of, int])
            }
            b'C' => {
                // A row of 16 bytes.
                let (n, more) = match suffix {
                    "f64" | "i64" => (2, ""),
                    "f16" | "i16" => (8, ".8"),
                    _ => (4, ""),
                };
                let name = text!("dx.types.CBufRet.{suffix}{more}");
                let fields = (0..n).map(|_| of).collect();
                self.known_struct(&name, fields)
            }
            b'V' => {
                let name = text!("dx.types.vector4.{suffix}");
                self.known_struct(&name, list![of, of, of, of])
            }
            b'P' => self.properties_type(),
            b'G' => self.binding_type(),
            b'D' => self.known_struct("dx.types.Dimensions", list![int, int, int, int]),
            b'S' => self.known_struct("dx.types.splitdouble", list![int, int]),
            b'2' => self.known_struct("dx.types.twoi32", list![int, int]),
            b'4' => self.known_struct("dx.types.fouri32", list![int, int, int, int]),
            b'Y' => self.known_struct("dx.types.i32c", list![int, bit]),
            b'M' => {
                let f = self.t.float;
                self.known_struct("dx.types.SamplePos", list![f, f])
            }
            _ => self.t.void,
        }
    }
    /// The function of an operation for one type, and the type of its result.
    ///
    /// Operations of one class share a function, and their number is the first argument.
    pub fn dx(&mut self, op: u16, of: TyId) -> (FnId, TyId) {
        let row = &OPS[op as usize];
        let of = if row.overloads == "v" {
            self.t.void
        } else {
            of
        };
        self.need(row.minor, row.name);
        self.note_16(of);
        if row.stages != 0 && row.stages & self.stage_bit() == 0 {
            let stage = self.stage().name();
            self.unsupported(text!("'{}' of DXIL in a {stage} shader", row.name));
        }
        let own = overload(self.out.ty(of));
        // Another operation of the class may have made the function, and that one can take more types.
        if let Some((letter, suffix)) = own
            && !row.takes(letter)
        {
            self.unsupported(text!(
                "'{}' for numbers of the type {suffix} in DXIL",
                row.name
            ));
        }
        let ret = self.special_type(row.types.as_bytes()[0], of);
        if let Some(&f) = self.ops.get(&(row.class, of)) {
            return (f, ret);
        }
        let name = match own {
            Some((_, suffix)) => text!("dx.op.{}.{suffix}", row.class),
            None => match self.pointee_name(of) {
                Some(of) => text!("dx.op.{}.{of}", row.class),
                None => text!("dx.op.{}", row.class),
            },
        };
        let mut params = list![self.t.int];
        for &letter in &row.types.as_bytes()[1..] {
            params.push(self.special_type(letter, of));
        }
        let mut kinds: List<Attribute> = list![];
        // In the order in which LLVM keeps them.
        match row.attr {
            Attr::ArgMemOnly => kinds.push(Attribute::Kind(attribute::ARG_MEM_ONLY)),
            Attr::NoDuplicate => kinds.push(Attribute::Kind(attribute::NO_DUPLICATE)),
            Attr::NoReturn => kinds.push(Attribute::Kind(attribute::NO_RETURN)),
            _ => {}
        }
        kinds.push(Attribute::Kind(attribute::NO_UNWIND));
        match row.attr {
            Attr::ReadNone => kinds.push(Attribute::Kind(attribute::READ_NONE)),
            Attr::ReadOnly => kinds.push(Attribute::Kind(attribute::READ_ONLY)),
            _ => {}
        }
        let repeatable = is_repeatable(row, &kinds);
        let f = self.declare(name, ret, params, kinds);
        if repeatable {
            self.repeatable.insert(f);
        }
        self.ops.insert((row.class, of), f);
        (f, ret)
    }
    /// The name of the struct to which an address leads.
    fn pointee_name(&self, t: TyId) -> Option<Text> {
        match self.out.ty(t) {
            Ty::Ptr(to, _) => match self.out.ty(*to) {
                Ty::Struct { name, .. } => Some(name.clone()),
                _ => None,
            },
            _ => None,
        }
    }
    /// A function without a body.
    pub fn declare(
        &mut self,
        name: Text,
        ret: TyId,
        params: List<TyId>,
        attributes: List<Attribute>,
    ) -> FnId {
        let ty = self.out.add_type(Ty::Func {
            ret,
            params,
            varargs: false,
        });
        let ptr = self.out.ptr(ty, 0);
        let mut f = Function::new(name, ty, ptr);
        f.attributes = self.out.attribute_set(list![(u32::MAX, attributes)]);
        self.out.funcs.push(f)
    }
}
