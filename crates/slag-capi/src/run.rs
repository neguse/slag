//! Runs a program with what the host gives.

use crate::read::{self, Wrong, bytes, text, wrong};
use crate::result::slag_result;
use crate::types::*;
use slag::base::Meter;
use slag::interp::{Handle, Image, MAX_WAVE, Options, Order};
use slag::ir::{Format, TexShape};
use slag::{Inputs, Misfit};

/// # Safety
/// All pointers in the description are as its header says.
pub unsafe fn run(program: &slag_result, desc: *const slag_run_desc) -> slag_result {
    match unsafe { try_run(program, desc) } {
        Ok(r) => r,
        Err(Failure::Wrong(w)) => slag_result::wrong(&w),
        Err(Failure::Unsupported(what)) => slag_result::unsupported(&what),
    }
}

enum Failure {
    Wrong(Wrong),
    Unsupported(String),
}

impl From<Wrong> for Failure {
    fn from(w: Wrong) -> Failure {
        Failure::Wrong(w)
    }
}

/// Where to copy what is in a buffer or texture after the run.
struct Wanted {
    handle: Handle,
    output: *mut u8,
    size: usize,
    counter: *mut u32,
}

unsafe fn try_run(
    program: &slag_result,
    desc: *const slag_run_desc,
) -> Result<slag_result, Failure> {
    let d = unsafe { read::record(desc, "desc") }?;
    let Some(made) = program.outputs.get(d.target as usize) else {
        let n = program.outputs.len();
        return Ok(slag_result::wrong(&Wrong(format!(
            "desc->target is {}, but the result has {n} targets",
            d.target
        ))));
    };
    let Some(runnable) = &made.output.program else {
        wrong(
            "the target desc->target has no program. Its format has to be SLAG_INTERPRETER, and its status SLAG_OK",
        )?
    };
    let Some(mut inputs) = Inputs::new(&made.output, d.entry) else {
        let n = runnable.module.entries.len();
        wrong(format!(
            "desc->entry is {}, but the program has {n} entry points",
            d.entry
        ))?
    };
    let mut wanted = Vec::new();
    for (i, input) in unsafe { read::records(d.inputs, d.input_count, "desc->inputs") }?
        .iter()
        .enumerate()
    {
        let name = format!("desc->inputs[{i}]");
        wanted.extend(unsafe { bind(&mut inputs, input, &name) }?);
    }
    let options = Options {
        order: Order {
            reversed: read::flag(d.is_reversed, "desc->is_reversed")?,
            by_wave: read::flag(d.is_by_wave, "desc->is_by_wave")?,
        },
        ..Options::default()
    };
    let options = Options {
        wave: match d.wave_size {
            0 => options.wave,
            n if n > MAX_WAVE => wrong(format!(
                "desc->wave_size is {n}, but it can be at most {MAX_WAVE}"
            ))?,
            n => n,
        },
        max_memory: match d.max_memory {
            0 => options.max_memory,
            n => n,
        },
        max_text: match d.max_text {
            0 => options.max_text,
            n => n,
        },
        ..options
    };
    let mut meter = Meter::unlimited();
    meter.begin_request((d.max_work > 0).then_some(d.max_work));
    let report = inputs.run(d.groups.map(|n| n.max(1)), &options, &mut meter);
    if report.is_ok() {
        for w in &wanted {
            let found = inputs.bytes(w.handle).unwrap_or(&[]);
            let size = found.len().min(w.size);
            if size > 0 {
                // The host may give the same memory for what goes in and what comes out, which has been copied before.
                unsafe { core::ptr::copy_nonoverlapping(found.as_ptr(), w.output, size) };
            }
            if let Some(b) = inputs.host.buffer(w.handle)
                && !w.counter.is_null()
            {
                unsafe { w.counter.write(b.counter) };
            }
        }
    }
    Ok(slag_result::of_run(runnable, report))
}

unsafe fn bind(
    inputs: &mut Inputs,
    input: &slag_input,
    name: &str,
) -> Result<Option<Wanted>, Failure> {
    let path = unsafe { text(input.path, &format!("{name}.path")) }?;
    let data = unsafe { bytes(input.data, &format!("{name}.data")) }?;
    let misfit = |m| match m {
        Misfit::Wrong(what) => Failure::Wrong(Wrong(format!("{name}: {what}"))),
        Misfit::Unsupported(what) => Failure::Unsupported(what.as_str().to_string()),
    };
    if input.output_size > 0 && input.output.is_null() {
        wrong(format!("{name}.output is NULL, but its size is not 0"))?;
    }
    let format = match unsafe { text(input.format, &format!("{name}.format")) }? {
        "" => None,
        f => match Format::from_name(f) {
            Some(f) => Some(f),
            None => wrong(format!("{name}.format is '{f}', which slag does not know"))?,
        },
    };
    let handle = match input.kind {
        SLAG_INPUT_DATA => {
            inputs.set(path, data).map_err(misfit)?;
            None
        }
        SLAG_INPUT_BUFFER => {
            let counter = unsafe { input.counter.as_ref() }.copied().unwrap_or(0);
            let bound = inputs.buffer(path, data, counter, format);
            Some(bound.map_err(misfit)?.handle)
        }
        SLAG_INPUT_TEXTURE => {
            let image = image(input, format, data, name)?;
            Some(inputs.texture(path, image).map_err(misfit)?)
        }
        SLAG_INPUT_SAMPLER => {
            let sampler = unsafe { read::sampler(input.sampler, &format!("{name}.sampler")) }?;
            inputs.sampler(path, sampler).map_err(misfit)?;
            None
        }
        SLAG_INPUT_TYPE => {
            let ty = unsafe { text(input.type_name, &format!("{name}.type_name")) }?;
            inputs.object(path, ty).map_err(misfit)?;
            None
        }
        SLAG_INPUT_SCENE => {
            let scene = unsafe { read::scene(input.scene, &format!("{name}.scene")) }?;
            inputs.scene(path, scene).map_err(misfit)?;
            None
        }
        n => wrong(format!("{name}.kind is {}, which has no meaning", n.0))?,
    };
    if handle.is_none() && input.output_size > 0 {
        wrong(format!(
            "{name}.output is set, but only buffers and textures have something after a run"
        ))?;
    }
    Ok(handle.map(|handle| Wanted {
        handle,
        output: input.output.cast(),
        size: input.output_size,
        counter: input.counter,
    }))
}

fn image(
    input: &slag_input,
    format: Option<Format>,
    data: &[u8],
    name: &str,
) -> Result<Image, Failure> {
    let Some(format) = format else {
        wrong(format!("{name}.format is empty, but a texture needs one"))?
    };
    let shape = read::shape(input.shape, &format!("{name}.shape"))?;
    let layers = match (shape, input.layers) {
        (TexShape::Cube, 0) => 6,
        (_, n) => n.max(1),
    };
    let size = [input.width, input.height, input.depth].map(|n| n.max(1));
    let (levels, samples) = (input.levels.max(1), input.samples.max(1));
    let Some(mut image) = Image::new(shape, format, size, layers, levels, samples) else {
        wrong(format!(
            "{name} has sizes, layers, levels and samples that do not fit its shape"
        ))?
    };
    image.srgb = read::flag(input.is_srgb, &format!("{name}.is_srgb"))?;
    let given = data.len();
    let known = image.texels.len();
    if given > known {
        wrong(format!(
            "{name}.data has {given} bytes, but the texture has only {known}"
        ))?;
    }
    image.texels[..given].copy_from_slice(data);
    Ok(image)
}
