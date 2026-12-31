//! Runs shaders on the CPU.
//!
//! The results are the reference that other targets are compared with, so they are the same on every machine, down to the last bit.
//! That is why the elementary functions are written here, in [`math`], and why nothing depends on addresses or on the width of `usize`.
//!
//! A [`Program`] is a prepared module. [`dispatch`] runs compute shaders and [`draw`] runs vertex and fragment shaders for given inputs.
//! The host gives buffers, textures, samplers and scenes for rays in a [`Host`], and finds there what the shader wrote.
//!
//! The objects of classes lie one after the other in memory that only grows and that is given back when the run ends.
//! Upstream counts the references to an object and frees it with the last one. Here nothing counts them.
//! The memory counts towards [`Options::max_memory`], so a program that makes objects without end stops with a diagnostic.
//!
//! Where the language leaves a result open, this interpreter chooses one, and it counts in the [`Report`] how often that happened.
#![no_std]
#![forbid(unsafe_code)]
#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_types))]

mod access;
mod blocks;
mod compute;
mod coop;
mod division;
mod exposed;
mod host;
mod layout;
mod machine;
pub mod math;
mod matrix;
mod memory;
mod moves;
mod printf;
mod program;
mod rays;
mod regions;
mod run;
mod sampling;
pub mod scalar;
mod scene;
mod special;
mod tensor;
mod texture;
mod wave;

pub use blocks::{has_blocks, translate};
pub use division::Division;
pub use host::{Buffer, Handle, Host};
pub use layout::Memory;
pub use program::Program;
pub use run::{Batch, Shaded, Varying, dispatch, draw};
pub use scene::{Geometry, Instance, Primitives, Scene, Transform};
pub use special::specialize;
pub use texture::{Address, Class, Compare, Filter, Image, Reduction, Sampler, Texel};
pub use wave::MAX_WAVE;

use slag_base::{Code, Diag, List, Loc, Severity, Span, Stop, Text};

/// The largest value, frame or global, in numbers. It keeps every place in 32 bits.
const MAX_SLOTS: u64 = 1 << 24;

/// What to do about something that only the processor cannot run.
const ELSEWHERE: &str =
    "run it on a GPU, or leave it out for the CPU, for example with '__target_switch'";
/// The input goes beyond what the interpreter or the host allows.
const LIMIT: Code = Code::own(300);

/// A run without all of the parameters that the program uses.
const UNBOUND: u32 = 52013;

fn limit(span: Span, message: impl Into<Text>) -> Diag {
    Diag::new(Severity::Error, LIMIT, span, message)
}

fn internal(span: Span, message: impl Into<Text>) -> Diag {
    Diag::new(Severity::Error, Code::INTERNAL, span, message)
}

/// The order in which threads run between barriers. A correct shader gives the same results in any order.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Order {
    /// The last thread comes first.
    pub reversed: bool,
    /// Each wave runs alone until it reaches a barrier. Otherwise all threads of a group run in step.
    pub by_wave: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Options {
    pub order: Order,
    /// Threads in a wave, from 1 to [`MAX_WAVE`].
    pub wave: u32,
    /// Bytes that the values and variables of the threads may take.
    pub max_memory: u64,
    /// Bytes that `printf` may produce.
    pub max_text: u64,
}

impl Default for Options {
    fn default() -> Self {
        Options {
            order: Order::default(),
            wave: 32,
            max_memory: 1 << 30,
            max_text: 1 << 24,
        }
    }
}

/// Something that a shader should not do. It has a defined result here, but maybe another one elsewhere.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum Event {
    /// Reading outside of a buffer, texture or array gave zero.
    ReadOutside,
    /// Writing outside of a buffer, texture or array did nothing.
    WriteOutside,
    /// Nothing is bound to a resource. Reading it gave zero.
    MissingResource,
    /// Something was read that was never written, or that the language leaves undefined.
    Undefined,
    /// An integer was divided by zero. The quotient is zero and the remainder is the dividend.
    DivisionByZero,
    /// Only some of the threads of a group reached a barrier. It did not wait for the others.
    SplitBarrier,
    /// Execution reached a place that the compiler believed to be unreachable.
    Unreachable,
}

/// How often an event happened, and where first.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Count {
    pub event: Event,
    pub times: u64,
    pub first: Loc,
}

/// What happened during a run besides the changes to memory.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Report {
    /// The output of `printf`: group after group, and in a group thread after thread.
    pub text: Text,
    /// In the order in which the events happened first.
    pub events: List<Count>,
}

impl Report {
    fn add(&mut self, event: Event, loc: Loc) {
        match self.events.iter_mut().find(|c| c.event == event) {
            Some(c) => c.times += 1,
            None => self.events.push(Count {
                event,
                times: 1,
                first: loc,
            }),
        }
    }
    pub fn times(&self, event: Event) -> u64 {
        self.events
            .iter()
            .find(|c| c.event == event)
            .map_or(0, |c| c.times)
    }
}

/// Why a run ended early.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Fault {
    /// The one diagnostic that says what cannot run.
    Diag(List<Diag>),
    /// The work that the host allows is used up.
    Stop(Stop),
}

impl From<Diag> for Fault {
    fn from(d: Diag) -> Fault {
        Fault::Diag(List::from([d]))
    }
}
