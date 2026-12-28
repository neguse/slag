//! What slag returns: records that point into memory which the result owns.

use crate::read::Wrong;
use crate::reflection;
use crate::types::*;
use core::ffi::c_void;
use core::mem::size_of;
use core::ptr;
use slag::base::{Severity, Stop};
use slag::interp::{Event, Fault, Report};
use slag::{Answer, Code, Label, Message, Need, Output, Place, Runnable, Status};
use std::sync::OnceLock;

/// Owns what records point to. Nothing in it moves until it is dropped.
#[derive(Default)]
pub struct Arena {
    items: Vec<Item>,
}

struct Item {
    at: *mut (),
    count: usize,
    free: unsafe fn(*mut (), usize),
}

unsafe fn free<T>(at: *mut (), count: usize) {
    let all = ptr::slice_from_raw_parts_mut(at.cast::<T>(), count);
    drop(unsafe { Box::from_raw(all) });
}

impl Drop for Arena {
    fn drop(&mut self) {
        for i in &self.items {
            unsafe { (i.free)(i.at, i.count) };
        }
    }
}

impl Arena {
    /// Makes room for records that are filled in later, because they point to each other. Until then they are zero.
    ///
    /// Only for the records of this interface, for which zero is a value.
    pub fn room<T: Copy + 'static>(&mut self, count: usize) -> *mut T {
        if count == 0 {
            return ptr::null_mut();
        }
        let at = Box::into_raw(Box::<[T]>::new_zeroed_slice(count)).cast::<T>();
        self.items.push(Item {
            at: at.cast(),
            count,
            free: free::<T>,
        });
        at
    }
    /// Gives NULL for no items.
    pub fn list<T: Copy + 'static>(&mut self, items: &[T]) -> *const T {
        let at = self.room::<T>(items.len());
        if !items.is_empty() {
            unsafe { ptr::copy_nonoverlapping(items.as_ptr(), at, items.len()) };
        }
        at
    }
    pub fn one<T: Copy + 'static>(&mut self, item: T) -> *const T {
        self.list(&[item])
    }
    pub fn bytes(&mut self, bytes: &[u8]) -> slag_bytes {
        slag_bytes {
            data: self.ended(bytes).cast::<c_void>(),
            size: bytes.len(),
        }
    }
    pub fn text(&mut self, text: &str) -> slag_str {
        slag_str {
            data: self.ended(text.as_bytes()).cast(),
            size: text.len(),
        }
    }
    /// The bytes with at least one more that is zero, aligned for the words of SPIR-V.
    fn ended(&mut self, bytes: &[u8]) -> *const u8 {
        if bytes.is_empty() {
            return c"".as_ptr().cast();
        }
        let at = self.room::<u32>(bytes.len() / 4 + 1).cast::<u8>();
        unsafe { ptr::copy_nonoverlapping(bytes.as_ptr(), at, bytes.len()) };
        at
    }
    fn place(&mut self, p: &Place) -> slag_place {
        slag_place {
            path: self.text(&p.path),
            line: p.line,
            column: p.column,
            end_line: p.end_line,
            end_column: p.end_column,
        }
    }
    fn labels(&mut self, all: &[Label]) -> *const slag_label {
        let made: Vec<_> = all
            .iter()
            .map(|l| slag_label {
                place: self.place(&l.place),
                text: self.text(&l.text),
            })
            .collect();
        self.list(&made)
    }
    fn message(&mut self, m: &Message) -> slag_message {
        let help: Vec<_> = m.help.iter().map(|h| self.text(h)).collect();
        let fixes: Vec<_> = m
            .fixes
            .iter()
            .map(|f| slag_fix {
                place: self.place(&f.place),
                replacement: self.text(&f.replacement),
            })
            .collect();
        slag_message {
            size: size_of::<slag_message>(),
            severity: match m.severity {
                Severity::Note => SLAG_NOTE,
                Severity::Warning => SLAG_WARNING,
                Severity::Error => SLAG_ERROR,
            },
            code: self.text(&m.code),
            text: self.text(&m.text),
            place: self.place(&m.place),
            labels: self.labels(&m.labels),
            label_count: m.labels.len(),
            notes: self.labels(&m.notes),
            note_count: m.notes.len(),
            help: self.list(&help),
            help_count: help.len(),
            fixes: self.list(&fixes),
            fix_count: fixes.len(),
            targets: self.list(&m.targets),
            target_count: m.targets.len(),
            page: self.text(&m.page),
            rows: self.text(&m.rows),
        }
    }
}

