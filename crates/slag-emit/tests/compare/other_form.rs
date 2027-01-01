//! The same SPIR-V in another form, which shows whether a driver is to blame for a wrong result.
//!
//! One form asks not to unroll any loop. Another one marks no index as one that can differ between threads.
//! The request never changes a result, and the mark says nothing where only one thread runs.
//! So a driver that is only right with such a form contradicts itself, and the code is not to blame.

use super::Outcome;
use std::collections::{HashMap, HashSet};

const UNDEF: u32 = 1;
const TYPE_BOOL: u32 = 20;
const TYPE_INT: u32 = 21;
const TYPE_FLOAT: u32 = 22;
const TYPE_VECTOR: u32 = 23;
const TYPE_MATRIX: u32 = 24;
const TYPE_ARRAY: u32 = 28;
const TYPE_RUNTIME_ARRAY: u32 = 29;
const TYPE_STRUCT: u32 = 30;
const TYPE_POINTER: u32 = 32;
const ENTRY_POINT: u32 = 15;
const CONSTANT_TRUE: u32 = 41;
const CONSTANT: u32 = 43;
const CONSTANT_COMPOSITE: u32 = 44;
const CONSTANT_NULL: u32 = 46;
const FUNCTION: u32 = 54;
const VARIABLE: u32 = 59;
const STORE: u32 = 62;
const ACCESS_CHAIN: u32 = 65;
const DECORATE: u32 = 71;
const LOOP_MERGE: u32 = 246;
const LABEL: u32 = 248;
const DONT_UNROLL: u32 = 2;
const NON_UNIFORM: u32 = 5300;
/// The storage classes that belong to the shader alone.
const WORKGROUP: u32 = 4;
const PRIVATE: u32 = 6;
const LOCAL: u32 = 7;
/// The storage classes of resources.
const RESOURCES: [u32; 3] = [0, 2, 12];
/// The words in front of the first instruction. One of them is the first number that no value has.
const HEADER: usize = 5;
const BOUND: usize = 3;

/// What the code is without in each form, and whether this is unrolled loops and marks.
const FORMS: [(&str, bool, bool); 3] = [
    ("unrolled loops", true, false),
    ("NonUniform", false, true),
    ("unrolled loops and NonUniform", true, true),
];

/// Without what the first of some drivers is right, if it is to blame for what is wrong with some code.
///
/// `run` says what comes out of code on the driver with a number.
/// Code can depend on an undefined value, and then any result is right and another form shows nothing.
/// So the driver has to be right with two different values in the place of each of them.
/// Drivers that are wrong in the same way hardly have the same mistake, so then it is the code.
///
/// Marks can also be wrong by themselves.
/// So they only count where they belong, and if another driver is right with them.
pub fn right_without(
    code: &[u8],
    wrong: &str,
    drivers: usize,
    mut run: impl FnMut(&[u8], usize) -> Result<Outcome, String>,
) -> Option<&'static str> {
    let words = words_of(code);
    let mut is_right = |loops, marks| {
        [false, true].into_iter().all(|is_other| {
            let form = other_form(&words, loops, marks, is_other);
            form.is_some_and(|f| run(&f, 0) == Ok(Outcome::Compared))
        })
    };
    let mut forms = FORMS.into_iter();
    let (name, _, marks) = forms.find(|&(_, loops, marks)| is_right(loops, marks))?;
    let others: Vec<_> = (1..drivers).map(|n| run(code, n)).collect();
    let is_same = |o: &Result<Outcome, String>| o.as_ref().is_err_and(|why| why == wrong);
    let are_marks_right =
        || others.contains(&Ok(Outcome::Compared)) && has_marks_in_place(&instructions(&words));
    (!others.iter().any(is_same) && (!marks || are_marks_right())).then_some(name)
}

