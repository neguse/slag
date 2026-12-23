#!/usr/bin/env python3
"""Writes crates/slag-emit/src/spirv/{grammar,names}.rs from the grammar files that Khronos publishes.

Usage: python3 tools/spirv_tables.py

The grammar files are in tools/spirv-grammar. They come from https://github.com/KhronosGroup/SPIRV-Headers.
"""
import json
import os
import re

HERE = os.path.dirname(os.path.abspath(__file__))
GRAMMAR = os.path.join(HERE, "spirv-grammar")
OUT = os.path.join(HERE, "..", "crates", "slag-emit", "src", "spirv")

# The sets of extended instructions: the file, the text of OpExtInstImport, and whether any later version has the same start.
SETS = [
    ("glsl.std.450", "GLSL.std.450", False),
    ("nonsemantic.shader.debuginfo.100", "NonSemantic.Shader.DebugInfo.", True),
    ("nonsemantic.debugprintf", "NonSemantic.DebugPrintf", False),
    ("nonsemantic.graph.debuginfo", "NonSemantic.Graph.DebugInfo.", True),
    ("nonsemantic.clspvreflection", "NonSemantic.ClspvReflection.", True),
    ("nonsemantic.vkspreflection", "NonSemantic.VkspReflection.", True),
    ("opencl.std.100", "OpenCL.std", False),
    ("opencl.debuginfo.100", "OpenCL.DebugInfo.100", False),
    ("debuginfo", "DebugInfo", False),
    ("spv-amd-gcn-shader", "SPV_AMD_gcn_shader", False),
    ("spv-amd-shader-ballot", "SPV_AMD_shader_ballot", False),
    ("spv-amd-shader-explicit-vertex-parameter", "SPV_AMD_shader_explicit_vertex_parameter", False),
    ("spv-amd-shader-trinary-minmax", "SPV_AMD_shader_trinary_minmax", False),
    ("tosa.001000.1", "TOSA.001000.1", False),
    ("arm.motion-engine.100", "Arm.MotionEngine.100", False),
    ("arm.experimental-ml-operations", "Arm.ExperimentalMLOperations.", True),
]

# Kinds that the reader has to know by name. They get the first numbers.
KNOWN = [
    "IdResultType", "IdResult", "IdRef", "IdScope", "IdMemorySemantics",
    "LiteralInteger", "LiteralFloat", "LiteralString",
    "LiteralContextDependentNumber", "LiteralExtInstInteger", "LiteralSpecConstantOpInteger",
    "PairIdRefIdRef", "PairIdRefLiteralInteger", "PairLiteralIntegerIdRef",
    "StorageClass", "BuiltIn", "Capability",
]

# Kinds whose numbers the emitter needs.
CONSTANTS = [
    "Capability", "StorageClass", "Decoration", "BuiltIn", "ExecutionModel", "ExecutionMode", "Dim", "ImageFormat",
    "ImageOperands", "MemoryAccess", "MemorySemantics", "Scope", "GroupOperation", "SelectionControl", "LoopControl",
    "FunctionControl", "FPEncoding",
]

OPTIONAL, MANY = 0xFE, 0xFF

LICENSE = """\
// Made by tools/spirv_tables.py. Change that script instead of this file.
//
// The data comes from the SPIR-V grammar, which has this license:
//
// Copyright (c) 2014-2024 The Khronos Group Inc.
//
// Permission is hereby granted, free of charge, to any person obtaining a
// copy of this software and/or associated documentation files (the
// "Materials"), to deal in the Materials without restriction, including
// without limitation the rights to use, copy, modify, merge, publish,
// distribute, sublicense, and/or sell copies of the Materials, and to
// permit persons to whom the Materials are furnished to do so, subject to
// the following conditions:
//
// The above copyright notice and this permission notice shall be included
// in all copies or substantial portions of the Materials.
//
// MODIFICATIONS TO THIS FILE MAY MEAN IT NO LONGER ACCURATELY REFLECTS
// KHRONOS STANDARDS. THE UNMODIFIED, NORMATIVE VERSIONS OF KHRONOS
// SPECIFICATIONS AND HEADER INFORMATION ARE LOCATED AT
//    https://www.khronos.org/registry/
//
// THE MATERIALS ARE PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND,
// EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF
// MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT.
// IN NO EVENT SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY
// CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION OF CONTRACT,
// TORT OR OTHERWISE, ARISING FROM, OUT OF OR IN CONNECTION WITH THE
// MATERIALS OR THE USE OR OTHER DEALINGS IN THE MATERIALS.
"""


