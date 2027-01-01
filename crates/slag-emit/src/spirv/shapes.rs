//! The operands of an instruction, as far as the rules about types look at them.

use super::fit::{Given, Kit, Shape, Wrong, shape_of, spell};
use slag_base::*;
use slag_ir::spirv::grammar::kind;
use slag_ir::spirv::{self, Line, Part};
use slag_ir::*;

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
    for (k, p) in l.kinds(&number, |_| None).list {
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
