//! Numbers for the resources that take up no bytes, for a host that runs the program without a driver.
//!
//! A target gives such a resource a register, a descriptor or a member of an argument buffer, and may split it or move it to another set.
//! Someone who only hands resources over needs none of that, but one number for each, wherever the resource is.
//! They are counted in the order of the fields and of the elements, from the start of the parameter or of the buffer around them.

use crate::{Class, LayoutId, Layouts, Shape, VarLayout};
use slag_base::Map;
use slag_ir::{Type, Types};

/// How many elements of an array without a length have numbers. What follows the array starts behind them.
pub const OPEN: u64 = 1 << 20;

/// How many resources without bytes each layout has. Who writes them and who reads them have to count alike, so both ask here.
#[derive(Clone, Debug, Default)]
pub struct Bound(Map<LayoutId, u64>);

impl Bound {
    /// Whether a layout is that of a resource itself, and no bytes hold it.
    pub fn is_one(layouts: &Layouts, id: LayoutId) -> bool {
        let t = &layouts.types[id];
        let is_bound = |c| matches!(c, Class::Bind(_) | Class::Set);
        t.size().is_zero()
            && match &t.shape {
                Shape::Leaf => t.uses.iter().any(|u| is_bound(u.class)),
                Shape::Buffer { .. } => true,
                Shape::Container { own, .. } => layouts.types[own.layout].size().is_zero(),
                _ => false,
            }
    }
    /// How many there are. More than an address can tell apart count as `u64::MAX` at most.
    pub fn count(&mut self, layouts: &Layouts, types: &Types, id: LayoutId) -> u64 {
        if let Some(&known) = self.0.get(&id) {
            return known;
        }
        let t = &layouts.types[id];
        let n = match &t.shape {
            _ if Bound::is_one(layouts, id) => 1,
            Shape::Struct(fields) => self.before(layouts, types, fields),
            Shape::Array { elem, .. } => {
                let len = match t.ty.map(|t| types.get(t)) {
                    Some(Type::Array { len, .. } | Type::CoopVec { len, .. }) => len as u64,
                    _ => OPEN,
                };
                self.count(layouts, types, *elem).saturating_mul(len)
            }
            _ => 0,
        };
        self.0.insert(id, n);
        n
    }
    /// How many there are in some fields, which is the first number of the field behind them.
    pub fn before(&mut self, layouts: &Layouts, types: &Types, fields: &[VarLayout]) -> u64 {
        fields.iter().fold(0, |n, f| {
            n.saturating_add(self.count(layouts, types, f.layout))
        })
    }
}