/// The result of a call. It does not change any more, and does not refer to the session.
pub struct slag_result {
    pub status: slag_status,
    arena: Arena,
    pub missing: Vec<slag_missing>,
    pub messages: Vec<slag_message>,
    pub sources: Vec<slag_str>,
    pub events: Vec<slag_event>,
    pub text: slag_str,
    pub outputs: Vec<Made>,
}

/// What came out for one target. The forms that not every host wants are made when they are asked for.
pub struct Made {
    pub status: slag_status,
    pub code: Vec<slag_bytes>,
    pub descriptions: Vec<slag_bytes>,
    pub output: Output,
    json: OnceLock<Kept<slag_str>>,
    reflection: OnceLock<Kept<*const slag_reflection>>,
}

struct Kept<T> {
    value: T,
    /// What the value points to.
    _arena: Arena,
}

// Nothing changes after a result has been made, apart from the forms behind locks.
unsafe impl Send for slag_result {}
unsafe impl Sync for slag_result {}
unsafe impl<T> Send for Kept<T> {}
unsafe impl<T> Sync for Kept<T> {}

fn status(s: Status) -> slag_status {
    match s {
        Status::Ok => SLAG_OK,
        Status::Failed => SLAG_FAILED,
        Status::NeedSource => SLAG_NEED_SOURCE,
        Status::Paused => SLAG_PAUSED,
        Status::Limit => SLAG_LIMIT,
    }
}

impl slag_result {
    fn empty(status: slag_status) -> slag_result {
        let mut arena = Arena::default();
        slag_result {
            status,
            text: arena.text(""),
            arena,
            missing: Vec::new(),
            messages: Vec::new(),
            sources: Vec::new(),
            events: Vec::new(),
            outputs: Vec::new(),
        }
    }
    /// For a call that could not even start, or that ended in a defect.
    fn with_message(status: slag_status, code: &str, text: &str) -> slag_result {
        let mut out = slag_result::empty(status);
        let page = format!("error[{code}]: {text}\n");
        let row = format!(
            "{code}\terror\t\t0\t0\t0\t0\t{}\n",
            text.replace(['\n', '\t'], " ")
        );
        let message = Message {
            severity: Severity::Error,
            code: code.into(),
            text: text.into(),
            targets: Default::default(),
            place: Place::default(),
            labels: Default::default(),
            notes: Default::default(),
            help: Default::default(),
            fixes: Default::default(),
            page: page.as_str().into(),
            rows: row.as_str().into(),
        };
        out.messages.push(out.arena.message(&message));
        out
    }
    pub fn wrong(w: &Wrong) -> slag_result {
        slag_result::with_message(SLAG_INVALID_ARGUMENT, "S0400", &w.0)
    }
    pub fn unsupported(what: &str) -> slag_result {
        slag_result::with_message(
            SLAG_FAILED,
            "S0001",
            &format!("slag does not support {what} yet"),
        )
    }
    pub fn defect(what: &str) -> slag_result {
        let text = format!("slag has a defect: {what}");
        slag_result::with_message(SLAG_INTERNAL_ERROR, "S0002", &text)
    }

