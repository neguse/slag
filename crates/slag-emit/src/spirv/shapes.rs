//! The operands of an instruction, as far as the rules about types look at them.

use super::fit::{Given, Kit, Shape, Wrong, shape_of, spell};
use slag_base::*;
use slag_ir::spirv::grammar::kind;
use slag_ir::spirv::{self, Line, Opcode, Part, Walk};
use slag_ir::*;

/// The operands with their kinds. The result is no operand here.
pub fn kinds(l: &Line) -> List<(u8, &Part)> {
    let Opcode::Op(number) = l.op else {
        return List::new();
    };
    let pattern = spirv::op_row(number as u32).map_or(0, |r| r.pattern);
    let mut walk = Walk::new(pattern);
    let mut set = None;
    let mut out = List::new();
    for p in &l.parts {
        let mut k = walk.take();
        if k == Some(kind::IdResult) {
            k = walk.take();
        }
        // Behind a number that only the program knows, everything that follows is written as it is.
        let k = k.unwrap_or(kind::IdRef);
        match (k, p) {
            (kind::LiteralExtInstInteger, &Part::Number(n)) => {
                if let Some(s) = set {
                    walk.extended(s, n);
                }
            }
            (kind::LiteralSpecConstantOpInteger, &Part::Number(n)) => walk.computed(n),
            (k, &Part::Number(n)) => walk.value(k, n),
            (_, Part::Glsl450) => set = spirv::set_of("GLSL.std.450"),
            (_, Part::DebugPrintf) => set = spirv::set_of("NonSemantic.DebugPrintf"),
            _ => {}
        }
        out.push((k, p));
    }
    out
}

/// The operands of an instruction as the rules about types want them.
pub struct Shapes {
    name: &'static str,
    is_extended: bool,
    values: List<Shape>,
    numbers: List<u32>,
    image: Option<(u32, usize)>,
    /// `debugPrintf`, which takes a text.
    prints: bool,
}

impl Shapes {
    pub fn new(l: &Line) -> Shapes {
        Shapes {
            name: l.op.name(),
            is_extended: false,
            values: List::new(),
            numbers: List::new(),
            image: None,
            prints: false,
        }
    }
    pub fn add(&mut self, k: u8, word: u32, shape: Shape) {
        match k {
            kind::LiteralExtInstInteger => {
                let kit = self.values.pop();
                let glsl = spirv::set_of("GLSL.std.450");
                let set = glsl.filter(|_| kit == Some(Shape::Set(Kit::Glsl)));
                let row = set.and_then(|s| spirv::ext_row(s, word));
                (self.name, self.is_extended) = (row.map_or("", |r| r.name), true);
                self.prints = kit == Some(Shape::Set(Kit::Print));
            }
            kind::LiteralSpecConstantOpInteger => {
                self.name = spirv::op_row(word).map_or("", |r| r.name);
            }
            kind::LiteralInteger => self.numbers.push(word),
            kind::ImageOperands => self.image = Some((word, self.values.len())),
            kind::IdRef => self.values.push(shape),
            _ => {}
        }
    }
    /// What is wrong with the types.
    pub fn check(&self, m: &Module<Target>, result: Shape) -> Option<Wrong> {
        if self.prints {
            let format = self.values.first().copied().unwrap_or(Shape::Unknown);
            if result != Shape::Void && result != Shape::Unknown {
                return Some(Wrong {
                    what: text!("debugPrintf cannot give {}", spell(result)),
                    help: "write '$$void' as the type of its result".into(),
                });
            }
            return (format != Shape::Text).then(|| Wrong {
                what: text!("debugPrintf cannot take {} as its format", spell(format)),
                help: "give the format a name with OpString first".into(),
            });
        }
        let given = Given {
            name: self.name,
            is_extended: self.is_extended,
            result,
            values: &self.values,
            numbers: &self.numbers,
            image: self.image,
        };
        given.check(m)
    }
}

/// What is wrong with the types in the call of a function that is one instruction. `ty` and `number` say what an argument is.
pub fn wrong_call(
    m: &Module<Target>,
    l: &Line,
    set: &str,
    ty: impl Fn(u32) -> Type,
    number: impl Fn(u32) -> Option<u32>,
) -> Option<Wrong> {
    let mut shapes = Shapes::new(l);
    let mut result = Shape::Unknown;
    for (k, p) in kinds(l) {
        let (word, shape) = match *p {
            Part::Number(n) => (n, Shape::Unknown),
            Part::Immediate(n) => (number(n)?, Shape::Unknown),
            Part::Value(n) => (0, shape_of(m, ty(n))),
            Part::Address(n) => (0, shape_of(m, ty(n))),
            Part::Type(n) => {
                result = shape_of(m, ty(n));
                (0, Shape::Type)
            }
            _ => (0, Shape::Set(Kit::of(set))),
        };
        shapes.add(k, word, shape);
    }
    shapes.check(m, result)
}
