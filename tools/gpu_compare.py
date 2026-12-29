"""Runs shaders on this machine's GPU with the code of slag and with the code of upstream's compiler, and compares results and speed.

    python3 tools/gpu_compare.py --root FOLDER --slangc PATH --metal-run PATH --out FOLDER [--slagc PATH] [--naga PATH] [--target NAME ...] [--only TEXT] [COLLECTION ...]

The collections are those of `tools/shader_collections.py`, or paths of files like theirs. `--metal-run` is the program of `tools/metal-run.m`.
Each shader gets made-up inputs that follow the reflection of upstream's compiler: noise in the textures, small numbers in the buffers, and sizes where a name asks for one.
The same inputs go to both programs. A kernel covers a square of threads, a fragment shader fills a square, and a vertex shader runs as a kernel for many vertices.
With `--target spirv` or `--target wgsl`, naga's command line turns the code of both compilers into MSL first. It has to be on the path, or `--naga` names it.
SPIR-V also needs `spirv-opt` on the path. It only splits combined textures and samplers, which naga does not know.
The guard against loops without an end that naga adds is taken out again, because it hides how fast a loop is.

Before anything else both programs run once while Metal checks every access. A program that leaves its buffers could stop the GPU for everybody, so it runs no further.
Results count as the same when all bits agree, or when they agree once the Metal compiler has to round as the program says. Then only that compiler's freedom made the difference.
An output that the source never sets is zero in slag's code and anything in upstream's. When results differ, the variables of upstream's code start as zero, too, and both are compared again.
Other differences between floating-point numbers are given as the largest error, relative to the number or to 1 if that is larger.
For the speed, both programs and a second copy of upstream's take turns in one process. The copy shows the noise. A shader is slower or faster when the median of the ratios leaves both 2% and the noise, and does so again in a longer measurement.
When slag's code is slower, upstream's also runs with the tests of its loops turned around, and slag's with a wish to inline its functions first. Both are the same work as before. If one of them makes up for the difference, the shader depends on spelling: the order that the Metal compiler finds decides, and no instruction of slag.
`--out` gets a table for each collection and target, and a folder for each shader with the code and the plans of its runs.
The exit code is 1 when a result differs or a shader is slower.
"""

import argparse
import array
import collections
import concurrent.futures
import itertools
import json
import math
import os
import pathlib
import random
import re
import shutil
import statistics
import struct
import subprocess
import sys
import zlib

import shader_collections
import validate

# The square of threads or pixels. A shader that needs more than this many microseconds for the small one gets no larger one.
SIDE, SMALL_SIDE, LONG = 256, 64, 1000
VERTICES = SIDE * SIDE
# The elements of every buffer, so that a number that a shader reads there can be a place in another one.
ELEMENTS = VERTICES
# What the shader reads again and again from the start of the elements.
PATTERN = 256
# The bytes that one buffer may have. A test can have elements of gigabytes, and then the system would stop this tool.
LARGEST = 1 << 30
# The last numbers that Metal has for buffers.
SIZES, WRITTEN = 29, 30
# How far results may be apart, relative to the number or to 1.
CLOSE = 1e-4
SPELLING = "depends on spelling"
# Files with shaders that keep the GPU from others. The first two stop it on purpose, and the third counts up to a number that it reads.
HANGS = ("crash_aftermath", "AftermathTests", "headless")
# The test at the start of a loop as upstream writes it, and the start of a function that is no entry point.
LOOP_TEST = re.compile(r"\bif\(([^\n]*)\)(\s*(?:#line[^\n]*\s*)*)\{\s*\}\s*(?:#line[^\n]*\s*)*else\b")
FUNCTION = re.compile(r"(?m)^((?!struct |template)[A-Za-z_][\w:<>, ]*[ &*]+\w+\([^;{}\[]*\)\s*\{)")

# A variable without a value in upstream's MSL. The context holds the outputs of GLSL, too.
UNSET = re.compile(r"(?m)^(\s*thread [\w:<>, ()]+ \w+);$")
# The lines with which naga ends every loop after 2 to the power of 64 rounds.
LOOP_GUARD = re.compile(r"(?m)^ *(?:uint2 loop_bound\w* = |if \(metal::all\(loop_bound\w* == |loop_bound\w* -= )[^\n]*\n")

SCALARS = {
    "bool": "u", "int8": "b", "uint8": "B", "int16": "h", "uint16": "H", "float16": "e", "int32": "i", "uint32": "I", "float32": "f",
    "int64": "q", "uint64": "Q", "float64": "d", "intptr": "q", "uintptr": "Q",
}
IGNORE = "-ignore-capabilities"
# A function without a body, whose braces stand at the start of the line in upstream's MSL and WGSL.
EMPTY = re.compile(r"(?m)^\{\n(?:\s*\n|#line[^\n]*\n)*\}")
CLASSES = {"b": "constantBuffer", "t": "shaderResource", "s": "samplerState"}
IS_EXTENT = re.compile(r"size|resolution|dim|extent|width|height|viewport|screen|stride|pitch", re.IGNORECASE)
IS_INVERSE = re.compile(r"inv|rcp|texel|recip|pixelsize", re.IGNORECASE)
IS_COUNT = re.compile(r"count|num|samples|steps|iterations|bounces|levels|length", re.IGNORECASE)
IS_OF_THREADS = re.compile(r"particle|vertex|vertices|element|instance|object|item|draw|point|triangle", re.IGNORECASE)


class Unsupported(Exception):
    """The reason why this tool cannot run a shader."""


def size_of(layout, kind="uniform"):
    return next((s["value"] for s in layout.get("sizes", []) if s["kind"] == kind), 0)


def stride_of(layout):
    size = next((s for s in layout.get("sizes", []) if s["kind"] == "uniform"), {"value": 0})
    if not isinstance(size["value"], int):
        raise Unsupported("a type without a size")
    align = size.get("alignment", 1)
    return (size["value"] + align - 1) // align * align


def places(variable):
    return variable.get("bindings") or ([variable["binding"]] if "binding" in variable else [])


def index_of(variable, kind, key="index"):
    return next((p[key] for p in places(variable) if p.get("kind") == kind and key in p), None)


class Place:
    """Where a value is: in a block of memory, or at a number among the arguments."""

    def __init__(self, block, offset=0, slots=None, space=0, element=0, name="", starts=None):
        self.block, self.offset, self.slots, self.space, self.element, self.name = block, offset, slots or {}, space, element, name
        # The first number of each kind, for a variable that has one.
        self.starts = starts or {}

    def moved(self, **more):
        return Place(**{**self.__dict__, **more})

    def into(self, variable):
        """The place of a member, or nothing for one that varies from thread to thread."""
        kinds = {p.get("kind") for p in places(variable)}
        if not kinds - {"varyingInput", "varyingOutput"}:
            return None
        slots = dict(self.slots)
        for p in places(variable):
            if "index" in p:
                slots[p["kind"]] = slots.get(p["kind"], self.starts.get(p["kind"], 0)) + p["index"]
        space = self.space + next((p.get("space", 0) for p in places(variable)), 0)
        return self.moved(
            offset=self.offset + (index_of(variable, "uniform", "offset") or 0), slots=slots, space=space, name=f"{self.name}.{variable.get('name', '')}"
        )


