//! The questions that passes ask about places, answered by the layouts of the module.

use crate::entry::Locations;
use crate::pairs;
use crate::resources::{Bindings, FULL_BUFFER, Place};
use slag_base::List;
use slag_ir::*;
use slag_layout::{Class, LayoutId, Layouts, Offset, Shape, Size, Var, VarLayout};

impl Locations for Layouts {
    fn location(&self, entry: EntryId, param: Option<u32>, path: &[u32]) -> Option<u32> {
        find(self, entry, param, path).map(|f| f.at)
    }
    fn target(&self, entry: EntryId, param: Option<u32>, path: &[u32]) -> Option<(u32, u32)> {
        // The source gives the numbers to a variable, and not to the parameter that stands for it.
        let found = match variable(self, entry, param) {
            Some(g) => walk(self, self.globals.get(g)?, path)?,
            None => find(self, entry, param, path)?,
        };
        Some((found.at, found.placed?))
    }
    fn paired(&self, entry: EntryId, param: Option<u32>, path: &[u32]) -> Option<u32> {
        let g = variable(self, entry, param)?;
        let var = self.named.get(&g).or(self.globals.get(g))?;
        walk(self, var, path).map(|f| f.at)
    }
}

/// The variable of the program for which a parameter stands.
fn variable(all: &Layouts, entry: EntryId, param: Option<u32>) -> Option<GlobalId> {
    let mut variables = all.entries.get(entry)?.variables.iter();
    variables.find(|(k, _)| Some(*k) == param).map(|v| v.1)
}

struct Found {
    at: u32,
    /// The second number of the location, if the source says where this is.
    placed: Option<u32>,
}

fn find(all: &Layouts, entry: EntryId, param: Option<u32>, path: &[u32]) -> Option<Found> {
    let e = all.entries.get(entry)?;
    let var = match param {
        Some(k) => e.params.iter().find(|p| p.var == Var::Param(entry, k))?,
        None => e.result.as_ref()?,
    };
    walk(all, var, path)
}
/// Where something inside of a variable is.
fn walk(all: &Layouts, var: &VarLayout, path: &[u32]) -> Option<Found> {
    let mut at = var.location()?;
    let class = [Class::Input, Class::Output]
        .into_iter()
        .find(|c| var.offset(*c).is_some())?;
    let second = |v: &VarLayout| v.is_placed.then(|| v.offset(class).map_or(0, |o| o.set));
    let mut placed = second(var);
    let mut layout = var.layout;
    // The layout of a matrix has none for its rows, so this says that one of them is chosen.
    let mut in_line = false;
    for &step in path {
        // Each vertex of a stream has the same places.
        while let Shape::Stream { vertex } = all.types[layout].shape {
            layout = vertex;
        }
        let t = &all.types[layout];
        match &t.shape {
            Shape::Struct(_) => {
                let f = all.field(layout, step)?;
                at = at.checked_add(f.offset(class)?.index.small()?)?;
                placed = second(f).or(placed);
                layout = f.layout;
            }
            Shape::Array { elem, .. } => {
                let each = all.types[*elem].count(class).small()?;
                at = at.checked_add(each.checked_mul(step)?)?;
                layout = *elem;
            }
            // Each row or column has locations of its own.
            Shape::Matrix { lines, .. } if !in_line => {
                let each = t.count(class).small()?.checked_div(*lines)?;
                at = at.checked_add(each.checked_mul(step)?)?;
                in_line = true;
            }
            // The second half of a long vector is at the next location.
            Shape::Vector { .. } | Shape::Matrix { .. } => at = at.checked_add(step)?,
            _ => return None,
        }
    }
    Some(Found { at, placed })
}

impl Bindings for Layouts {
    fn place(&self, global: GlobalId, path: &[u32]) -> Result<Place, &'static str> {
        if self.options.platform.lang == Lang::Metal
            && let Some(place) = in_argument_buffer(self, global, path)?
        {
            return Ok(place);
        }
        let mut bindings = self.binding(global, path);
        if bindings.is_empty()
            && let Some((&part, whole)) = path.split_last()
        {
            let found = self.binding(global, whole);
            match found.len() {
                // The parts of a texture with its own sampler are one thing for layout, with a binding for each.
                2 => bindings.push(found[pairs::binding_of(part)]),
                // Every type of an untyped resource is at the same place.
                _ => bindings = found,
            }
        }
        Ok(Place {
            bindings,
            strides: None,
        })
    }
    fn scope(&self, entry: Option<EntryId>) -> List<Binding> {
        let scope = match entry {
            None => &self.scope,
            Some(e) => match self.entries.get(e) {
                Some(e) => &e.scope,
                None => return List::new(),
            },
        };
        let Some(buffer) = scope.buffer else {
            return List::new();
        };
        let Shape::Container { own, .. } = &self.types[buffer].shape else {
            return List::new();
        };
        let mut out = List::new();
        for u in &self.types[own.layout].uses {
            let Class::Bind(class) = u.class else {
                continue;
            };
            let base = scope.offsets.iter().find(|o| o.class == u.class);
            let inner = own.offset(u.class);
            let of = |o: Option<Offset>| {
                let index = o.and_then(|o| o.index.small());
                (o.map_or(0, |o| o.set), index.unwrap_or(0))
            };
            let (base, inner) = (of(base.copied()), of(inner));
            out.push(Binding {
                class: self.bound(class),
                // The source may ask for the last number that there is.
                set: base.0.saturating_add(inner.0),
                index: base.1.saturating_add(inner.1),
                // The source has no name for this buffer, so it cannot choose the place.
                is_open: self.options.only_named,
            });
        }
        out
    }
    fn is_loose(&self, global: GlobalId) -> bool {
        let var = self.globals.get(global);
        var.is_some_and(|v| v.offset(Class::Specialization).is_none())
    }
}