/// Whether every mark belongs to an index that chooses one of several resources.
///
/// It is on this index, on what the index is computed from or what is computed from it, or on what the index leads to.
/// The pointer to the resource needs one too, because this is where a driver looks.
fn has_marks_in_place(insts: &[&[u32]]) -> bool {
    let marked: HashSet<u32> = (insts.iter())
        .filter(|i| is_mark(i))
        .map(|i| i[1])
        .collect();
    let find = |id: u32, what: u32| insts.iter().find(|i| op(i) == what && i[1] == id);
    let is_array = |ty: u32| [TYPE_ARRAY, TYPE_RUNTIME_ARRAY].map(|op| find(ty, op)) != [None; 2];
    let is_choice = |i: &[u32]| {
        let variable = insts.iter().find(|v| op(v) == VARIABLE && v[2] == i[3]);
        variable.is_some_and(|v| {
            let to = find(v[1], TYPE_POINTER).map(|p| p[3]);
            RESOURCES.contains(&v[3]) && to.is_some_and(is_array)
        })
    };
    let mut right = HashSet::new();
    for i in insts.iter().filter(|i| op(i) == ACCESS_CHAIN) {
        if i.len() > 4 && marked.contains(&i[4]) && is_choice(i) {
            if !marked.contains(&i[2]) {
                return false;
            }
            right.extend([i[2], i[4]]);
        }
    }
    // The marks that belong together follow from each other, in both directions.
    let steps: Vec<Vec<u32>> = (insts.iter())
        .filter(|i| has_result(i) && marked.contains(&i[2]))
        .map(|i| (i[2..].iter().copied().filter(|id| marked.contains(id))).collect())
        .collect();
    loop {
        let before = right.len();
        for step in &steps {
            if step.iter().any(|id| right.contains(id)) {
                right.extend(step);
            }
        }
        if right.len() == before {
            return right == marked;
        }
    }
}

/// Another form, with zero or another number in the place of undefined values. Variables that start without a value get one too.
///
/// Nothing if it would be the same, or if a type has no such numbers.
fn other_form(words: &[u32], loops: bool, marks: bool, is_other: bool) -> Option<Vec<u8>> {
    let insts = instructions(words);
    let has_loops = insts.iter().any(|i| op(i) == LOOP_MERGE);
    let has_marks = insts.iter().any(|i| is_mark(i));
    if loops && !has_loops || marks && !has_marks {
        return None;
    }
    let mut new = Filled {
        by_id: insts.iter().filter_map(|i| Some((id(i)?, *i))).collect(),
        words: words[..HEADER].to_vec(),
        is_other,
    };
    let entry = insts.iter().find(|i| op(i) == ENTRY_POINT).map(|i| i[2]);
    // The constants for variables that are not declared among the types, and whether a group shares them.
    let mut values = HashMap::new();
    let mut shared = Vec::new();
    let mut is_start = false;
    for (n, i) in insts.iter().enumerate() {
        if op(i) == FUNCTION && !insts[..n].iter().any(|i| op(i) == FUNCTION) {
            for v in insts.iter().filter(|v| is_unset(v) && v[3] != PRIVATE) {
                let value = new.constant(v[1])?;
                match v[3] {
                    WORKGROUP => shared.push([v[2], value]),
                    _ => _ = values.insert(v[2], value),
                }
            }
        }
        is_start |= op(i) == FUNCTION && Some(i[2]) == entry;
        // Only a statement can set what a group shares, and the variables come before all statements.
        if is_start && ![FUNCTION, LABEL, VARIABLE].contains(&op(i)) {
            is_start = false;
            for s in &shared {
                new.push(STORE, s);
            }
        }
        match op(i) {
            UNDEF => new.fill(i[1], i[2])?,
            VARIABLE if is_unset(i) && i[3] == PRIVATE => {
                let value = new.constant(i[1])?;
                new.push(VARIABLE, &[i[1], i[2], i[3], value]);
            }
            VARIABLE if values.contains_key(&i[2]) => {
                new.push(VARIABLE, &[i[1], i[2], i[3], values[&i[2]]]);
            }
            LOOP_MERGE if loops => {
                let at = new.words.len();
                new.words.extend(*i);
                new.words[at + 3] = DONT_UNROLL;
            }
            _ if marks && is_mark(i) => {}
            _ => new.words.extend(*i),
        }
    }
    Some(new.words.iter().flat_map(|w| w.to_le_bytes()).collect())
}

