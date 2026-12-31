//! The C interface of slag.
//!
//! `include/slag.h` is made from the declarations here. Its comments are the documentation of this crate.
//!
//! No Rust panic leaves these functions. slag never panics because of a shader, so a panic is a defect of slag, and the host gets its text.
#![allow(non_camel_case_types)]

pub mod decl;
mod guard;
mod header;
mod read;
mod reflection;
mod result;
mod run;
mod types;

pub use guard::last_defect;
pub use header::header;
pub use result::slag_result;
pub use types::*;

use decl::{Interface, functions, objects};
use guard::guarded;
use read::{Wrong, bytes, text};
use slag::Session;
use slag::base::{List, Text};

objects! {
    /// Keeps the sources that the host provides, and what has been found out about them.
    /// A session belongs to one thread at a time. Create one for each thread to compile in parallel.
    /// A thread that calls these functions needs a stack of 512 KiB. With less, a source with deep nesting can end the whole process.
    slag_session
    /// What came out of a call. A result does not change, and it can be used on any thread and after the session is gone.
    slag_result
}

/// All that `slag.h` declares.
pub const INTERFACE: Interface = Interface {
    constants: CONSTANTS,
    objects: OBJECTS,
    records: RECORDS,
    functions: FUNCTIONS,
};

pub struct slag_session {
    /// `None` after a defect, because nobody knows what state it left behind.
    inner: Option<Session>,
    /// What `slag_session_checks` has given. The host reads it until its next call.
    checks: List<u8>,
}

/// Passes a new object to the host.
///
/// # Safety
/// `out` is NULL or a place for a pointer.
unsafe fn give<T>(out: *mut *mut T, object: T) {
    if !out.is_null() {
        unsafe { out.write(Box::into_raw(Box::new(object))) };
    }
}

/// # Safety
/// `p` is NULL or came from [`give`], and is not used any more.
unsafe fn take_back<T>(p: *mut T) {
    if !p.is_null() {
        // Nobody could do anything about a defect here.
        let _ = guarded(|| drop(unsafe { Box::from_raw(p) }));
    }
}

/// Does something that returns no result, so the host only learns the kind of a mistake.
///
/// # Safety
/// `session` is NULL or came from `slag_session_create`.
unsafe fn with_session(
    session: *mut slag_session,
    f: impl FnOnce(&mut Session) -> Result<(), Wrong>,
) -> slag_status {
    let Some(session) = (unsafe { session.as_mut() }) else {
        return SLAG_INVALID_ARGUMENT;
    };
    session.checks = List::new();
    let Some(inner) = &mut session.inner else {
        return SLAG_INTERNAL_ERROR;
    };
    match guarded(|| f(inner)) {
        Ok(Ok(())) => SLAG_OK,
        Ok(Err(_)) => SLAG_INVALID_ARGUMENT,
        Err(_) => {
            session.inner = None;
            SLAG_INTERNAL_ERROR
        }
    }
}

/// Finds something in a result.
///
/// # Safety
/// `result` is NULL or came from a function that gives results.
unsafe fn of<'a, T>(
    result: *const slag_result,
    f: impl FnOnce(&'a slag_result) -> Option<T>,
) -> Option<T> {
    let result = unsafe { result.as_ref() }?;
    guarded(|| f(result)).ok().flatten()
}

const NO_TEXT: slag_str = slag_str {
    data: core::ptr::null(),
    size: 0,
};
const NO_BYTES: slag_bytes = slag_bytes {
    data: core::ptr::null(),
    size: 0,
};

fn version() -> u32 {
    let part = |s: &str| s.parse::<u32>().unwrap_or(0);
    part(env!("CARGO_PKG_VERSION_MAJOR")) * 1_000_000
        + part(env!("CARGO_PKG_VERSION_MINOR")) * 1_000
        + part(env!("CARGO_PKG_VERSION_PATCH"))
}

