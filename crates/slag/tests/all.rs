//! The tests of this crate in one program, because each file as a program of its own takes long to link.

mod common;
#[path = "../../slag-emit/tests/dxil_run/mod.rs"]
mod dxil_run;

mod bound_buffers;
mod choices;
mod damaged;
mod debugging;
mod derivatives;
mod dialect;
mod dxc;
mod dxil;
mod dxil_container;
mod dxil_matrices;
mod dxil_rays;
mod dxil_stages;
mod events;
mod glsl;
mod ignored_words;
mod interpreter;
mod late_lengths;
mod limits;
mod matrices;
mod messages;
mod mono;
mod needs;
mod neural;
mod pieces;
mod programs;
mod programs_apart;
mod queries;
mod rays;
mod reflection;
mod spelling;
mod stages;
mod stand_in;
mod targets;
mod versions;
