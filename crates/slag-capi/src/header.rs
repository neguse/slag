//! Writes `slag.h`.

use crate::INTERFACE;
use crate::decl::{Item, Type};

const START: &str = "\
/* The C interface of slag, which compiles Slang shaders.

   This file is made from the source of slag. Do not change it by hand.

   A host creates a session, provides sources, and calls 'slag_compile' with a request.
   slag never reads files and never calls the host. If a source is missing, the result says which one, and the host calls again.

   Set all structs to zero before you fill them in, and set 'size' to the size of the struct. Zero always means the default.
   Structs with a 'size' can grow in later versions. The others never change.
   Everything that a function takes is copied before it returns. */
#ifndef SLAG_H
#define SLAG_H

#include <stddef.h>
#include <stdint.h>
#include <string.h>

#ifdef __cplusplus
extern \"C\" {
#endif

/* A set of numbers with names. Swift gets a type for it, and in C and C++ it goes with every integer. */
#ifdef __swift__
#define SLAG_ENUM(type, name) typedef enum name : type name; enum name : type
#else
#define SLAG_ENUM(type, name) typedef type name; enum
#endif

/* A size that only the host knows. */
#define SLAG_UNBOUNDED UINT64_MAX
/* Instead of the number of a descriptor set. */
#define SLAG_ALL_SETS UINT32_MAX

";

const END: &str = "\
/* Text that ends with a NUL byte. */
static inline slag_str slag_text(const char* text) {
	slag_str out;
	out.data = text;
	out.size = text ? strlen(text) : 0;
	return out;
}

#ifdef __cplusplus
}
#endif

#endif
";

/// The declaration of something with this type. The name may already have a star before it or brackets after it.
fn declare(ty: &Type, name: &str) -> String {
    let join = |before: &str| match name.chars().next() {
        // The stars stand at the type, and not at the name.
        None | Some('*') => format!("{before}{name}"),
        _ => format!("{before} {name}"),
    };
    match *ty {
        Type::Named(n) => join(n),
        Type::Array(of, len) => declare(of, &format!("{name}[{len}]")),
        Type::Pointer { to, is_const } => match (is_const, to) {
            (false, _) => declare(to, &join("*")),
            (true, Type::Pointer { .. }) => declare(to, &join("const*")),
            (true, _) => format!("const {}", declare(to, &join("*"))),
        },
    }
}

/// `type` is a word of Rust but not of C.
fn plain(name: &str) -> &str {
    name.trim_start_matches("r#")
}

fn comment(out: &mut String, indent: &str, item: Item) {
    if !item.about.is_empty() {
        let lines: Vec<&str> = item.about.iter().map(|l| l.trim()).collect();
        let text = lines.join(&format!("\n{indent}   ")).replace('`', "'");
        out.push_str(&format!("{indent}/* {text} */\n"));
    }
}

/// The whole header.
pub fn header() -> String {
    let mut out = START.to_string();
    for c in INTERFACE.constants {
        comment(&mut out, "", c.item);
        out.push_str(&format!(
            "SLAG_ENUM({}, {}) {{\n",
            declare(&c.ty, ""),
            c.item.name
        ));
        for (value, number) in c.values {
            comment(&mut out, "\t", *value);
            out.push_str(&format!("\t{} = {number},\n", value.name));
        }
        out.push_str("};\n\n");
    }
    for o in INTERFACE.objects {
        comment(&mut out, "", *o);
        out.push_str(&format!("typedef struct {0} {0};\n\n", o.name));
    }
    // Structs can point to each other, so their names come first.
    for r in INTERFACE.records {
        out.push_str(&format!("typedef struct {0} {0};\n", r.item.name));
    }
    out.push('\n');
    for r in INTERFACE.records {
        comment(&mut out, "", r.item);
        out.push_str(&format!("struct {} {{\n", r.item.name));
        for f in r.fields {
            comment(&mut out, "\t", f.item);
            out.push_str(&format!("\t{};\n", declare(&f.ty, plain(f.item.name))));
        }
        out.push_str("};\n\n");
    }
    for f in INTERFACE.functions {
        comment(&mut out, "", f.item);
        let arguments: Vec<String> = f.arguments.iter().map(|(n, t)| declare(t, n)).collect();
        let arguments = match arguments.is_empty() {
            true => "void".to_string(),
            false => arguments.join(", "),
        };
        let result = f.result.first().unwrap_or(&Type::Named("void"));
        let call = format!("{}({arguments})", f.item.name);
        out.push_str(&format!("{};\n\n", declare(result, &call)));
    }
    out.push_str(END);
    out
}