fn words_of(code: &[u8]) -> Vec<u32> {
    let words = code.as_chunks().0.iter();
    words.map(|w| u32::from_le_bytes(*w)).collect()
}
fn instructions(words: &[u32]) -> Vec<&[u32]> {
    let (mut all, mut rest) = (Vec::new(), &words[HEADER..]);
    while let Some(first) = rest.first() {
        let (one, more) = rest.split_at((first >> 16) as usize);
        all.push(one);
        rest = more;
    }
    all
}
fn op(inst: &[u32]) -> u32 {
    inst[0] & 0xffff
}
fn is_mark(inst: &[u32]) -> bool {
    op(inst) == DECORATE && inst[2] == NON_UNIFORM
}
/// Whether this is a variable of the shader alone that starts without a value.
fn is_unset(inst: &[u32]) -> bool {
    op(inst) == VARIABLE && inst.len() == 4 && [WORKGROUP, PRIVATE, LOCAL].contains(&inst[3])
}
/// Whether this computes a value, reads one or follows a pointer, and has the number of the result behind its type.
fn has_result(inst: &[u32]) -> bool {
    const EXT_INST: u32 = 12;
    const LOAD: u32 = 61;
    const COPY_OBJECT: u32 = 83;
    const SAMPLED_IMAGE: u32 = 86;
    const IMAGE: u32 = 100;
    const CONVERT: u32 = 109;
    const BIT_COUNT: u32 = 205;
    const PHI: u32 = 245;
    matches!(
        op(inst),
        EXT_INST | LOAD | ACCESS_CHAIN | COPY_OBJECT | SAMPLED_IMAGE | IMAGE | CONVERT
            ..=BIT_COUNT | PHI
    )
}
/// The number of a type or of a constant.
fn id(inst: &[u32]) -> Option<u32> {
    match op(inst) {
        TYPE_BOOL..=TYPE_POINTER => Some(inst[1]),
        CONSTANT => Some(inst[2]),
        _ => None,
    }
}

struct Filled<'a> {
    by_id: HashMap<u32, &'a [u32]>,
    words: Vec<u32>,
    /// Whether the constants are other numbers than zero.
    is_other: bool,
}

impl Filled<'_> {
    fn push(&mut self, op: u32, operands: &[u32]) {
        self.words.push((operands.len() as u32 + 1) << 16 | op);
        self.words.extend(operands);
    }
    /// Defines a constant for a variable with a type like this.
    fn constant(&mut self, pointer: u32) -> Option<u32> {
        let id = self.new_id();
        self.fill(self.by_id.get(&pointer)?[3], id)?;
        Some(id)
    }
    fn new_id(&mut self) -> u32 {
        self.words[BOUND] += 1;
        self.words[BOUND] - 1
    }
    /// Defines a constant in which every number is zero, or none is. Nothing if the type has none.
    fn fill(&mut self, ty: u32, id: u32) -> Option<()> {
        const NUMBER: u32 = 0x5555_5555;
        if !self.is_other {
            self.push(CONSTANT_NULL, &[ty, id]);
            return Some(());
        }
        let t = *self.by_id.get(&ty)?;
        let parts = match op(t) {
            TYPE_BOOL => {
                self.push(CONSTANT_TRUE, &[ty, id]);
                return Some(());
            }
            TYPE_INT | TYPE_FLOAT => {
                // A narrow number fills a whole word, with its sign in the rest.
                let low = NUMBER >> 32u32.saturating_sub(t[2]);
                match t[2] {
                    64 => self.push(CONSTANT, &[ty, id, NUMBER, NUMBER]),
                    _ => self.push(CONSTANT, &[ty, id, low]),
                }
                return Some(());
            }
            TYPE_VECTOR | TYPE_MATRIX => vec![t[2]; t[3] as usize],
            TYPE_ARRAY => vec![t[2]; self.by_id.get(&t[3])?[3] as usize],
            TYPE_STRUCT => t[2..].to_vec(),
            _ => return None,
        };
        let mut operands = vec![ty, id];
        for part in parts {
            let id = self.new_id();
            self.fill(part, id)?;
            operands.push(id);
        }
        self.push(CONSTANT_COMPOSITE, &operands);
        Some(())
    }
}

