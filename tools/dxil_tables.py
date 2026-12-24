#!/usr/bin/env python3
"""Writes crates/slag-emit/src/dxil/table.rs from the description of DXIL in the sources of DirectXShaderCompiler.

Usage: python3 -I tools/dxil_tables.py PATH-OF-DirectXShaderCompiler

The operations come from utils/hct/hctdb.py. That checkout is only read.
"""
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
OUT = os.path.join(HERE, "..", "crates", "slag-emit", "src", "dxil", "table.rs")

# One letter for each type that an operand can have. `ops.rs` turns the letters into types.
TYPES = {
    "v": "v", "i1": "b", "i8": "c", "u8": "c", "i16": "s", "i32": "i", "u32": "i", "i64": "l", "h": "h", "f": "f",
    "d": "d", "pf32": "p", "$o": "o", "$r": "R", "$cb": "C", "$o_i1": "B", "$o_i32": "I", "res": "H", "resbind": "G",
    "resproperty": "P", "dims": "D", "splitdouble": "S", "twoi32": "2", "fouri32": "4", "i32c": "Y", "SamplePos": "M",
    "$vec4": "V", "$vec9": "9", "$udt": "o", "hit_object": "O",
    "nodehandle": "N", "noderecordhandle": "W", "nodeproperty": "n", "noderecordproperty": "w",
}
# Types that only cooperative operations have.
OTHER = "?"

ATTRIBUTES = {"": "None", "rn": "ReadNone", "ro": "ReadOnly", "nd": "NoDuplicate", "nr": "NoReturn", "amo": "ArgMemOnly"}
STAGES = [
    "vertex", "pixel", "geometry", "hull", "domain", "compute", "amplification", "mesh", "library", "node",
    "raygeneration", "intersection", "anyhit", "closesthit", "miss", "callable",
]
# Class names that do not follow the rule "the same with a small first letter".
LOWER = {"CBufferLoad": "cbufferLoad", "CBufferLoadLegacy": "cbufferLoadLegacy", "GSInstanceID": "gsInstanceID"}

HEADER = """\
// Made by tools/dxil_tables.py. Change that script instead of this file.
//
// The data comes from https://github.com/microsoft/DirectXShaderCompiler, which has this license:
//
// University of Illinois/NCSA
// Open Source License
//
// Copyright (c) 2003-2015 University of Illinois at Urbana-Champaign.
// Copyright (c) Microsoft Corporation.
// All rights reserved.
//
// Permission is hereby granted, free of charge, to any person obtaining a copy of
// this software and associated documentation files (the "Software"), to deal with
// the Software without restriction, including without limitation the rights to
// use, copy, modify, merge, publish, distribute, sublicense, and/or sell copies
// of the Software, and to permit persons to whom the Software is furnished to do
// so, subject to the following conditions:
//
//     * Redistributions of source code must retain the above copyright notice,
//       this list of conditions and the following disclaimers.
//
//     * Redistributions in binary form must reproduce the above copyright notice,
//       this list of conditions and the following disclaimers in the
//       documentation and/or other materials provided with the distribution.
//
//     * Neither the names of the LLVM Team, University of Illinois at
//       Urbana-Champaign, nor the names of its contributors may be used to
//       endorse or promote products derived from this Software without specific
//       prior written permission.
//
// THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
// IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY, FITNESS
// FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT.  IN NO EVENT SHALL THE
// CONTRIBUTORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
// LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
// OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS WITH THE
// SOFTWARE.
"""


def load(path):
    # The checkout belongs to someone else, so Python must not leave its compiled files there.
    sys.dont_write_bytecode = True
    sys.path.insert(0, os.path.join(path, "utils", "hct"))
    import hctdb

    return hctdb.db_dxil()