class Inputs:
    """Makes everything that a shader reads and writes, as lines of a plan."""

    def __init__(self, target, reflection, types, depth_names, folder):
        self.is_metal, self.is_wgsl = target == "metal", target == "wgsl"
        # What the names mean that the reflection gives to the targets of pointers.
        self.types = types
        self.depth_names, self.folder = depth_names, folder
        self.lines, self.links = [], []
        # The bytes of each block, the resources by their numbers, and the outputs with the kinds of numbers in their elements.
        self.blocks, self.bound, self.outputs = {}, {}, []
        self.made = 0
        entry = reflection["entryPoints"][0]
        globals_, locals_ = Place("globals"), Place("locals")
        self.blocks = {"globals": bytearray(), "locals": bytearray()}
        # The numbers of the entry point begin after those of the global parameters.
        for v in [*reflection["parameters"], reflection.get("globalScope", {})]:
            for p in places(v):
                if "index" in p and not p.get("space"):
                    count = p.get("count", 1)
                    if not isinstance(count, int):
                        if self.is_metal:
                            raise Unsupported("an array without a length")
                        count = 1
                    locals_.starts[p["kind"]] = max(locals_.starts.get(p["kind"], 0), p["index"] + count)
        for scope, name, parameters in (reflection.get("globalScope", {}), globals_, reflection["parameters"]), (entry.get("scope", {}), locals_, entry.get("parameters", [])):
            for v in parameters:
                # Both programs hold the values that such constants have without the host.
                if v.get("binding", {}).get("kind") == "specializationConstant":
                    continue
                if place := name.into(v):
                    self.fill(place, v["type"])
            if self.blocks[name.block]:
                at = name.into(scope)
                if at is None:
                    raise Unsupported("loose values without a place")
                self.bind(at, "b", name.block)
        for name, content in self.blocks.items():
            self.lines.insert(0, f"buffer {name} {len(content) + 256} {content.hex() or '00'}")
        self.lines += [f"address {block} {offset} {to}" for block, offset, to in self.links]

    def new(self):
        self.made += 1
        return f"r{self.made}"

    def bind(self, place, letter, resource, layout=None):
        """Gives a resource its number, or writes its address where the shader looks for it."""
        if self.is_metal:
            kind = CLASSES[letter]
            count = size_of(layout, kind) if layout else 1
            if count:
                self.bound[letter, place.slots.get(kind, 0) + place.element * count] = resource
            else:
                self.room(place, 8)
                self.links.append((place.block, place.offset, resource))
        elif "pushConstantBuffer" in place.slots and "descriptorTableSlot" not in place.slots:
            self.bound["push", 0, 0] = [(letter, resource)]
        else:
            self.bound.setdefault((letter, place.space, place.slots.get("descriptorTableSlot", 0)), []).append((letter, resource))

    def room(self, place, size):
        block = self.blocks[place.block]
        block.extend(bytes(max(0, place.offset + size - len(block))))

    def number(self, name, code, in_buffer, is_vector=False):
        """A number that the name of a value suggests."""
        rng = random.Random(zlib.crc32(name.encode()))
        last = name.rsplit(".", 1)[-1]
        if code == "u":
            return rng.randrange(2)
        if code in "efd":
            if IS_INVERSE.search(last) and IS_EXTENT.search(name):
                return 1 / SIDE
            return SIDE if IS_EXTENT.search(last) and not in_buffer else round(rng.uniform(0.05, 1), 4)
        top = 127 if code in "bB" else SIDE
        if IS_COUNT.search(last):
            # Such a number often says which threads have something to do, and others how often a loop runs.
            return SIDE if is_vector else 1024 if IS_OF_THREADS.search(last) else 4
        return top if IS_EXTENT.search(last) and not in_buffer else rng.randrange(PATTERN // 2 if in_buffer else 4)

    def numbers(self, block, offset, layout, name, in_buffer=False):
        """Writes the plain values of a type, and says of each 4 bytes what kind of number is there."""
        kind, size = layout["kind"], size_of(layout)
        if kind == "struct":
            for k, field in enumerate(layout["fields"]):
                if (at := index_of(field, "uniform", "offset")) is not None:
                    # Those of a tuple have no names.
                    self.numbers(block, offset + at, field["type"], f"{name}.{field.get('name', k)}", in_buffer)
        elif kind == "array":
            stride = layout.get("uniformStride") or stride_of(layout["elementType"])
            for i in range(layout.get("elementCount") or 0):
                self.numbers(block, offset + i * stride, layout["elementType"], f"{name}[{i}]", in_buffer)
        elif kind in ("vector", "scalar", "matrix"):
            scalar = layout if kind == "scalar" else layout["elementType"]
            code = SCALARS.get(scalar.get("scalarType"))
            if not code:
                raise Unsupported(f"values of the type {scalar.get('scalarType')}")
            count = {"scalar": 1, "vector": layout.get("elementCount"), "matrix": 0}[kind]
            if kind == "matrix":
                # Close to the identity in both orders, so that its products and its inverse are ordinary numbers.
                rows, step = layout["rowCount"], size // layout["rowCount"]
                if code == "u":
                    code = "I" if step >= 4 * layout["columnCount"] else "B"
                width = struct.calcsize(code)
                for i in range(size // width):
                    is_one = i * width % step == i * width // step * width
                    value = (1 if is_one else 0) + self.number(f"{name}[{i}]", code, True) * (0.1 if code in "efd" else 0)
                    struct.pack_into(f"<{code}", block, offset + i * width, value)
                return
            width = size // count if size else struct.calcsize(code.replace("u", "I"))
            if code == "u":
                code = {1: "B", 4: "I"}[width]
                values = [self.number(f"{name}[{i}]", "u", in_buffer) for i in range(count)]
            else:
                values = [self.number(f"{name}[{i}]" if count > 1 and not IS_EXTENT.search(name) else name, code, in_buffer, count > 1) for i in range(count)]
            need = offset + count * struct.calcsize(code)
            if isinstance(block, bytearray) and len(block) < need:
                block.extend(bytes(need - len(block)))
            struct.pack_into(f"<{count}{code}", block, offset, *values)
        else:
            raise Unsupported(f"a {kind} in memory")

    def kinds(self, layout, start=0):
        """The kinds of numbers in a type, by their offsets."""
        kind = layout["kind"]
        if kind == "struct":
            for field in layout["fields"]:
                if (at := index_of(field, "uniform", "offset")) is not None:
                    yield from self.kinds(field["type"], start + at)
        elif kind == "array":
            stride = layout.get("uniformStride") or stride_of(layout["elementType"])
            for i in range(layout.get("elementCount") or 0):
                yield from self.kinds(layout["elementType"], start + i * stride)
        elif kind in ("vector", "scalar", "matrix"):
            code = SCALARS.get((layout if kind == "scalar" else layout["elementType"]).get("scalarType"), "I")
            width = struct.calcsize(code.replace("u", "I"))
            yield from ((at, code) for at in range(start, start + size_of(layout), width))

    def fill(self, place, layout):
        kind = layout["kind"]
        if kind in ("constantBuffer", "parameterBlock"):
            self.block(place, layout)
        elif kind == "struct":
            for field in layout["fields"]:
                if inner := place.into(field):
                    self.fill(inner, field["type"])
        elif kind == "array" and not size_of(layout):
            count = layout.get("elementCount") or 4
            for i in range(count):
                # A descriptor table has one number for all elements.
                element = place.element * count + i if self.is_metal else 0
                self.fill(place.moved(element=element, name=f"{place.name}[{i}]"), layout["elementType"])
        elif kind == "array" and self.has_resources(layout):
            stride = layout.get("uniformStride", 8)
            for i in range(layout.get("elementCount") or 4):
                self.fill(place.moved(offset=place.offset + i * stride, name=f"{place.name}[{i}]"), layout["elementType"])
        elif kind == "resource":
            self.resource(place, layout)
        elif kind == "samplerState":
            name = self.new()
            self.lines.append(f"sampler {name} linear repeat less")
            self.bind(place, "s", name, layout)
        elif kind == "DescriptorHandle" or kind == "descriptorHandle":
            self.fill(place, layout.get("elementType") or layout.get("resourceType") or layout)
        elif kind == "pointer":
            element = layout["valueType"]
            if isinstance(element, str):
                if element not in self.types:
                    raise Unsupported(f"a pointer to {element}")
                element = self.types[element]
            self.buffer(place, layout, element, True)
        else:
            self.room(place, max(size_of(layout), 1))
            self.numbers(self.blocks[place.block], place.offset, layout, place.name)

    def has_resources(self, layout):
        if layout["kind"] == "struct":
            return any(self.has_resources(f["type"]) for f in layout["fields"])
        if layout["kind"] == "array":
            return self.has_resources(layout["elementType"])
        return layout["kind"] not in ("scalar", "vector", "matrix")

    def block(self, place, layout):
        element = layout["elementType"]
        if not self.is_metal and layout["kind"] == "parameterBlock":
            place = place.moved(space=place.space + place.slots.get("subElementRegisterSpace", 0), slots={})
        name = self.new()
        self.blocks[name] = bytearray(size_of(element))
        self.fill(place.moved(block=name, offset=0), element)
        if self.blocks[name]:
            self.bind(place, "b", name, layout)
        else:
            del self.blocks[name]

    def buffer(self, place, layout, element, is_written):
        name = self.new()
        if element.get("kind") and self.has_resources(element):
            raise Unsupported("a buffer whose elements hold resources")
        stride = stride_of(element) if size_of(element) else 4
        if stride * ELEMENTS > LARGEST:
            raise Unsupported(f"a buffer whose elements have {stride} bytes")
        pattern = bytearray(stride * PATTERN)
        for i in range(PATTERN):
            if size_of(element):
                self.numbers(pattern, i * stride, element, f"{place.name}[{i}]", True)
            else:
                struct.pack_into("<I", pattern, i * 4, i % 64)
        self.lines.append(f"buffer {name} {stride * ELEMENTS} {pattern.hex()} repeat")
        if is_written:
            self.outputs.append((name, stride, dict(self.kinds(element)) if size_of(element) else {}))
        self.bind(place, "b", name, layout)

    def resource(self, place, layout):
        shape, is_written = layout["baseShape"], "access" in layout and layout["access"] != "read"
        element = layout.get("resultType", {})
        if shape in ("structuredBuffer", "byteAddressBuffer"):
            if layout.get("access") in ("append", "consume"):
                raise Unsupported("a buffer with a counter")
            return self.buffer(place, layout, element if shape == "structuredBuffer" else {}, is_written)
        name = self.new()
        if shape == "accelerationStructure":
            rng = random.Random(1)
            corners = [rng.uniform(-1, 1) for _ in range(9 * 64)]
            self.lines.append(f"scene {name} {struct.pack(f'<{len(corners)}f', *corners).hex()}")
            return self.bind(place, "b", name, layout)
        scalar = element.get("elementType", element).get("scalarType", "float32")
        count = element.get("elementCount", 1)
        is_depth = place.name.rsplit(".", 1)[-1].split("[")[0] in self.depth_names
        if scalar in ("float32", "float16", "float64"):
            channels = {1: "r", 2: "rg"}.get(count, "rgba")
            texel = "depth32float" if is_depth else f"{channels}{scalar[5:]}float" if is_written else "rgba16float"
        elif scalar in ("uint64", "int64"):
            texel = "rg32uint"
        else:
            texel = {1: "r", 2: "rg"}.get(count, "rgba") + ("32uint" if scalar.startswith("u") else "32sint")
        if shape == "textureBuffer":
            size = {"r32": 4, "rg32": 8, "rg16": 4, "r16f": 2}.get(re.match(r"[rgba]+\d+", texel)[0], 16)
            self.lines.append(f"buffer {name}b {size * 4096} @{self.noise(texel, 64)}")
            self.lines.append(f"view {name} {name}b {texel}")
            if is_written:
                self.outputs.append((f"{name}b", size, {i: "f" if "32float" in texel else "I" for i in range(0, size, 4)}))
            return self.bind(place, "t", name, layout)
        kinds = {"texture1D": ("1d", 1), "texture2D": ("2d", 2), "texture3D": ("3d", 3), "textureCube": ("cube", 2)}
        if shape not in kinds:
            raise Unsupported(f"a {shape}")
        form, dimension = kinds[shape]
        side = SIDE if dimension < 3 else 64
        is_many, is_array = layout.get("multisample"), layout.get("array")
        layers = (6 if form == "cube" else 1) * (4 if is_array else 1)
        levels = 1 if is_many or is_written or dimension == 1 else 4
        size = [side if i < dimension else 1 for i in range(3)]
        samples = 4 if is_many else 1
        use = "read+write" + ("+atomic" if texel in ("r32uint", "r32sint", "rg32uint") else "") if is_written else "read"
        self.lines.append(f"texture {name} {form} {texel} {size[0]} {size[1]} {size[2]} {layers if is_array else '-'} {levels} {samples} {use}")
        for layer in range(layers):
            for level in range(levels):
                texels = max(side >> level, 1) ** dimension * samples
                self.lines.append(f"texels {name} {layer} {level} @{self.noise(texel, max(side >> level, 1), texels)}")
        if is_written:
            width = struct.calcsize({"16float": "e"}.get(re.sub(r"^[a-z]+(?=\d)", "", texel), "I")) * {"r": 1, "rg": 2, "rgba": 4}.get(re.match(r"[rgba]+", texel)[0], 1)
            code = "e" if "16float" in texel else "f" if "float" in texel else "I"
            self.outputs.append((name, width, {i: code for i in range(0, width, struct.calcsize(code))}))
        self.bind(place, "t", name, layout)
        if layout.get("combined"):
            sampler = self.new()
            self.lines.append(f"sampler {sampler} linear repeat less")
            half = place.moved(offset=place.offset + 8)
            if self.is_wgsl:
                # There the two halves are two variables.
                half.slots = {**place.slots, "descriptorTableSlot": place.slots.get("descriptorTableSlot", 0) + 1}
            self.bind(half, "s", sampler, layout)

    def noise(self, texel, side, count=0):
        """A file with smooth hills and noise, which all shaders share."""
        count = count or side * side
        path = self.folder / f"noise-{texel}-{side}-{count}.bin"
        if path.exists():
            return path
        rng = random.Random(count)
        channels = {"r": 1, "rg": 2, "rgba": 4}.get(re.match(r"[rgba]+", texel)[0], 1) if not texel.startswith("depth") else 1
        code = "e" if "16float" in texel else "f" if "float" in texel else "I"
        if code == "I":
            values = [rng.randrange(PATTERN // 2) for _ in range(count * channels)]
        else:
            waves = [(rng.uniform(1, 9), rng.uniform(1, 9), rng.random() * 6) for _ in range(channels)]
            turn = 2 * math.pi / side
            values = [
                0.5 + 0.35 * math.sin((i % side * a + i // side % side * b) * turn + c) + rng.uniform(-0.1, 0.1) for i in range(count) for a, b, c in waves
            ]
        path.write_bytes(struct.pack(f"<{len(values)}{code}", *values))
        return path


# The rest of a function's head up to its body.
HEAD = r"(?:\[\[{0}\]\]|\b{0}\b)\s+(\w+)\s+(\w+)\s*\("
# A word such as `[[flat]]` may stand before the type.
MEMBER = re.compile(r"^\s*(?:\[\[\w+\]\]\s*)?((?:metal::)?\w+)\s+(\w+)(?:\s*\[\[([^\n]*?)\]\])?(?:\[(\d+)\])?\s*;", re.MULTILINE)
VECTOR = re.compile(r"(?:metal::)?(bool|half|float|int|uint|short|ushort)([234]?)$")


def head_of(text, stage):
    """The names of the result and of the function, and where the list of parameters begins and ends."""
    found = re.search(HEAD.format({"compute": "kernel"}.get(stage, stage)), text)
    if not found:
        raise Unsupported(f"no {stage} function in the MSL")
    depth, at = 1, found.end()
    while depth:
        depth += {"(": 1, ")": -1}.get(text[at], 0)
        at += 1
    return found, found[1], found[2], found.end(), at - 1


def members_of(text, name):
    """The members of a struct: type, name, and what stands in the brackets behind."""
    body = re.search(r"^struct\s+" + name + r"\s*\{(.*?)^\}", text, re.MULTILINE | re.DOTALL)
    found = []
    for kind, member, mark, count in MEMBER.findall(body[1]) if body else []:
        # Each element of an array is a member of its own.
        ends = [f"[{i}]" for i in range(int(count))] if count else [""]
        found += [(kind, member + end, mark + end) for end in ends]
    return found


def parameters_of(text, begin, end):
    """The parameters of a function: the declaration, the name, and what stands in the brackets behind."""
    parts, depth, start = [], 0, begin
    for at in range(begin, end):
        depth += {"(": 1, "<": 1, "[": 1, ")": -1, ">": -1, "]": -1}.get(text[at], 0)
        if text[at] == "," and depth == 0:
            parts.append(text[start:at])
            start = at + 1
    parts.append(text[start:end])
    for part in filter(str.strip, parts):
        words, _, mark = part.strip().partition("[[")
        words = words.strip()
        yield words, re.search(r"(\w+)$", words)[1], mark.split("]]")[0].strip()


def without_stray_marks(text, stage):
    """Takes away the marks of parameters of functions that no stage begins with. Upstream leaves them there, and Metal refuses them."""
    begin = head_of(text, stage)[3]
    lines = []
    for line in text[:begin].split("\n"):
        is_inner = re.match(r"\w[^;={]*\w\(", line) and not line.startswith("[[")
        lines.append(re.sub(r"\s*\[\[stage_in\]\]", "", line) if is_inner else line)
    return "\n".join(lines) + text[begin:]


def varyings(text):
    """What a fragment function reads from the stage before: the name of each member, its type, and the name of its link."""
    _, _, _, begin, end = head_of(text, "fragment")
    for words, _, mark in parameters_of(text, begin, end):
        if mark == "stage_in":
            for kind, name, member in members_of(text, words.split()[0]):
                if link := re.match(r"user\((\w+)\)", member):
                    yield plain(name), kind, link[1]


def results_of(text):
    """What a vertex function gives to the next stage: the name of each member, its type, and what stands in the brackets."""
    _, result, _, _, _ = head_of(text, "vertex")
    return [(plain(name), kind, mark.split(",")[0]) for kind, name, mark in members_of(text, result)]


def plain(name):
    """A name without the numbers and the letters that a compiler adds to it."""
    name, _, index = name.partition("[")
    name = re.sub(r"_\d*_?$", "", name).removeprefix("x_gl_").removeprefix("gl_")
    # An array of one element may be the element itself in the other program.
    return name if index in ("", "0]") else f"{name}[{index}"


def meanings(both):
    """What each link means in both programs. The names of the members say it, unless they differ. Then the names of the links do."""
    left, right = ({name: link for name, _, link in one} for one in both)
    # Upstream leaves out what a stage of GLSL does not use.
    by_name = (set(left) <= set(right) or set(right) <= set(left)) and all(len(set(n for n, _, _ in one)) == len(one) for one in both)
    note = "" if not by_name or left == right else "the links between the stages have other names"
    return [{link: name if by_name else link for name, _, link in one} for one in both], note


def colors(text):
    """The kind of numbers and how many of them each output of a fragment function has."""
    return {int(n): (VECTOR.match(kind)[1], int(VECTOR.match(kind)[2] or 1)) for kind, _, n in re.findall(r"^\s*(?:\[\[\w+\]\]\s*)?(\S+)\s+(\w+)\s*\[\[color\((\d+)\)", text, re.MULTILINE) if VECTOR.match(kind)}


def with_colors_of(text, other):
    """Gives the outputs of a fragment function the numbers that those with the same names have in another program."""
    pattern = r"(\w+)(\s*\[\[color\()(\d+)"
    own, wanted = ({plain(m[1]): m[3] for m in re.finditer(pattern, t)} for t in (text, other))
    if set(own) != set(wanted) or len(set(wanted.values())) != len(wanted):
        return text
    return re.sub(pattern, lambda m: m[1] + m[2] + wanted[plain(m[1])], text)


def with_inputs_of(text, reflection):
    """Gives the inputs of a vertex function the numbers that the reflection says."""

    def inputs(variable, start=0):
        number = index_of(variable, "varyingInput")
        if number is None:
            return []
        fields = variable["type"].get("fields")
        return [one for f in fields for one in inputs(f, start + number)] if fields else [(plain(variable["name"]), start + number)]

    found = [one for v in [*reflection["parameters"], *reflection["entryPoints"][0].get("parameters", [])] for one in inputs(v)]
    wanted = dict(found)
    pattern = r"(\w+)(\s*\[\[attribute\()(\d+)"
    own = [plain(m[1]) for m in re.finditer(pattern, text)]
    if len(wanted) != len(found) or len(set(own)) != len(own) or not set(own) <= set(wanted):
        return text
    return re.sub(pattern, lambda m: f"{m[1]}{m[2]}{wanted[plain(m[1])]}", text)


def triangle(name, links, meaning):
    """A vertex function that covers the picture and lets every link vary over it, in a way that follows from what it means."""
    fields, body = ["    float4 position [[position]];"], []
    for i, (_, kind, link) in enumerate(links):
        shape = VECTOR.match(kind)
        if not shape:
            raise Unsupported(f"a varying value of the type {kind}")
        fields.append(f"    {kind} v{i} [[user({link})]];")
        rng, width = random.Random(zlib.crc32(meaning[link].encode())), int(shape[2] or 1)
        if shape[1] in ("float", "half"):
            row = lambda low, high: ", ".join(f"{rng.uniform(low, high):.4f}" for _ in range(width))
            # The first two parts of each value cross the picture, as places in a texture do.
            across, down = (", ".join(str(float(j == k)) for j in range(width)) for k in (0, 1))
            body.append(f"    v.v{i} = {kind}(float{shape[2]}({row(0.1, 0.4)}) + p.x * float{shape[2]}({across}) * 0.6 + p.y * float{shape[2]}({down}) * 0.6 + (p.x - p.y) * float{shape[2]}({row(-0.1, 0.1)}));")
        else:
            body.append(f"    v.v{i} = {kind}({rng.randrange(2)});")
    return "\n".join(
        ["#include <metal_stdlib>", "using namespace metal;", "struct V", "{", *fields, "};"]
        + [f"[[vertex]] V {name}(uint i [[vertex_id]])", "{", "    float2 p = float2((i << 1) & 2, i & 2);", "    V v;", "    v.position = float4(p * 2 - 1, 0.5, 1);"]
        + [*body, "    return v;", "}", ""]
    )


def as_kernel(text, count, meaning):
    """Turns a vertex function into kernels for many vertices, whose numbers start again after `count`.

    One writes all results, sorted by what they mean. The other one is for the clock and mixes them, because writing them all would take longer than most shaders.
    """
    found, result, name, begin, end = head_of(text, "vertex")
    given, passed, before = [], [], []
    for words, short, mark in parameters_of(text, begin, end):
        kind = words[: -len(short)].strip()
        if mark == "stage_in":
            before.append(f"    {kind} in;")
            # Both programs get them in one order, because the order alone can change the time of a short shader.
            for n, one, member in sorted((int(re.match(r"attribute\((\d+)", place)[1]), one, member) for one, member, place in members_of(text, kind)):
                shape = VECTOR.match(one)
                values = ", ".join(f"fract(sin(float(i * 4 + {j}) * 12.9898 + {n}.0) * 437.5)" for j in range(int(shape[2] or 1)))
                scale = "" if shape[1] in ("float", "half") else " * 4"
                before.append(f"    in.{member} = {one}(float{shape[2]}({values}){scale});")
            passed.append("in")
        elif mark.startswith("vertex_id"):
            passed.append(f"{kind}(i % {count})")
        elif mark.startswith("instance_id"):
            passed.append(f"{kind}(i % {PATTERN})")
        elif mark.startswith(("base_vertex", "base_instance", "amplification_id")):
            passed.append(f"{kind}(0)")
        elif mark.startswith(("buffer", "texture", "sampler", "user")):
            given.append(f"{words} [[{mark}]]")
            passed.append(short)
        else:
            raise Unsupported(f"a vertex function with [[{mark}]]")
    members = []
    for kind, member, mark in members_of(text, result):
        if not (shape := VECTOR.match(kind)):
            raise Unsupported(f"a result of the type {kind}")
        members.append((meaning[mark.split(",")[0]], member, shape))
    if not members:
        raise Unsupported("a vertex function whose result has no members")
    lines, mixed, codes = [], [], []
    for n, (_, member, shape) in enumerate(sorted(members, key=lambda m: m[0])):
        width, is_float = int(shape[2] or 1), shape[1] in ("float", "half")
        padded = f"{'float' if is_float else 'uint'}4({'float' if is_float else 'uint'}{shape[2]}(r.{member}){', 0' * (4 - width)})"
        bits = f"{'as_type<uint4>' if is_float else ''}({padded})"
        lines.append(f"    written[i * {len(members)} + {n}] = {bits};")
        mixed.append(bits)
        codes += ["f" if is_float else "I"] * 4
    plain = re.sub(r"\[\[.*?\]\]", "", text[begin:end])
    head = text[: found.start()] + f"{result} {name}(" + plain
    kernels = []
    for title, writes in ("run_vertices", lines), ("time_vertices", [f"    written[i] = {' ^ '.join(mixed)};"]):
        words = [f"uint i [[thread_position_in_grid]], device metal::uint4* written [[buffer({WRITTEN})]]", *given]
        kernels += [f"[[kernel]] void {title}({', '.join(words)})", "{", "    using namespace metal;", *before]
        kernels += [f"    {result} r = {name}({', '.join(passed)});", *writes, "}", ""]
    return head + text[end:] + "\n" + "\n".join(kernels), {i * 4: c for i, c in enumerate(codes)}


def places_in(path):
    """The set and the binding of each variable by its name, from SPIR-V or WGSL."""
    if path.suffix == ".wgsl":
        found = re.findall(r"@binding\((\d+)\)\s*@group\((\d+)\)\s*var(?:<[^>]*>)?\s+(\w+)", path.read_text())
        return {name: (int(group), int(binding)) for binding, group, name in found}
    data = path.read_bytes()
    words = struct.unpack(f"<{len(data) // 4}I", data)
    names, sets, bindings, at = {}, {}, {}, 5
    while at < len(words):
        length, op = words[at] >> 16, words[at] & 0xFFFF
        if op == 5:
            names[words[at + 1]] = data[at * 4 + 8 : (at + length) * 4].split(b"\0")[0].decode()
        elif op == 71 and words[at + 2] in (33, 34):
            (bindings if words[at + 2] == 33 else sets)[words[at + 1]] = words[at + 3]
        at += length
    return {names.get(i, ""): (sets.get(i, 0), b) for i, b in bindings.items()}


def without_push_constants(path):
    """Makes uniform buffers of the push constants in a file. In MSL both are a reference to constant memory."""
    data = path.read_bytes()
    if path.suffix == ".wgsl":
        numbers = itertools.count()
        path.write_text(re.sub(r"\bvar<immediate>", lambda _: f"@group(99) @binding({next(numbers)}) var<uniform>", data.decode()))
        return
    words = struct.unpack(f"<{len(data) // 4}I", data)
    head, rest, moved, at = [*words[:5]], [], [], 5
    while at < len(words):
        length, op = words[at] >> 16, words[at] & 0xFFFF
        one = [*words[at : at + length]]
        # OpTypePointer and OpVariable say in which kind of memory they are.
        place = {32: 2, 59: 3}.get(op)
        if place and one[place] == 9:
            one[place] = 2
            moved += [one[2]] if op == 59 else []
        # All decorations come before the first type.
        (rest if rest or 19 <= op <= 39 else head).extend(one)
        at += length
    for n, variable in enumerate(moved):
        head += [4 << 16 | 71, variable, 34, 99, 4 << 16 | 71, variable, 33, n]
    path.write_bytes(struct.pack(f"<{len(head) + len(rest)}I", *head, *rest))


def number_arguments(text, stage, known, numbers):
    """Gives the arguments that naga left without a number the ones that `numbers` has for their sets and bindings."""
    _, _, _, begin, end = head_of(text, stage)
    plain = {re.sub(r"\W", lambda m: f"_u{ord(m[0]):04x}_", name).rstrip("_"): place for name, place in known.items()}

    def number(m):
        words, name = m[1], m[2]
        if name == "_buffer_sizes":
            return f"{words}{name} [[buffer({SIZES})]]"
        letter = "s" if "sampler " in words else "t" if "texture" in words else "b"
        short = name.rstrip("_")
        place = plain.get(short) or plain.get(re.sub(r"_\d+$", "", short))
        key = (letter, *place) if place else ("push", 0, 0)
        if key not in numbers:
            raise Unsupported(f"no place for {name}")
        return f"{words}{name} [[{ {'b': 'buffer', 't': 'texture', 's': 'sampler'}[letter] }({numbers[key]})]]"

    # Each argument has a line of its own. A comma is no border, because the type of a texture has one too.
    head = re.sub(r"([^\n]*?)(\w+) \[\[user\(fake0\)\]\]", number, text[begin:end])
    return text[:begin] + head + text[end:]


def distance(a, b, stride, kinds):
    """How many numbers differ, the largest error of a floating-point number, and where that is. Other numbers have to be equal."""
    if a == b:
        return 0, 0.0, ""
    if len(a) != len(b):
        return 1, math.inf, "other sizes"
    x, y = array.array("I", a[: len(a) // 4 * 4]), array.array("I", b[: len(b) // 4 * 4])
    count, worst, where = 0, 0.0, ""
    for i in (i for i in range(len(x)) if x[i] != y[i]):
        code = kinds.get(i * 4 % stride if stride else 0, "I")
        if code not in "ef":
            count, error = count + 1, math.inf
            pair = (x[i], y[i])
        else:
            left, right = (struct.unpack_from("<f" if code == "f" else "<2e", s, i * 4) for s in (a, b))
            error, pair = 0.0, (left[0], right[0])
            for p, q in zip(left, right):
                if p == q or p != p and q != q:
                    continue
                one = abs(p - q) / max(abs(p), abs(q), 1) if math.isfinite(p) and math.isfinite(q) else math.inf
                if one >= error:
                    error, pair = one, (p, q)
            count += error > 0
        if error > worst:
            worst, where = error, f"{pair[0]} and {pair[1]} at byte {i * 4}"
    return count, worst, where


class Comparison:
    def __init__(self, args, folder, target, program):
        self.args, self.target = args, target
        self.path, self.entry, self.stage, self.options = program
        key = f"{zlib.crc32(chr(0).join([str(self.path), *self.options]).encode()):08x}"
        self.name = f"{self.path.name.removesuffix('.slang')}-{self.entry}-{key}"
        self.folder = folder / target / self.name
        self.folder.mkdir(parents=True, exist_ok=True)
        # The threads of a kernel may write to one place in any order, and a vertex function may have an array for the 3 vertices of a triangle.
        # Then one group of threads or 3 vertices still give an answer that does not change from run to run.
        self.is_small = False
        self.is_for_few = False
        self.sets_all = False
        self.side = SMALL_SIDE
        self.can_run = True
        # What is different although the results are the same.
        self.note = ""

    def compile(self):
        """Compiles the shader with both compilers. Gives the reason when there is nothing to compare."""
        if self.path.stem in HANGS:
            return "the shader would keep the GPU busy for too long"
        for side, compiler in ("upstream", self.args.slangc), ("slag", self.args.slagc):
            code = self.folder / f"{side}.{validate.TARGETS[self.target][0]}"
            command = [compiler, str(self.path), *self.options, "-target", self.target, "-entry", self.entry, "-stage", self.stage]
            command += ["-o", str(code), "-reflection-json", str(code.with_suffix(".json"))]
            code.unlink(missing_ok=True)
            try:
                status, text = validate.run(command)
            except subprocess.TimeoutExpired:
                return f"{side} takes too long"
            if status != 0 and "E36107" in text and IGNORE not in self.options:
                # Much GLSL code asks for a layout of Vulkan, or for a feature that the target has under another name.
                self.options = [*self.options, IGNORE]
                return self.compile()
            if status != 0 or not code.exists():
                return f"{side} refuses: {shader_collections.first_error(text)}"
            if side == "upstream" and IGNORE in self.options and self.target != "spirv" and EMPTY.search(code.read_text()):
                return "upstream leaves out what the target does not have"
            if self.target != "metal" and (found := self.translate(code)):
                return f"naga refuses the code of {side}: {found}"
        layouts = []
        for side in "slag", "upstream":
            try:
                layouts.append(json.loads((self.folder / f"{side}.json").read_text()))
            except json.JSONDecodeError as error:
                return f"the reflection of {side} is not JSON: {error}"
        for layout in layouts:
            # Whether a parameter is used says nothing about its place.
            for entry in layout["entryPoints"]:
                entry.pop("bindings", None)
        if found := shader_collections.difference(*shader_collections.without_more_texts(*layouts)):
            return f"another layout: {found}"
        return ""

    def translate(self, code):
        """Turns SPIR-V or WGSL into MSL. Gives the reason when naga does not know something in the code."""
        source = code
        if self.target == "spirv":
            parts, source = code.with_suffix(".parts.spv"), code.with_suffix(".numbered.spv")
            # The parts keep the binding of the whole, by which they are found. But naga wants a number for each.
            for option, old, new in ("--split-combined-image-sampler", code, parts), ("--resolve-binding-conflicts", parts, source):
                status, text = validate.run(["spirv-opt", "--preserve-bindings", option, str(old), "-o", str(new)])
                if status != 0:
                    return shader_collections.first_error(text)
        command = [self.args.naga, "--metal-version", "3.2", "--keep-coordinate-space", str(source), str(code.with_suffix(".metal"))]
        status, text = validate.run(command)
        if status != 0 and "immediate address space" in text:
            # naga takes no arrays there, and that is how slag writes a matrix in memory.
            without_push_constants(source)
            status, text = validate.run(command)
        if status != 0:
            return shader_collections.first_error("\n".join(line for line in text.splitlines() if " WARN " not in line))
        # The guard keeps the Metal compiler from unrolling loops. No driver adds one, and it would be all that is measured.
        made = code.with_suffix(".metal")
        made.write_text(LOOP_GUARD.sub("", made.read_text()))
        return ""

    def pointees(self, reflection):
        """The layouts of the types behind pointers that the reflection only names. A buffer of each one shows them."""
        # Of a type without a name it says only the kind.
        types = dict.fromkeys(("vector", "matrix"), {"kind": "scalar", "scalarType": "float32", "sizes": [{"kind": "uniform", "value": 4, "alignment": 4}]})
        found = set(re.findall(r'"valueType": "(\w+)"', json.dumps(reflection))) - {"vector", "matrix", "scalar", "pointer", "array"}
        if not found:
            return types
        probe = self.folder / "types.slang"
        buffers = [f"RWStructuredBuffer<{name}> pointee_{name};" for name in sorted(found)]
        probe.write_text("\n".join([f'#include "{self.path}"', *buffers, ""]))
        command = [self.args.slangc, str(probe), *self.options, "-target", self.target, "-entry", self.entry, "-stage", self.stage]
        status, _ = validate.run([*command, "-o", str(probe.with_suffix(".out")), "-reflection-json", str(probe.with_suffix(".json"))])
        if status:
            return types
        layout = json.loads(probe.with_suffix(".json").read_text())
        return types | {p["name"][8:]: p["type"]["resultType"] for p in layout["parameters"] if p["name"].startswith("pointee_")}

    def plan(self):
        """Writes the resources and the jobs `u`, `s` and `v`, which are upstream's code, slag's code and upstream's again."""
        texts = {side: (self.folder / f"{side}.metal").read_text() for side in ("upstream", "slag")}
        if self.target == "metal":
            texts["upstream"] = without_stray_marks(texts["upstream"], self.stage)
            if self.sets_all:
                texts["upstream"] = UNSET.sub(r"\1 = {};", texts["upstream"])
        reflection = json.loads((self.folder / "upstream.json").read_text())
        depth = {re.sub(r"_\d*_?$", "", n) for t in texts.values() for n in re.findall(r"\bdepth\w+<[^>]*>[^;,()]*?(\w+)(?:\s*\[\[[^\]]*\]\])?[;,)]", t)}
        inputs = Inputs(self.target, reflection, self.pointees(reflection), depth, self.args.out)
        lines, outputs, bound = inputs.lines, inputs.outputs, inputs.bound
        if self.target != "metal":
            bound, numbers = {}, {}
            for (letter, *place), resources in sorted(inputs.bound.items()):
                for kind in dict.fromkeys(kind for kind, _ in resources):
                    many = [r for k, r in resources if k == kind]
                    first = max((n + 1 for k, n in bound if k == kind), default=0)
                    numbers[(letter, *place) if letter == "push" else (kind, *place)] = first
                    bound.update({(kind, first + i): r for i, r in enumerate(many)})
            for side in texts:
                known = places_in(self.folder / f"{side}.{'wgsl' if self.target == 'wgsl' else 'parts.spv'}")
                texts[side] = number_arguments(texts[side], self.stage, known, numbers)
            lines.append(f"buffer sizes 256 {struct.pack('<64I', *[ELEMENTS * 4] * 64).hex()}")
            bound["b", SIZES] = "sizes"
        letters = "c"
        if self.stage == "vertex":
            meaning, self.note = meanings([results_of(t) for t in texts.values()])
            # Upstream does not always number them as its reflection says, by which a host has to go.
            renumbered = with_inputs_of(texts["upstream"], reflection)
            if renumbered != texts["upstream"]:
                texts["upstream"], self.note = renumbered, ", ".join(filter(None, (self.note, "upstream numbers the inputs otherwise than its reflection")))
            sizes = []
            for side, one in zip(texts, meaning):
                texts[side], kinds = as_kernel(texts[side], 3 if self.is_small else VERTICES, one)
                sizes.append(len(kinds))
            if sizes[0] != sizes[1]:
                raise Unsupported("the vertex functions have different results")
            outputs.append(("written", len(kinds) * 4, kinds))
            lines.append(f"buffer written {VERTICES * len(kinds) * 4}")
            bound["b", WRITTEN] = "written"
        elif self.stage == "fragment":
            letters = "f"
            if any("[[point_coord]]" in text for text in texts.values()):
                raise Unsupported("a place in a point, and only triangles are drawn")
            links = [list(varyings(t)) for t in texts.values()]
            meaning, self.note = meanings(links)
            # Upstream does not always number them as its reflection says.
            renumbered = with_colors_of(texts["upstream"], texts["slag"])
            if renumbered != texts["upstream"]:
                texts["upstream"], self.note = renumbered, ", ".join(filter(None, (self.note, "the outputs have other numbers")))
            for side, one, its in zip(texts, links, meaning):
                fill = self.folder / f"{side}.fill.metal"
                fill.write_text(triangle(side, one, its))
                lines.append(f"program {side} {fill}")
            targets = colors(texts["upstream"])
            for n, (kind, width) in targets.items():
                # Metal wants a value for each component of the target.
                channels = {1: "r", 2: "rg"}.get(width, "rgba")
                texel = {"float": "32float", "half": "32float", "int": "32sint", "short": "32sint"}.get(kind, "32uint")
                lines.append(f"texture color{n} 2d {channels}{texel} {self.side} {self.side} 1 - 1 1 target")
                size = 4 * len(channels)
                outputs.append((f"color{n}", size, {i: "f" if "float" in texel else "I" for i in range(0, size, 4)}))
                quick = texel.replace("32float", "16float")
                lines.append(f"texture quick{n} 2d {channels}{quick} {self.side * 2} {self.side * 2} 1 - 1 1 target")
            lines.append(f"texture depth 2d depth32float {self.side} {self.side} 1 - 1 1 target")
            lines.append(f"texture quickdepth 2d depth32float {self.side * 2} {self.side * 2} 1 - 1 1 target")
        for job, side, mode in ("u", "upstream", ""), ("s", "slag", ""), ("v", "upstream", ""), ("us", "upstream", " safe"), ("ss", "slag", " safe"):
            code = self.folder / f"{side}.run.metal"
            code.write_text(texts[side])
            if mode and job not in self.args.safe:
                continue
            lines.append(f"program {job} {code}{mode}")
            stage = "compute" if self.stage == "vertex" else self.stage
            _, _, name, _, _ = head_of(texts[side], stage)
            jobs = [job] if self.stage == "compute" else [job, f"{job}q"]
            if stage == "compute":
                group = [64, 1, 1]
                if self.stage == "compute":
                    group = json.loads((self.folder / "upstream.json").read_text())["entryPoints"][0].get("threadGroupSize", [1, 1, 1])
                    if not all(group):
                        raise Unsupported("the host decides how many threads a group has")
                # A kernel in one dimension covers a line.
                size = [self.side * self.side, 1, 1] if group[1] == group[2] == 1 else [self.side, self.side, 1]
                groups = [1 if self.is_small and self.stage == "compute" else max(1, s // g) for s, g in zip(size, group)]
                for one in jobs:
                    kernel = "time_vertices" if one != job else name
                    lines.append(f"compute {one} {job} {kernel} {' '.join(map(str, groups + group))}")
            else:
                for one, prefix in (job, ""), (f"{job}q", "quick"):
                    lines.append(f"draw {one} {side} {side} {job} {name} 3 1 triangle")
                    lines += [f"target {one} {n} {prefix or 'color'}{n}" for n in targets]
                    lines.append(f"target {one} depth {prefix}depth")
            lines += [f"set {one} {letters} {n} {r}" for one in jobs for (_, n), r in sorted(bound.items(), key=str)]
        self.outputs, self.lines = outputs, lines
        self.timed = "" if self.stage == "compute" else "q"

    def guard(self):
        """Runs both programs while Metal checks each access, so none that leaves its buffers can disturb other users of the GPU.

        Gives the first wrong access of each side.
        """
        wrong = {}
        for job, side in ("u", "upstream"), ("s", "slag"):
            self.execute("guard", [f"run {job}"], {"MTL_SHADER_VALIDATION": "1", "MTL_SHADER_VALIDATION_REPORT_TO_STDERR": "1"})
            if found := re.search(r"Invalid Metal usage: (.*?)(?: at offset \d+)?,", self.complaints):
                wrong[side] = found[1]
        return wrong

    def execute(self, name, lines, variables={}):
        path = self.folder / f"{name}.plan"
        path.write_text("\n".join([*self.lines, *lines, ""]))
        try:
            done = subprocess.run([self.args.metal_run, str(path)], capture_output=True, text=True, timeout=120, env=os.environ | variables)
        except subprocess.TimeoutExpired:
            raise Unsupported("the run takes too long") from None
        if done.returncode == 2:
            sys.exit(done.stderr.strip())
        if done.returncode:
            lines = [line for line in done.stderr.splitlines() if not line.endswith("Metal GPU Validation Enabled")]
            first = next((line for line in lines if "error: " in line), lines[0] if lines else "")
            raise Unsupported(f"Metal: {first.rpartition('.metal: ')[2]}")
        self.complaints = done.stderr
        return done.stdout

    def results(self, jobs):
        """Gives the bytes of all outputs before the first run, and after each job that began with them."""
        lines, files = [], []
        for n, job in enumerate(["start", *jobs]):
            if n:
                lines += ["reset", f"run {job}"]
            for name, _, _ in self.outputs:
                files.append(self.args.out / f"output-{n}-{name}.bin")
                lines.append(f"show {name} {files[-1]}")
        self.execute("results", lines)
        contents, size = [f.read_bytes() for f in files], len(self.outputs)
        return [contents[i * size : (i + 1) * size] for i in range(len(jobs) + 1)]

    def judge(self):
        """Compares what both programs write. Gives a state and what explains it."""
        self.args.safe = ()
        self.plan()
        if not self.outputs:
            return "no output", ""
        for _ in range(2):
            if wrong := self.guard():
                if len(wrong) == 2 and not self.is_small and self.stage == "compute":
                    # Many kernels have as many elements as threads in one group.
                    self.is_small = self.is_for_few = True
                    return self.judge()
                if len(wrong) == 2:
                    raise Unsupported(f"both programs leave their buffers: {wrong['slag']}")
                self.can_run = False
                return "different", "".join(f"only the code of {side} leaves its buffers: {what}" for side, what in wrong.items())
            if self.side == SIDE or self.is_small or self.time(1, 0)[0] >= LONG:
                break
            self.side = SIDE
            self.plan()
        start, u, s, v = self.results(["u", "s", "v"])
        compare = lambda a, b: max((distance(x, y, stride, kinds) + (name,) for x, y, (name, stride, kinds) in zip(a, b, self.outputs)), key=lambda d: (d[1], d[0]))
        if u == start:
            return "idle", "the shader changes nothing"
        noise, found = compare(u, v), compare(u, s)
        if found[0] and not noise[0]:
            # Threads that write to one place may come to the same result twice by chance.
            noise = max((compare(u, again) for again in self.results(["u", "v"] * 3)[1:]), key=lambda d: d[0])
        if noise[0]:
            if not self.is_small and self.stage != "fragment":
                self.is_small = True
                return self.judge()
            return "not repeatable", f"upstream's code differs from itself: {noise[2]} in {noise[3]}"
        if not found[0]:
            why = "leave their buffers" if self.is_for_few else "do not give the same twice"
            few = f"in one group, because many {why}" if self.is_small else ""
            return "same", ", ".join(filter(None, (self.note, few)))
        self.args.safe = ("us", "ss")
        self.plan()
        _, us, ss = self.results(["us", "ss"])
        strict = compare(us, ss)
        if not strict[0]:
            return "same but for rounding", f"error {found[1]:.1e} where the Metal compiler may round"
        # A shader that divides by a small number makes a large error out of a small one, which only the strict run shows as such.
        state = "close" if strict[1] <= CLOSE else "different"
        if self.target == "metal" and not self.sets_all:
            self.sets_all = True
            again, note = self.judge()
            if again.startswith("same"):
                return again, ", ".join(filter(None, (note, "slag gives zero for an output that the source never sets")))
            self.sets_all = False
            self.plan()
        return state, f"{strict[0]} numbers in {strict[3]}, error {strict[1]:.1e}: {strict[2]}"

    def time(self, rounds, microseconds, copy="v"):
        """The median time of upstream's code, the ratio of slag's to it, and the ratio of the copy with the spread of its median."""
        jobs = [f"{job}{self.timed}" for job in ("u", "s", copy)]
        # Each sample lasts long enough for the clock and short enough for the other users of the GPU.
        text = self.execute("time", [f"time {rounds} {microseconds} {' '.join(jobs)}"])
        u, s, v = ([float(w) for w in line.split()[2:]] for line in text.splitlines()[-3:])
        ratio, copy = [a / b for a, b in zip(s, u)], [a / b for a, b in zip(v, u)]
        if rounds == 1:
            return u[0], ratio[0], copy[0], 0
        quarters = statistics.quantiles(ratio, n=4), statistics.quantiles(copy, n=4)
        # The error of a median follows from the distance of the quartiles.
        error = max(q[2] - q[0] for q in quarters) * 0.93 / math.sqrt(rounds)
        return statistics.median(u), statistics.median(ratio), statistics.median(copy), error

    def speed(self):
        self.args.safe = ()
        # A shader that reads outside of an array would be timed for what it finds there.
        self.is_small = self.is_small and (self.stage == "vertex" or self.is_for_few)
        self.plan()
        # The rounds of a long shader are fewer, because others use the GPU, too.
        rounds = max(5, min(self.args.rounds, int(200_000 // max(self.time(1, 0)[0], 1))))
        for longer in 1, 3, 6:
            median, ratio, copy, error = self.time(rounds * longer, 400)
            limit = max(0.02, abs(copy - 1) + 3 * error)
            is_clear = limit < 0.04
            # A difference has to come back in a longer measurement.
            if is_clear and (longer > 1 or abs(ratio - 1) <= limit):
                break
        verdict = "slower" if ratio > 1 + limit else "faster" if ratio < 1 - limit else "as fast" if is_clear else "not clear"
        if verdict == "slower" and (reason := self.spelling(rounds * 3)):
            verdict, self.note = SPELLING, reason
        return verdict, median, ratio, copy, error

    def spelling(self, rounds):
        """Looks for a way to write the same work that makes up for the difference. Then no instruction of slag is the reason.

        The Metal compiler orders the same work in another way when the text changes a little, and for some shaders this alone makes a difference.
        """
        if self.rewrite("v", "w", LOOP_TEST, r"if(!(\1))\2"):
            _, slag, other, error = self.time(rounds, 400, "w")
            if other > 1.02 and slag <= other + max(0.01, 3 * error):
                return f"upstream's code takes {other:.3f} of its time with its loops written in the other way"
        if self.rewrite("s", "x", FUNCTION, r"__attribute__((always_inline)) \1"):
            _, _, other, error = self.time(rounds, 400, "x")
            if other <= 1 + max(0.01, 3 * error):
                return f"slag's code takes {other:.3f} of upstream's time when the Metal compiler has to inline its functions first"
        return ""

    def rewrite(self, job, new, pattern, replacement):
        """Adds a job with the code of another one, written in another way. Gives whether there is anything to write differently."""
        lines = [line.split() for line in self.lines if line.split()[1] in (job, f"{job}q")]
        path = self.folder / f"{new}.run.metal"
        text, count = pattern.subn(replacement, pathlib.Path(next(w[2] for w in lines if w[0] == "program")).read_text())
        path.write_text(text)
        for words in lines:
            words[1:] = [new + word[1:] if word in (job, f"{job}q") else word for word in words[1:]]
            self.lines.append(" ".join([*words[:2], str(path), *words[3:]] if words[0] == "program" else words))
        return count > 0


def main():
    names = sorted(p.stem for p in shader_collections.FOLDER.glob("*.json"))
    parser = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    parser.add_argument("--root", type=pathlib.Path, required=True)
    parser.add_argument("--slangc", required=True)
    parser.add_argument("--slagc", default=os.environ.get("SLAGC", str(validate.ROOT / "target/release/slagc")))
    parser.add_argument("--metal-run", required=True)
    parser.add_argument("--naga", default=shutil.which("naga"))
    parser.add_argument("--out", type=pathlib.Path, required=True)
    parser.add_argument("--target", action="append", choices=["metal", "spirv", "wgsl"])
    parser.add_argument("--only", default="", help="only files whose path contains this text")
    parser.add_argument("--rounds", type=int, default=25)
    parser.add_argument("--jobs", type=int, default=os.cpu_count())
    parser.add_argument("--no-time", action="store_true")
    parser.add_argument("collections", nargs="*", metavar="COLLECTION", help=", ".join(names))
    args = parser.parse_args()
    validate.use_compiler(args.slangc)
    if {"spirv", "wgsl"} & set(args.target or []) and not args.naga:
        sys.exit("naga is not on the path, and --naga does not say where it is")
    if "spirv" in (args.target or []) and not shutil.which("spirv-opt"):
        sys.exit("spirv-opt is not on the path")
    args.out = args.out.resolve()
    has_failed = False
    for name in args.collections or names:
        path = pathlib.Path(name) if name.endswith(".json") else shader_collections.FOLDER / f"{name}.json"
        collection = json.loads(path.read_text())
        shader_collections.check_revisions(collection, args.root)
        for target in args.target or ["metal"]:
            folder = args.out / path.stem
            folder.mkdir(parents=True, exist_ok=True)
            found = [p for p in shader_collections.programs(collection, args.root, folder) if p[2] in ("compute", "vertex", "fragment") and args.only in str(p[0])]
            jobs = [Comparison(args, folder, target, p) for p in found]
            with concurrent.futures.ThreadPoolExecutor(args.jobs) as pool:
                reasons = list(pool.map(Comparison.compile, jobs))
            rows = []
            for job, reason in zip(jobs, reasons):
                state, note, speed, numbers = "not compared", reason, "", []
                if not reason:
                    try:
                        state, note = job.judge()
                        if not args.no_time and job.can_run:
                            speed, *numbers = job.speed()
                            if speed == SPELLING:
                                note = ", ".join(filter(None, (note, job.note)))
                    except Unsupported as error:
                        note = f"{note} {error}".strip()
                    except Exception as error:
                        # One shader that this tool cannot take must not cost the results of all others.
                        state, note, has_failed = "not compared", f"this tool fails: {error!r}", True
                rows.append([job.stage, job.name, state, speed, *(f"{n:.4g}" for n in numbers), *[""] * (4 - len(numbers)), note])
                print("\t".join(rows[-1]), flush=True) if args.only else None
            head = "stage\tshader\tresult\tspeed\tmicroseconds\tratio\tratio of the copy\terror\tnote\n"
            (folder / f"{target}.tsv").write_text(head + "".join("\t".join(r) + "\n" for r in rows))
            print(f"{path.stem} {target}: {len(rows)} shaders")
            for column, title in (2, "results"), (3, "speed"):
                counts = collections.Counter(r[column] for r in rows if r[column])
                print(f"  {title}: " + ", ".join(f"{n} {s}" for s, n in counts.most_common()))
            if ratios := [float(r[5]) for r in rows if r[5]]:
                copies = [float(r[6]) for r in rows if r[6]]
                print(f"  slag / upstream: median {statistics.median(ratios):.3f}, {min(ratios):.3f} to {max(ratios):.3f}")
                print(f"  upstream / upstream: median {statistics.median(copies):.3f}, {min(copies):.3f} to {max(copies):.3f}")
            for r in rows:
                if r[2] == "different" or r[3] == "slower":
                    has_failed = True
                    print(f"  {r[2]}, {r[3]} {r[5]}: {r[1]} {r[8]}")
    sys.exit(1 if has_failed else 0)


if __name__ == "__main__":
    main()