/// Code with a marked index of a resource, a loop and an undefined value. It does not have to run anywhere.
fn example() -> Vec<Vec<u32>> {
    vec![
        vec![DECORATE, 20, NON_UNIFORM],
        vec![DECORATE, 21, NON_UNIFORM],
        vec![TYPE_BOOL, 1],
        vec![TYPE_INT, 2, 64, 1],
        vec![TYPE_INT, 3, 32, 0],
        vec![TYPE_VECTOR, 4, 3, 2],
        vec![CONSTANT, 3, 5, 2],
        vec![TYPE_ARRAY, 6, 4, 5],
        vec![TYPE_STRUCT, 7, 1, 2, 6],
        vec![UNDEF, 7, 8],
        vec![TYPE_RUNTIME_ARRAY, 9, 7],
        vec![TYPE_POINTER, 10, RESOURCES[2], 9],
        vec![TYPE_POINTER, 11, RESOURCES[2], 7],
        vec![VARIABLE, 10, 12, RESOURCES[2]],
        vec![LOOP_MERGE, 30, 31, 0],
        vec![ADD, 3, 20, 5, 5],
        vec![ACCESS_CHAIN, 11, 21, 12, 20],
        vec![ADD, 3, 22, 5, 5],
    ]
}
const ADD: u32 = 128;
fn bytes(insts: &[Vec<u32>]) -> Vec<u8> {
    let mut words = vec![0x0723_0203, 0x0001_0500, 0, 32, 0];
    for i in insts {
        words.push((i.len() as u32) << 16 | i[0]);
        words.extend(&i[1..]);
    }
    words.iter().flat_map(|w| w.to_le_bytes()).collect()
}
fn has(code: &[u8], what: u32) -> bool {
    instructions(&words_of(code)).iter().any(|i| op(i) == what)
}
/// Whether a loop may be unrolled.
fn can_unroll(code: &[u8]) -> bool {
    let words = words_of(code);
    let insts = instructions(&words);
    insts.iter().any(|i| op(i) == LOOP_MERGE && i[3] == 0)
}

const WRONG: &str = "results[0] is 0x1 and not 0x2";
const CRASH: &str = "signal: 11 (SIGSEGV)";
fn right_if(is_right: bool) -> Result<Outcome, String> {
    match is_right {
        true => Ok(Outcome::Compared),
        false => Err(WRONG.into()),
    }
}
/// What is said about a driver that ends at any mark, when another one says this about the code as it is.
fn blamed(insts: &[Vec<u32>], other: Result<Outcome, String>) -> Option<&'static str> {
    right_without(&bytes(insts), CRASH, 2, |code, driver| match driver {
        0 if has(code, DECORATE) => Err(CRASH.into()),
        0 => Ok(Outcome::Compared),
        _ => other.clone(),
    })
}

#[test]
fn a_driver_that_is_only_right_with_another_form_is_to_blame() {
    let whole = example();
    let code = bytes(&whole);
    let loops = |code: &[u8]| !can_unroll(code);
    let both = |code: &[u8]| !has(code, DECORATE) && !can_unroll(code);
    let other = |is_right: bool| match is_right {
        true => Ok(Outcome::Compared),
        false => Ok(Outcome::Skipped),
    };
    let said = right_without(&code, WRONG, 2, |code, driver| match driver {
        0 => right_if(loops(code)),
        _ => other(false),
    });
    assert_eq!(said, Some("unrolled loops"));
    let said = right_without(&code, WRONG, 2, |code, driver| match driver {
        0 => right_if(both(code)),
        _ => other(true),
    });
    assert_eq!(said, Some("unrolled loops and NonUniform"));
    assert_eq!(blamed(&whole, other(true)), Some("NonUniform"));
}

#[test]
fn a_mark_is_only_the_fault_of_a_driver_where_it_belongs() {
    let right = || Ok(Outcome::Compared);
    let whole = example();
    assert_eq!(blamed(&whole, right()), Some("NonUniform"));
    // Another driver has to be right with the marks.
    for other in [Err(WRONG.into()), Err(CRASH.into()), Ok(Outcome::Skipped)] {
        assert_eq!(blamed(&whole, other), None);
    }
    // A mark on a number that chooses no resource.
    let mut lost = whole.clone();
    lost.insert(0, vec![DECORATE, 22, NON_UNIFORM]);
    assert_eq!(blamed(&lost, right()), None);
    // No mark on the index, and then none on the pointer to the resource.
    for left_out in [0, 1] {
        let mut lacking = whole.clone();
        lacking.remove(left_out);
        assert_eq!(blamed(&lacking, right()), None, "{left_out}");
    }
    // The index follows from a marked number.
    let add = whole.iter().position(|i| i[0] == ADD).unwrap();
    let mut longer = whole.clone();
    longer[add] = vec![ADD, 3, 20, 23, 5];
    longer.insert(add, vec![ADD, 3, 23, 5, 5]);
    longer.insert(0, vec![DECORATE, 23, NON_UNIFORM]);
    assert_eq!(blamed(&longer, right()), Some("NonUniform"));
}