    pub fn of(answer: Answer) -> slag_result {
        let mut out = slag_result::empty(status(answer.status));
        let a = &mut out.arena;
        for m in answer.missing.iter() {
            let candidates: Vec<_> = m.candidates.iter().map(|c| a.text(c)).collect();
            out.missing.push(slag_missing {
                size: size_of::<slag_missing>(),
                written: a.text(&m.written),
                from: a.text(&m.from),
                need: match m.need {
                    Need::Main => SLAG_NEED_MAIN,
                    Need::Include => SLAG_NEED_INCLUDE,
                    Need::Import => SLAG_NEED_IMPORT,
                    Need::Part => SLAG_NEED_PART,
                },
                candidates: a.list(&candidates),
                candidate_count: candidates.len(),
                is_guess: slag_bool(m.is_guess as u32),
            });
        }
        out.messages = answer.messages.iter().map(|m| a.message(m)).collect();
        out.sources = answer.files.iter().map(|f| a.text(f)).collect();
        for output in answer.outputs.iter() {
            let mut all = |codes: &[Code]| codes.iter().map(|c| a.bytes(&c.bytes())).collect();
            out.outputs.push(Made {
                status: status(output.status),
                code: all(&output.code),
                descriptions: all(&output.descriptions),
                output: output.clone(),
                json: OnceLock::new(),
                reflection: OnceLock::new(),
            });
        }
        out
    }

    /// The result of a run.
    pub fn of_run(program: &Runnable, ran: Result<Report, Fault>) -> slag_result {
        let report = match ran {
            Ok(r) => r,
            Err(fault) => {
                let mut out = slag_result::empty(match fault {
                    Fault::Stop(Stop::Limit) => SLAG_LIMIT,
                    _ => SLAG_FAILED,
                });
                let found = program.explain(&fault);
                out.messages = found.iter().map(|m| out.arena.message(m)).collect();
                return out;
            }
        };
        let mut out = slag_result::empty(SLAG_OK);
        out.text = out.arena.text(&report.text);
        for e in report.events.iter() {
            out.events.push(slag_event {
                size: size_of::<slag_event>(),
                kind: match e.event {
                    Event::ReadOutside => SLAG_EVENT_READ_OUTSIDE,
                    Event::WriteOutside => SLAG_EVENT_WRITE_OUTSIDE,
                    Event::MissingResource => SLAG_EVENT_MISSING_RESOURCE,
                    Event::Undefined => SLAG_EVENT_UNDEFINED,
                    Event::DivisionByZero => SLAG_EVENT_DIVISION_BY_ZERO,
                    Event::SplitBarrier => SLAG_EVENT_SPLIT_BARRIER,
                    Event::Unreachable => SLAG_EVENT_UNREACHABLE,
                },
                count: e.times,
                place: out.arena.place(&program.place(e.first)),
            });
        }
        out
    }
}

impl Made {
    /// The code for an entry point, which can be the one for all.
    pub fn code_of(&self, entry: u32) -> Option<slag_bytes> {
        self.one_of(&self.code, entry)
    }
    pub fn description_of(&self, entry: u32) -> Option<slag_bytes> {
        self.one_of(&self.descriptions, entry)
    }
    fn one_of(&self, all: &[slag_bytes], entry: u32) -> Option<slag_bytes> {
        let entry = entry as usize;
        // Preprocessed files belong to no entry point.
        let Some(r) = &self.output.reflection else {
            return all.get(entry).copied();
        };
        let entries = r.reflection.entries.len();
        let at = if all.len() == entries { entry } else { 0 };
        all.get(at).copied().filter(|_| entry < entries)
    }
    pub fn json(&self) -> Option<slag_str> {
        let r = self.output.reflection.as_ref()?;
        let made = self.json.get_or_init(|| {
            let mut arena = Arena::default();
            Kept {
                value: arena.text(r.json().as_deref().unwrap_or_default()),
                _arena: arena,
            }
        });
        Some(made.value)
    }
    pub fn reflection(&self) -> Option<*const slag_reflection> {
        let r = self.output.reflection.as_ref()?;
        let made = self.reflection.get_or_init(|| {
            let mut arena = Arena::default();
            Kept {
                value: reflection::make(r, &mut arena),
                _arena: arena,
            }
        });
        Some(made.value)
    }
}
