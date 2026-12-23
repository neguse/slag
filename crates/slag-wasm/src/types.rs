//! The names that things have in JavaScript, and their types for TypeScript.

use slag_capi::INTERFACE;
use slag_capi::decl::{Constants, Field, Item, Record, Type};

/// `search_paths` becomes `searchPaths`.
pub fn name_of_field(name: &str) -> String {
    let mut out = String::new();
    let mut parts = name.trim_start_matches("r#").split('_');
    out.push_str(parts.next().unwrap_or(""));
    for p in parts {
        out.push_str(&p[..1].to_uppercase());
        out.push_str(&p[1..]);
    }
    out
}

/// `slag_target_desc` becomes `TargetDesc`.
fn name_of_type(name: &str) -> String {
    let name = name_of_field(&name.replacen("slag_", "x_", 1));
    name[1..].to_string()
}

/// The words for constants: `SLAG_STAGE_VERTEX` becomes `vertex`, because all stages start with the same words.
pub fn values(c: &Constants) -> Vec<(String, i64)> {
    let words = |n: &str| n.split('_').map(str::to_string).collect::<Vec<_>>();
    let all: Vec<Vec<String>> = c.values.iter().map(|(i, _)| words(i.name)).collect();
    let shared = (0..)
        .take_while(|&i| all.iter().all(|w| w.len() > i + 1 && w[i] == all[0][i]))
        .count();
    let rest = all.iter().map(|w| w[shared..].join("_").to_lowercase());
    rest.zip(c.values).map(|(n, v)| (n, v.1)).collect()
}

/// Records that the host fills in, so that everything can be left out.
fn is_input(r: &Record) -> bool {
    let n = r.item.name;
    n.ends_with("_desc") || ["slag_request", "slag_input", "slag_define", "slag_shift"].contains(&n)
}

/// How a field is related to the one before it.
fn count_of(before: Option<&Field>, f: &Field) -> bool {
    let is_pointer = before.is_some_and(|b| matches!(b.ty, Type::Pointer { .. }));
    let n = f.item.name;
    is_pointer && (n.ends_with("_count") || n == "output_size")
}

fn type_of(f: &Field, next: Option<&Field>, is_input: bool) -> String {
    let has_count = next.is_some_and(|n| count_of(Some(f), n));
    let named = |n: &str| match n {
        "slag_str" => "string".to_string(),
        "slag_bytes" if is_input => "string | ArrayBuffer | ArrayBufferView".into(),
        "slag_bytes" => "Uint8Array".into(),
        "slag_bool" => "boolean".into(),
        n if n.starts_with("slag_") => name_of_type(n),
        _ => "number".into(),
    };
    match &f.ty {
        Type::Named(n) => named(n),
        Type::Array(Type::Named(n), len) => {
            let one = named(n);
            format!("[{}]", vec![one; *len].join(", "))
        }
        Type::Pointer {
            is_const: false, ..
        } => "ArrayBufferView".into(),
        Type::Pointer { to, .. } => {
            let one = match to {
                Type::Pointer {
                    to: Type::Named(n), ..
                }
                | Type::Named(n) => named(n),
                t => unreachable!("no field has the type {t:?}"),
            };
            match has_count {
                true => format!("{one}[]"),
                false => format!("{one} | null"),
            }
        }
        t => unreachable!("no field has the type {t:?}"),
    }
}

/// Replaces the names of C in a comment by those of JavaScript.
fn in_javascript(line: &str) -> String {
    let word = |w: &str| {
        let constant = INTERFACE.constants.iter().find_map(|c| {
            let at = c.values.iter().position(|(i, _)| i.name == w)?;
            Some(values(c)[at].0.clone())
        });
        let function = |p| w.strip_prefix(p).map(name_of_field);
        let mut fields = INTERFACE.records.iter().flat_map(|r| r.fields);
        match constant {
            Some(c) => c,
            None if w == "SLAG_UNBOUNDED" => "Infinity".into(),
            None if w.starts_with("SLAG_") => w[5..].into(),
            None if w == "output_size" => "output".into(),
            None if fields.any(|f| f.item.name == w) => name_of_field(w),
            None => function("slag_result_")
                .or(function("slag_"))
                .unwrap_or(w.into()),
        }
    };
    let parts = line.trim().split('`').enumerate();
    let parts = parts.map(|(i, p)| match i % 2 {
        1 => format!("`{}`", word(p)),
        _ => p.replace("NULL", "`null`"),
    });
    parts.collect()
}

fn lines(item: Item) -> Vec<String> {
    item.about.iter().map(|l| in_javascript(l)).collect()
}

fn comment(out: &mut String, indent: &str, lines: &[String]) {
    match lines {
        [] => {}
        [one] => out.push_str(&format!("{indent}/** {one} */\n")),
        all => {
            let text = all.join(&format!("\n{indent} * "));
            out.push_str(&format!("{indent}/**\n{indent} * {text}\n{indent} */\n"));
        }
    }
}

/// The part of `slag.d.ts` that describes requests and results.
pub fn typescript() -> String {
    let mut out =
        String::from("// This file is made from the source of slag. Do not change it by hand.\n\n");
    for c in INTERFACE.constants {
        if c.item.name == "slag_bool" {
            continue;
        }
        let values = values(c);
        let mut about = lines(c.item);
        for ((name, _), (item, _)) in values.iter().zip(c.values) {
            if !item.about.is_empty() {
                about.push(format!("- `{name}`: {}", lines(*item).join(" ")));
            }
        }
        comment(&mut out, "", &about);
        let all: Vec<String> = values.iter().map(|(n, _)| format!("\"{n}\"")).collect();
        let name = name_of_type(c.item.name);
        out.push_str(&format!(
            "export type {name} =\n\t| {};\n\n",
            all.join("\n\t| ")
        ));
    }
    for r in INTERFACE.records {
        if ["slag_str", "slag_bytes"].contains(&r.item.name) {
            continue;
        }
        let is_input = is_input(r);
        comment(&mut out, "", &lines(r.item));
        out.push_str(&format!(
            "export interface {} {{\n",
            name_of_type(r.item.name)
        ));
        for (i, f) in r.fields.iter().enumerate() {
            let before = i.checked_sub(1).map(|i| &r.fields[i]);
            if f.item.name == "size" || count_of(before, f) {
                continue;
            }
            comment(&mut out, "\t", &lines(f.item));
            let ty = type_of(f, r.fields.get(i + 1), is_input);
            let mark = if is_input { "?" } else { "" };
            out.push_str(&format!("\t{}{mark}: {ty};\n", name_of_field(f.item.name)));
        }
        out.push_str("}\n\n");
    }
    out
}