def load(name):
    with open(os.path.join(GRAMMAR, name), encoding="utf-8") as f:
        return json.load(f)


def number(v):
    return int(v, 0) if isinstance(v, str) else v


class Text:
    """All names in one string. Each ends with a line break, so a name can also be the end of a longer one."""

    def __init__(self):
        self.wanted = set()

    def add(self, s):
        self.wanted.add(s)

    def finish(self):
        self.blob = ""
        for s in sorted(self.wanted, key=lambda s: (-len(s), s)):
            if s + "\n" not in self.blob:
                self.blob += s + "\n"
        assert len(self.blob) < 1 << 16

    def at(self, s):
        return self.blob.index(s + "\n")


class Patterns:
    """The operands that follow a word. Equal lists are stored once."""

    def __init__(self):
        self.data = [0]
        self.found = {(): 0}

    def add(self, items):
        items = tuple(items)
        if items not in self.found:
            self.found[items] = len(self.data)
            self.data += [len(items), *items]
        return self.found[items]


def main():
    core = load("spirv.core.grammar.json")
    sets = [(load(f"extinst.{f}.grammar.json"), name, prefix) for f, name, prefix in SETS]
    kinds = {k["kind"]: k for k in core["operand_kinds"]}
    # Every set of debug information has its own version of the same kinds, so their names get the number of the set.
    for i, (g, _, _) in enumerate(sets):
        used = {o["kind"] for inst in g["instructions"] for o in inst.get("operands", [])}
        own = {k["kind"]: k for k in g.get("operand_kinds", []) if k["kind"] in used}
        for name, k in own.items():
            kinds[f"{name}{i}"] = k
        for inst in g["instructions"]:
            for o in inst.get("operands", []):
                if o["kind"] in own:
                    o["kind"] += str(i)
    order = KNOWN + sorted(k for k in kinds if k not in KNOWN)
    index = {k: i for i, k in enumerate(order)}
    assert len(order) < OPTIONAL

    text, patterns = Text(), Patterns()

    def operands(item):
        out = []
        for o in item.get("operands", []) + item.get("parameters", []):
            q = o.get("quantifier", "")
            out += {"": [], "?": [OPTIONAL], "*": [MANY]}[q] + [index[o["kind"]]]
        return patterns.add(out)

    def rows(items):
        """Of several names for one number, the first is the one that is printed."""
        out = {}
        for value, name, item in items:
            if value not in out:
                text.add(name)
                out[value] = (name, operands(item))
        return sorted((v, *r) for v, r in out.items())

    ops = rows((i["opcode"], i["opname"][2:], i) for i in core["instructions"])
    enums = []
    for k in order:
        kind = kinds[k]
        mask = kind["category"] == "BitEnum"
        items = [(number(e["value"]), e["enumerant"], e) for e in kind.get("enumerants", [])]
        if mask:
            # Names for several bits at once are only a shorter way to write them.
            items = [(v, n, e) for v, n, e in items if v & (v - 1) == 0]
        enums.append((k, mask, rows(items)))
    exts = [(name, prefix, rows((i["opcode"], i["opname"], i) for i in g["instructions"])) for g, name, prefix in sets]
    for name, _, _ in exts:
        text.add(name)

    # The version a capability became part of, and the extension that offers it earlier.
    caps = []
    for e in kinds["Capability"]["enumerants"]:
        v = e.get("version", "None")
        version = 0xFF if v == "None" else int(v.replace(".", ""))
        ext = next((x for x in e.get("extensions", []) if not x.startswith("SPV_NV")), "")
        ext = ext or next(iter(e.get("extensions", [])), "")
        text.add(ext)
        caps.append((number(e["value"]), version, ext))
    caps.sort()
    text.finish()

    def table(name, doc, ty, items):
        lines, line = [], "   "
        for i in items:
            s = " " + (str(i) if not isinstance(i, tuple) else "(" + ", ".join(map(str, i)) + ")") + ","
            if len(line) + len(s) > 140:
                lines.append(line)
                line = "   "
            line += s
        lines.append(line)
        body = "\n".join(lines)
        return f"/// {doc}\n#[rustfmt::skip]\npub static {name}: [{ty}; {len(items)}] = [\n{body}\n];\n"

    flat, ranges = [], []
    for _, mask, r in enums:
        ranges.append((len(flat), len(flat) + len(r), str(mask).lower()))
        flat += r
    ext_flat, ext_ranges = [], []
    for name, prefix, r in exts:
        ext_ranges.append((text.at(name), str(prefix).lower(), len(ext_flat), len(ext_flat) + len(r)))
        ext_flat += r
    row = lambda r: (r[0], text.at(r[1]), r[2])
    out = [
        LICENSE,
        "//! What spirv-dis and spirv-as know about SPIR-V, as tables.\n",
        "/// Every name, each followed by a line break. Other tables refer to a name by where it starts.",
        "#[rustfmt::skip]",
        "pub static NAMES: &str = \"\\",
    ]
    names = text.blob.split("\n")[:-1]
    line = ""
    for n in names:
        if len(line) + len(n) + 2 > 140:
            out.append(line + "\\")
            line = ""
        line += n + "\\n"
    out.append(line + "\";\n")
    out.append(table("PATTERNS", "Lists of operands: the length, then the kinds. `OPTIONAL` and `MANY` stand before the kind they concern.",
                     "u8", patterns.data))
    out.append(table("OPS", "Number, name and operands of the instructions, by number.", "(u32, u16, u16)", [row(r) for r in ops]))
    out.append(table("ENUMS", "Number, name and operands of the values of all kinds.",
                     "(u32, u16, u16)", [row(r) for r in flat]))
    out.append(table("KINDS", "For each kind of operand, its part of `ENUMS` and whether it is a mask.", "(u16, u16, bool)", ranges))
    out.append(table("EXTS", "Number, name and operands of the instructions of all extended sets.", "(u32, u16, u16)", [row(r) for r in ext_flat]))
    out.append(table("SETS", "For each extended set its name, whether the name is only the start, and its part of `EXTS`.",
                     "(u16, bool, u16, u16)", ext_ranges))
    out.append(table("CAPABILITIES", "Number of a capability, the version it became part of (255 for none), and the extension that offers it before.",
                     "(u16, u8, u16)", [(v, ver, text.at(e)) for v, ver, e in caps]))
    out.append(f"pub const OPTIONAL: u8 = {OPTIONAL};\npub const MANY: u8 = {MANY};\n")
    out.append("/// The kinds that need more than a look into the tables.")
    out.append("#[allow(non_upper_case_globals)]\npub mod kind {")
    out += [f"    pub const {k}: u8 = {index[k]};" for k in KNOWN]
    out.append("}")
    with open(os.path.join(OUT, "grammar.rs"), "w", encoding="utf-8") as f:
        f.write("\n".join(out) + "\n")

    out = [LICENSE, "//! The numbers of SPIR-V under the names of the specification.\n#![allow(non_upper_case_globals, dead_code)]\n"]

    def module(name, ty, items):
        out.append(f"pub mod {name} {{")
        for n, v in items:
            out.append(f"    pub const {n}: {ty} = {v};")
        out.append("}\n")

    vendor = ("INTEL", "ALTERA", "AMDX", "ARM", "QCOM")
    module("op", "u16", [(i["opname"][2:], i["opcode"]) for i in core["instructions"] if not i["opname"].endswith(vendor)])
    for k in CONSTANTS:
        items = [(e["enumerant"], number(e["value"])) for e in kinds[k]["enumerants"] if not e["enumerant"].endswith(vendor)]
        items = [(("_" + n) if n[0].isdigit() else n, v) for n, v in items]
        module(snake(k), "u32", items)
    for f, name in (("glsl.std.450", "glsl"), ("nonsemantic.shader.debuginfo.100", "debug")):
        g = load(f"extinst.{f}.grammar.json")
        module(name, "u32", [(i["opname"], i["opcode"]) for i in g["instructions"]])
    while out[-1].endswith("\n"):
        out[-1] = out[-1][:-1]
    with open(os.path.join(OUT, "names.rs"), "w", encoding="utf-8") as f:
        f.write("\n".join(out) + "\n")


def snake(s):
    """BuiltIn becomes built_in, and FPEncoding fp_encoding."""
    return re.sub(r"(?<=[a-z])(?=[A-Z])|(?<=[A-Z])(?=[A-Z][a-z])", "_", s).lower()


if __name__ == "__main__":
    main()