/// The place of a resource in a parameter block of Metal, or nothing if it is in none.
fn in_argument_buffer(
    layouts: &Layouts,
    global: GlobalId,
    path: &[u32],
) -> Result<Option<Place>, &'static str> {
    // The bytes of a resource or pointer in an argument buffer.
    const HANDLE: Size = Size::new(8);
    // A texture and its sampler.
    const PAIR: Size = Size::new(16);
    // One more step on the way, as the contract with emitters describes it.
    let step_to = |way: &List<Binding>, byte| Binding {
        class: BindClass::MetalBuffer,
        set: way.len() as u32,
        index: byte,
        is_open: false,
    };
    let Some(var) = layouts.globals.get(global) else {
        return Ok(None);
    };
    let mut at = var.layout;
    // The bindings that lead to the block in which the walk is, and the byte in it.
    let mut way: List<Binding> = List::new();
    let mut byte = 0u32;
    let mut strides = List::new();
    for k in 0..=path.len() {
        at = inside_arrays(layouts, at, &mut strides)?;
        let Some(&step) = path.get(k) else { break };
        match &layouts.types[at].shape {
            Shape::Container {
                block: true,
                contents,
                ..
            } => {
                if !strides.is_empty() {
                    return Err("an array of parameter blocks that contain resources, on Metal");
                }
                match way.is_empty() {
                    true => way = layouts.binding(global, &path[..k]),
                    false => way.push(step_to(&way, byte)),
                }
                let inside = contents_in_bytes(layouts, contents);
                at = inside.ok_or("a parameter block without a layout")?;
                at = inside_arrays(layouts, at, &mut strides)?;
                byte = 0;
            }
            Shape::Container { .. } if !way.is_empty() => {
                return Err(FULL_BUFFER);
            }
            _ => {}
        }
        let Some(field) = layouts.field(at, step) else {
            let is_part = !way.is_empty() && layouts.types[at].size() == PAIR;
            if is_part && k + 1 == path.len() {
                let handles = pairs::binding_of(step) as u32;
                byte = byte.saturating_add(8 * handles);
                way.push(step_to(&way, byte));
                return Ok(Some(Place {
                    bindings: way,
                    strides: Some(strides),
                }));
            }
            return Ok(None);
        };
        let start = field.bytes().small().and_then(|n| byte.checked_add(n));
        byte = start.ok_or("a parameter block of more than 4 gigabytes")?;
        at = field.layout;
    }
    if way.is_empty() {
        return Ok(None);
    }
    if layouts.types[at].size() > HANDLE {
        return Err("a resource that consists of two, in a parameter block on Metal");
    }
    way.push(step_to(&way, byte));
    Ok(Some(Place {
        bindings: way,
        strides: Some(strides),
    }))
}

/// Goes into an array, however many arrays it is made of, and notes the bytes between the elements of each.
fn inside_arrays(
    layouts: &Layouts,
    mut at: LayoutId,
    strides: &mut List<u32>,
) -> Result<LayoutId, &'static str> {
    while let Shape::Array { elem, stride } = layouts.types[at].shape {
        let stride = u32::try_from(stride);
        strides.push(stride.map_err(|_| "an array of more than 4 gigabytes")?);
        at = elem;
    }
    Ok(at)
}

/// The layout in bytes of what a constant buffer or parameter block contains.
///
/// Layout counts the members of an argument buffer of Metal one by one, because hosts name them so.
/// The struct that the shader reads has bytes.
pub fn contents_in_bytes(layouts: &Layouts, contents: &VarLayout) -> Option<LayoutId> {
    let t = &layouts.types[contents.layout];
    match t.count(Class::Slot).is_zero() {
        true => Some(contents.layout),
        false => layouts.argument_bytes(t.ty?, t.origin),
    }
}

/// The layout of what is reached from a global through these fields. Arrays and buffers do not count as steps.
pub fn layout_at(layouts: &Layouts, global: GlobalId, path: &[u32]) -> Option<LayoutId> {
    let mut at = layouts.globals.get(global)?.layout;
    for &step in path {
        at = layouts.field(at, step)?.layout;
    }
    Some(at)
}
