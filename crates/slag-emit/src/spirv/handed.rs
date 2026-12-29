//! What an instruction in a block hands over to the shaders that it runs.

use super::func::Body;
use super::names::{op, storage_class};
use slag_base::*;
use slag_ir::spirv::{Location, Opcode, Part};
use slag_ir::*;

/// Two kinds of variables that other shaders can see. Each has memory of its own.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Handed {
    Payload,
    Callable,
}

impl Handed {
    /// What an instruction hands over in one of its operands. The first one never is it, but the scene, the hit or the number of the shader.
    pub fn of(o: Opcode) -> Option<Handed> {
        let name = o.name();
        let runs_hits = ["TraceRay", "ExecuteShader", "TraceReorderExecute"];
        if name.contains("ExecuteCallable") {
            Some(Handed::Callable)
        } else if runs_hits.iter().any(|n| name.contains(n)) {
            Some(Handed::Payload)
        } else {
            None
        }
    }
    fn class(self) -> u32 {
        match self {
            Handed::Payload => storage_class::RayPayloadKHR,
            Handed::Callable => storage_class::CallableDataKHR,
        }
    }
    /// The memory of what the shader itself has received, which it can hand on.
    fn received(self) -> u32 {
        match self {
            Handed::Payload => storage_class::IncomingRayPayloadKHR,
            Handed::Callable => storage_class::IncomingCallableDataKHR,
        }
    }
    pub fn location(self) -> Location {
        match self {
            Handed::Payload => Location::Payload,
            Handed::Callable => Location::Callable,
        }
    }
    fn word(self) -> &'static str {
        match self {
            Handed::Payload => "rayPayloadEXT",
            Handed::Callable => "callableDataEXT",
        }
    }
    /// What is wrong with an operand that is no such variable, and what helps. `is_call` tells a function that is the instruction from a block.
    pub fn misfit(self, name: &str, is_call: bool) -> (Text, Text) {
        let word = self.word();
        let what = text!(
            "Op{name} hands over a whole variable with the word '{word}', and this is something else"
        );
        // A parameter with 'inout' is a copy of the variable.
        let more = match is_call {
            true => " to a parameter with the word '__ref'",
            false => "",
        };
        let help = text!(
            "write 'layout(location = 0) {word}' before a variable outside of functions, and pass that variable{more}"
        );
        (what, help)
    }
}

impl Body<'_, '_> {
    /// The address of what other shaders get.
    pub fn asm_payload(&mut self, v: Val, what: Handed, is_call: bool) -> u32 {
        let class = what.class();
        match self.type_of(v) {
            // Nothing is left of an empty struct, but the instruction still wants a variable.
            Type::Void => {
                let key = List::from([class]);
                let id = match self.e.own.get(&key) {
                    Some(&id) => id,
                    None => {
                        let uint = self.e.scalar(Scalar::U32);
                        let ty = self.e.w.declare(op::TypeStruct, None, &[uint]);
                        let id = self.e.new_variable(class, ty, None, "empty");
                        self.e.own.insert(key, id);
                        id
                    }
                };
                self.touch(id, class);
                return id;
            }
            Type::Ptr { .. } if !is_call && self.is_local(v) => {
                let what = "a local variable as the payload of an instruction in 'spirv_asm'";
                let help = "declare it as a 'static' variable with '[__vulkanRayPayload]'";
                self.e.refuse(what, help);
            }
            _ => {}
        }
        self.asm_address(v)
    }
    fn is_local(&mut self, v: Val) -> bool {
        self.place(v).class == storage_class::Function
    }
    /// Reports an address that does not lead to a variable of the right kind.
    ///
    /// An address that the block has computed passes, because nothing here knows its memory.
    pub fn check_handed(
        &mut self,
        args: &[Val],
        name: &str,
        is_call: bool,
        what: Handed,
        p: &Part,
    ) {
        let v = match *p {
            Part::Address(n) | Part::Value(n) | Part::Location(_, n) => args[n as usize],
            _ => return,
        };
        let fits = match (p, self.type_of(v)) {
            (_, Type::Ptr { .. }) => {
                let is_known = !is_call && matches!(p, Part::Address(_)) && self.is_local(v);
                if is_known {
                    return;
                }
                let place = self.place(v);
                place.path.is_empty() && [what.class(), what.received()].contains(&place.class)
            }
            (Part::Location(of, _), _) => *of == what.location(),
            _ => return,
        };
        if !fits {
            let (what, help) = what.misfit(name, is_call);
            self.misfit(what, &help);
        }
    }
}