def main():
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    db = load(sys.argv[1])
    # Later tables hold experimental operations, whose numbers do not fit in 16 bits.
    ops = sorted((i for i in db.get_dxil_ops() if i.dxil_opid < 1 << 16), key=lambda i: i.dxil_opid)
    assert [i.dxil_opid for i in ops] == list(range(len(ops))), "the numbers must be the indices of the table"
    while ops[-1].is_reserved:
        ops.pop()
    names, rows = [], []
    for i in ops:
        if i.is_reserved:
            rows.append('    row("", "", "v", "v", "", Attr::None, 0, 0),')
            continue
        cls = LOWER.get(i.dxil_class, i.dxil_class[:1].lower() + i.dxil_class[1:])
        types = "".join(TYPES.get(o.llvm_type, OTHER) for o in i.ops if o.name != "opcode")
        params = ",".join(o.name for o in i.ops[1:] if o.name != "opcode")
        stages = 0
        for s in i.shader_stages:
            if s in STAGES:
                stages |= 1 << STAGES.index(s)
        major, minor = i.shader_model
        assert major == 6
        names.append(f"    pub const {upper(i.name)}: u16 = {i.dxil_opid};")
        rows.append(
            f'    row("{i.name}", "{cls}", "{i.oload_types}", "{types}", "{params}",'
            f" Attr::{ATTRIBUTES[i.fn_attr]}, {minor}, {stages:#x}),"
        )
    stage_names = [f"    pub const {s.upper()}: u16 = {1 << n:#x};" for n, s in enumerate(STAGES)]
    text = HEADER + "\n" + "\n".join(
        [
            "/// What the operations read and write, as the attributes of their declarations say it.",
            "#[derive(Clone, Copy, PartialEq, Eq, Debug)]",
            "pub enum Attr {",
            *(f"    {a}," for a in ATTRIBUTES.values()),
            "}",
            "",
            "/// One operation of `dx.op`.",
            "pub struct Row {",
            "    /// Empty for a number without an operation.",
            "    pub name: &'static str,",
            "    /// The part of the function's name behind `dx.op.`.",
            "    pub class: &'static str,",
            "    /// A letter for each type the operation exists for, and behind `<` for each type its vectors can have.",
            "    pub overloads: &'static str,",
            "    /// A letter for the result and for each parameter behind the number of the operation.",
            "    pub types: &'static str,",
            "    /// The names of those parameters.",
            "    pub params: &'static str,",
            "    pub attr: Attr,",
            "    /// The first shader model 6 that has the operation.",
            "    pub minor: u8,",
            "    /// Bits of `stage`. None means every stage.",
            "    pub stages: u16,",
            "}",
            "",
            "#[allow(clippy::too_many_arguments)]",
            "const fn row(",
            "    name: &'static str,",
            "    class: &'static str,",
            "    overloads: &'static str,",
            "    types: &'static str,",
            "    params: &'static str,",
            "    attr: Attr,",
            "    minor: u8,",
            "    stages: u16,",
            ") -> Row {",
            "    Row { name, class, overloads, types, params, attr, minor, stages }",
            "}",
            "",
            "/// The bits of `Row::stages`.",
            "#[allow(dead_code)]",
            "pub mod stage {",
            *stage_names,
            "}",
            "",
            "/// The numbers of the operations.",
            "#[allow(dead_code)]",
            "pub mod op {",
            *names,
            "}",
            "",
            "/// Every operation, by its number.",
            "#[rustfmt::skip]",
            "pub static OPS: &[Row] = &[",
            *rows,
            "];",
            "",
        ]
    )
    with open(OUT, "w", encoding="utf-8") as f:
        f.write(text)


def upper(name):
    """`CBufferLoadLegacy` as `CBUFFER_LOAD_LEGACY`: words get an underscore, runs of capitals stay together."""
    out = ""
    for n, c in enumerate(name):
        before = name[n - 1] if n else ""
        after = name[n + 1] if n + 1 < len(name) else ""
        if c.isupper() and n and (before.islower() or (before.isdigit() and after.islower()) or (before.isupper() and after.islower())):
            out += "_"
        out += c.upper()
    return out.replace("C_BUFFER", "CBUFFER").replace("I_MAD", "IMAD").replace("U_MAD", "UMAD").replace("F_MAD", "FMAD").replace("NA_N", "NAN")


if __name__ == "__main__":
    main()