functions! {
    /// The version of the library: 1002003 for 1.2.3.
    fn slag_version() -> u32 {
        version()
    }

    /// 1 if this build of the library knows the format, or else 0.
    fn slag_has_format(format: slag_format) -> u32 {
        let is_known = [SLAG_CHECK_ONLY, SLAG_INTERPRETER, SLAG_PREPROCESSED].contains(&format);
        (is_known || read::language(format).is_some()) as u32
    }

    /// `desc` can be NULL. Sessions take little to create, so a host can use one for a single request.
    fn slag_session_create(desc: *const slag_session_desc, out: *mut *mut slag_session) -> slag_status {
        if out.is_null() {
            return SLAG_INVALID_ARGUMENT;
        }
        unsafe { out.write(core::ptr::null_mut()) };
        if !desc.is_null() && unsafe { read::record(desc, "desc") }.is_err() {
            return SLAG_INVALID_ARGUMENT;
        }
        match guarded(Session::new) {
            Ok(s) => {
                let checks = List::new();
                unsafe { give(out, slag_session { inner: Some(s), checks }) };
                SLAG_OK
            }
            Err(_) => SLAG_INTERNAL_ERROR,
        }
    }

    /// NULL is fine, here and in `slag_result_destroy`.
    fn slag_session_destroy(session: *mut slag_session) {
        unsafe { take_back(session) }
    }

    /// How many bytes the session holds, counted as for `bytes_per_session`. 0 if it cannot be used any more.
    /// A host that keeps a session for long can make a new one when this has become too much.
    /// While a request is on its way, its program and its code come on top. A limit of three times what a session says after a usual shader is enough for that shader.
    fn slag_session_bytes(session: *const slag_session) -> usize {
        let inner = unsafe { session.as_ref() }.and_then(|s| s.inner.as_ref());
        inner.map_or(0, |s| guarded(|| s.bytes()).unwrap_or(0))
    }

    /// Provides a source, or replaces the one with the same path.
    /// Paths with the same identity are the same file. Without an identity, the path is taken for it.
    /// The content is UTF-8. Bytes that are not become replacement characters.
    fn slag_provide_source(session: *mut slag_session, path: slag_str, identity: slag_str, content: slag_bytes) -> slag_status {
        unsafe {
            with_session(session, |s| {
                let path = text(path, "path")?;
                let identity = text(identity, "identity")?;
                let content = Text::from_utf8_lossy(bytes(content, "content")?);
                s.provide(path, identity, &content);
                Ok(())
            })
        }
    }

    /// Says that there is no file with this path.
    fn slag_provide_absent(session: *mut slag_session, path: slag_str) -> slag_status {
        unsafe {
            with_session(session, |s| {
                s.provide_absent(text(path, "path")?);
                Ok(())
            })
        }
    }

    /// What the session has found out about modules, for a session in a later run, in another folder or on another machine.
    /// Checking modules takes longer than all the rest, and a session leaves out those that it knows the result of. No answer depends on that.
    /// The bytes contain the warnings and strings of the modules, and never become more than about a megabyte. They stay there until the next call with this session.
    /// The same results give the same bytes, so a host can see whether there is anything new to keep.
    fn slag_session_checks(session: *mut slag_session) -> slag_bytes {
        let mut checks = List::new();
        unsafe {
            with_session(session, |s| {
                checks = s.checks();
                Ok(())
            })
        };
        match unsafe { session.as_mut() } {
            Some(session) if !checks.is_empty() => {
                session.checks = checks;
                slag_bytes {
                    data: session.checks.as_ptr().cast(),
                    size: session.checks.len(),
                }
            }
            _ => NO_BYTES,
        }
    }

    /// Takes over what `slag_session_checks` has given.
    /// `SLAG_FAILED` means that the bytes are damaged or come from another version of the library. The session goes on without them.
    fn slag_provide_checks(session: *mut slag_session, checks: slag_bytes) -> slag_status {
        let mut is_taken = true;
        let status = unsafe {
            with_session(session, |s| {
                is_taken = s.provide_checks(bytes(checks, "checks")?);
                Ok(())
            })
        };
        if is_taken { status } else { SLAG_FAILED }
    }

    /// Compiles a program. The status is also that of the result.
    /// On `SLAG_NEED_SOURCE`, provide what `slag_result_missing` lists and call again with the same request.
    /// On `SLAG_PAUSED`, call again with the same request.
    /// If one target fails, the status is `SLAG_FAILED`, but the others still have their code.
    /// `*out` is never NULL afterwards. Destroy it. Its messages say what is wrong, also with the request itself. `SLAG_LIMIT` can come without any.
    fn slag_compile(session: *mut slag_session, request: *const slag_request, out: *mut *mut slag_result) -> slag_status {
        if out.is_null() {
            return SLAG_INVALID_ARGUMENT;
        }
        let result = match unsafe { session.as_mut() } {
            None => slag_result::wrong(&Wrong("session is NULL".into())),
            Some(session) => match &mut session.inner {
                None => slag_result::defect("this session has met one before. Create a new one"),
                Some(inner) => {
                    let made = guarded(|| match unsafe { read::request(request) } {
                        Ok(r) => slag_result::of(inner.compile(&r)),
                        Err(w) => slag_result::wrong(&w),
                    });
                    made.unwrap_or_else(|what| {
                        session.inner = None;
                        slag_result::defect(&what)
                    })
                }
            },
        };
        let status = result.status;
        unsafe { give(out, result) };
        status
    }

    /// Runs a compute entry point on the CPU. The program is the result of `slag_compile` with the target `SLAG_INTERPRETER`.
    /// `*out` gets the text that the program printed, messages, and what happened that a shader should avoid.
    fn slag_run(program: *const slag_result, desc: *const slag_run_desc, out: *mut *mut slag_result) -> slag_status {
        if out.is_null() {
            return SLAG_INVALID_ARGUMENT;
        }
        let made = guarded(|| match unsafe { program.as_ref() } {
            None => slag_result::wrong(&Wrong("program is NULL".into())),
            Some(program) => unsafe { run::run(program, desc) },
        });
        let result = made.unwrap_or_else(|what| slag_result::defect(&what));
        let status = result.status;
        unsafe { give(out, result) };
        status
    }

    /// Frees a result and everything that its functions returned.
    fn slag_result_destroy(result: *mut slag_result) {
        unsafe { take_back(result) }
    }

    fn slag_result_status(result: *const slag_result) -> slag_status {
        unsafe { of(result, |r| Some(r.status)) }.unwrap_or(SLAG_INVALID_ARGUMENT)
    }

    /// The missing source with this position, or NULL after the last one.
    fn slag_result_missing(result: *const slag_result, index: usize) -> *const slag_missing {
        unsafe { of(result, |r| r.missing.get(index)) }.map_or(core::ptr::null(), |m| m)
    }

    /// The message with this position, or NULL after the last one.
    fn slag_result_message(result: *const slag_result, index: usize) -> *const slag_message {
        unsafe { of(result, |r| r.messages.get(index)) }.map_or(core::ptr::null(), |m| m)
    }

    /// The path of a file that was read. After the last one, `data` is NULL.
    /// A host that keeps the code can compile again when one of these files changes.
    fn slag_result_source(result: *const slag_result, index: usize) -> slag_str {
        unsafe { of(result, |r| r.sources.get(index).copied()) }.unwrap_or(NO_TEXT)
    }

    /// The status of one target, by its position in the request.
    fn slag_result_target_status(result: *const slag_result, target: u32) -> slag_status {
        let status = unsafe { of(result, |r| r.outputs.get(target as usize).map(|o| o.status)) };
        status.unwrap_or(SLAG_INVALID_ARGUMENT)
    }

    /// The code that contains an entry point, by its position in the request. `data` is NULL if there is none.
    /// If the request names no entry points, they have the order of the source.
    /// SPIR-V consists of 32-bit words with the least significant byte first, and `data` is aligned for them.
    fn slag_result_code(result: *const slag_result, target: u32, entry: u32) -> slag_bytes {
        let code = unsafe { of(result, |r| r.outputs.get(target as usize)?.code_of(entry)) };
        code.unwrap_or(NO_BYTES)
    }

    /// The code for an entry point together with what it tells about its source, if the target has `separates_debug`.
    /// Debuggers find it by the build identifier, which both have. `data` is NULL if there is none.
    fn slag_result_description(result: *const slag_result, target: u32, entry: u32) -> slag_bytes {
        let found = unsafe { of(result, |r| r.outputs.get(target as usize)?.description_of(entry)) };
        found.unwrap_or(NO_BYTES)
    }

    /// The parameters and their bindings, or NULL if the target failed.
    fn slag_result_reflection(result: *const slag_result, target: u32) -> *const slag_reflection {
        let found = unsafe { of(result, |r| r.outputs.get(target as usize)?.reflection()) };
        found.unwrap_or(core::ptr::null())
    }

    /// The same as JSON, in the form that `slangc -reflection-json` has.
    fn slag_result_json(result: *const slag_result, target: u32) -> slag_str {
        let found = unsafe { of(result, |r| r.outputs.get(target as usize)?.json()) };
        found.unwrap_or(NO_TEXT)
    }

    /// What a program printed when it ran.
    fn slag_result_text(result: *const slag_result) -> slag_str {
        unsafe { of(result, |r| Some(r.text)) }.unwrap_or(NO_TEXT)
    }

    /// Something that happened when a program ran, or NULL after the last one.
    fn slag_result_event(result: *const slag_result, index: usize) -> *const slag_event {
        unsafe { of(result, |r| r.events.get(index)) }.map_or(core::ptr::null(), |e| e)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use core::ptr::{null, null_mut};

    /// No program is known that brings slag to this, so the test itself does what must not happen.
    #[test]
    fn a_defect_ends_only_its_session() {
        let new = || {
            let mut s = null_mut();
            assert_eq!(unsafe { slag_session_create(null(), &mut s) }, SLAG_OK);
            s
        };
        let compile = |s| {
            let path = slag_str {
                data: c"main.slang".as_ptr(),
                size: 10,
            };
            let source = slag_bytes {
                data: c"void f() {}".as_ptr().cast(),
                size: 11,
            };
            let provided = unsafe { slag_provide_source(s, path, NO_TEXT, source) };
            let mut module = unsafe { core::mem::zeroed::<slag_module_desc>() };
            (module.size, module.files, module.file_count) = (size_of_val(&module), &path, 1);
            let mut request = unsafe { core::mem::zeroed::<slag_request>() };
            (request.size, request.modules, request.module_count) =
                (size_of_val(&request), &module, 1);
            let mut result = null_mut();
            let compiled = unsafe { slag_compile(s, &request, &mut result) };
            let text = unsafe { slag_result_message(result, 0).as_ref() }.map(|m| {
                unsafe { read::text(m.text, "text") }
                    .map_or("", |t| t)
                    .to_string()
            });
            unsafe { slag_result_destroy(result) };
            (provided, compiled, text)
        };
        let (broken, other) = (new(), new());
        assert_eq!(compile(broken), (SLAG_OK, SLAG_OK, None));
        let defect = unsafe { with_session(broken, |_| panic!("two tables disagree")) };
        assert_eq!(defect, SLAG_INTERNAL_ERROR);
        let (provided, compiled, text) = compile(broken);
        assert_eq!(
            (provided, compiled),
            (SLAG_INTERNAL_ERROR, SLAG_INTERNAL_ERROR)
        );
        assert!(
            text.is_some_and(|t| t.contains("session")),
            "a host has to know what to do"
        );
        assert_eq!(unsafe { slag_session_bytes(broken) }, 0);
        assert_eq!(compile(other), (SLAG_OK, SLAG_OK, None));
        unsafe {
            slag_session_destroy(broken);
            slag_session_destroy(other);
        }
    }
}