#[test]
fn code_that_is_wrong_is_not_the_fault_of_a_driver() {
    let whole = example();
    let code = bytes(&whole);
    assert_eq!(right_without(&code, WRONG, 1, |_, _| right_if(false)), None);
    // Two drivers are wrong in the same way.
    let run = |code: &[u8], driver| right_if(driver == 0 && !can_unroll(code));
    assert_eq!(right_without(&code, WRONG, 2, run), None);
    // The result depends on the undefined value, and is right only with one of the two.
    for is_zero in [false, true] {
        let run = |code: &[u8], _| right_if(has(code, CONSTANT_NULL) == is_zero);
        assert_eq!(right_without(&code, WRONG, 1, run), None, "{is_zero}");
    }
    // A driver that is right the second time without any change shows nothing.
    let plain: Vec<_> = (whole.iter())
        .filter(|i| ![DECORATE, LOOP_MERGE].contains(&i[0]))
        .cloned()
        .collect();
    let said = right_without(&bytes(&plain), WRONG, 1, |_, _| right_if(true));
    assert_eq!(said, None);
}

#[test]
fn another_form_has_a_number_in_every_part_of_an_undefined_value() {
    let mut forms = Vec::new();
    right_without(&bytes(&example()), WRONG, 1, |code, _| {
        forms.push(code.to_vec());
        right_if(true)
    });
    let [zeros, others] = &forms[..] else {
        panic!("{} forms", forms.len())
    };
    for form in [zeros, others] {
        assert!(!has(form, UNDEF) && has(form, DECORATE) && !can_unroll(form));
    }
    assert!(has(zeros, CONSTANT_NULL) && !has(zeros, CONSTANT_TRUE));
    let words = words_of(others);
    let made = instructions(&words);
    let count = |what| made.iter().filter(|i| op(i) == what).count();
    // A `bool`, a number of 64 bits, and two vectors of two numbers each, in an array in the struct. One number was there before.
    let counts = [CONSTANT_TRUE, CONSTANT, CONSTANT_COMPOSITE].map(count);
    assert_eq!(counts, [1, 6, 4]);
    assert!(made.iter().all(|i| op(i) != CONSTANT || i[3] != 0));
}

#[test]
fn another_form_gives_every_variable_a_value() {
    const MAIN: u32 = 25;
    const RETURN: u32 = 253;
    let mut insts = example();
    let code = insts.split_off(insts.iter().position(|i| i[0] == LOOP_MERGE).unwrap());
    let classes = [WORKGROUP, PRIVATE, LOCAL];
    insts.insert(0, vec![ENTRY_POINT, 5, MAIN, 0]);
    insts.extend(
        (0..)
            .zip(classes)
            .map(|(n, c)| vec![TYPE_POINTER, 13 + n, c, 7]),
    );
    insts.push(vec![VARIABLE, 13, 16, WORKGROUP]);
    insts.push(vec![VARIABLE, 14, 17, PRIVATE]);
    for function in [24, MAIN] {
        insts.extend([vec![FUNCTION, 1, function, 0, 1], vec![LABEL, function + 2]]);
        insts.push(vec![VARIABLE, 15, function + 4, LOCAL]);
        insts.extend(code.iter().filter(|_| function == MAIN).cloned());
        insts.push(vec![RETURN]);
    }
    let mut forms = Vec::new();
    right_without(&bytes(&insts), WRONG, 1, |code, _| {
        forms.push(words_of(code));
        right_if(true)
    });
    assert_eq!(forms.len(), 2);
    for (form, constant) in forms.iter().zip([CONSTANT_NULL, CONSTANT_COMPOSITE]) {
        let made = instructions(form);
        let is_constant = |id: u32| made.iter().any(|i| op(i) == constant && i[2] == id);
        let own = made
            .iter()
            .filter(|i| op(i) == VARIABLE && classes.contains(&i[3]));
        let (shared, others): (Vec<&[u32]>, _) = own.partition(|i| i[3] == WORKGROUP);
        let others: Vec<&[u32]> = others;
        assert_eq!([shared.len(), others.len()], [1, 3]);
        assert!(others.iter().all(|i| i.len() == 5 && is_constant(i[4])));
        // The store is the first statement of the entry point.
        let at = made.iter().position(|i| op(i) == STORE).unwrap();
        assert!(op(made[at - 1]) == VARIABLE && op(made[at + 1]) == LOOP_MERGE);
        assert!(made[at][1] == shared[0][2] && is_constant(made[at][2]));
    }
}
