//! Writes `slag.h`.

use crate::types;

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

/// The whole header.
pub fn header() -> String {
    let mut out = START.to_string();
    types::constants(&mut out);
    crate::opaque_types(&mut out);
    types::record_names(&mut out);
    types::records(&mut out);
    crate::functions(&mut out);
    out.push_str(END);
    out
}
