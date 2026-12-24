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

/// What the operations read and write, as the attributes of their declarations say it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Attr {
    None,
    ReadNone,
    ReadOnly,
    NoDuplicate,
    NoReturn,
    ArgMemOnly,
}

/// One operation of `dx.op`.
pub struct Row {
    /// Empty for a number without an operation.
    pub name: &'static str,
    /// The part of the function's name behind `dx.op.`.
    pub class: &'static str,
    /// A letter for each type the operation exists for, and behind `<` for each type its vectors can have.
    pub overloads: &'static str,
    /// A letter for the result and for each parameter behind the number of the operation.
    pub types: &'static str,
    /// The names of those parameters.
    pub params: &'static str,
    pub attr: Attr,
    /// The first shader model 6 that has the operation.
    pub minor: u8,
    /// Bits of `stage`. None means every stage.
    pub stages: u16,
}

#[allow(clippy::too_many_arguments)]
const fn row(
    name: &'static str,
    class: &'static str,
    overloads: &'static str,
    types: &'static str,
    params: &'static str,
    attr: Attr,
    minor: u8,
    stages: u16,
) -> Row {
    Row {
        name,
        class,
        overloads,
        types,
        params,
        attr,
        minor,
        stages,
    }
}

/// The bits of `Row::stages`.
#[allow(dead_code)]
pub mod stage {
    pub const VERTEX: u16 = 0x1;
    pub const PIXEL: u16 = 0x2;
    pub const GEOMETRY: u16 = 0x4;
    pub const HULL: u16 = 0x8;
    pub const DOMAIN: u16 = 0x10;
    pub const COMPUTE: u16 = 0x20;
    pub const AMPLIFICATION: u16 = 0x40;
    pub const MESH: u16 = 0x80;
    pub const LIBRARY: u16 = 0x100;
    pub const NODE: u16 = 0x200;
    pub const RAYGENERATION: u16 = 0x400;
    pub const INTERSECTION: u16 = 0x800;
    pub const ANYHIT: u16 = 0x1000;
    pub const CLOSESTHIT: u16 = 0x2000;
    pub const MISS: u16 = 0x4000;
    pub const CALLABLE: u16 = 0x8000;
}

/// The numbers of the operations.
#[allow(dead_code)]
pub mod op {
    pub const TEMP_REG_LOAD: u16 = 0;
    pub const TEMP_REG_STORE: u16 = 1;
    pub const MIN_PREC_X_REG_LOAD: u16 = 2;
    pub const MIN_PREC_X_REG_STORE: u16 = 3;
    pub const LOAD_INPUT: u16 = 4;
    pub const STORE_OUTPUT: u16 = 5;
    pub const F_ABS: u16 = 6;
    pub const SATURATE: u16 = 7;
    pub const IS_NAN: u16 = 8;
    pub const IS_INF: u16 = 9;
    pub const IS_FINITE: u16 = 10;
    pub const IS_NORMAL: u16 = 11;
    pub const COS: u16 = 12;
    pub const SIN: u16 = 13;
    pub const TAN: u16 = 14;
    pub const ACOS: u16 = 15;
    pub const ASIN: u16 = 16;
    pub const ATAN: u16 = 17;
    pub const HCOS: u16 = 18;
    pub const HSIN: u16 = 19;
    pub const HTAN: u16 = 20;
    pub const EXP: u16 = 21;
    pub const FRC: u16 = 22;
    pub const LOG: u16 = 23;
    pub const SQRT: u16 = 24;
    pub const RSQRT: u16 = 25;
    pub const ROUND_NE: u16 = 26;
    pub const ROUND_NI: u16 = 27;
    pub const ROUND_PI: u16 = 28;
    pub const ROUND_Z: u16 = 29;
    pub const BFREV: u16 = 30;
    pub const COUNTBITS: u16 = 31;
    pub const FIRSTBIT_LO: u16 = 32;
    pub const FIRSTBIT_HI: u16 = 33;
    pub const FIRSTBIT_S_HI: u16 = 34;
    pub const F_MAX: u16 = 35;
    pub const F_MIN: u16 = 36;
    pub const I_MAX: u16 = 37;
    pub const I_MIN: u16 = 38;
    pub const U_MAX: u16 = 39;
    pub const U_MIN: u16 = 40;
    pub const I_MUL: u16 = 41;
    pub const U_MUL: u16 = 42;
    pub const U_DIV: u16 = 43;
    pub const U_ADDC: u16 = 44;
    pub const U_SUBB: u16 = 45;
    pub const FMAD: u16 = 46;
    pub const FMA: u16 = 47;
    pub const IMAD: u16 = 48;
    pub const UMAD: u16 = 49;
    pub const MSAD: u16 = 50;
    pub const IBFE: u16 = 51;
    pub const UBFE: u16 = 52;
    pub const BFI: u16 = 53;
    pub const DOT2: u16 = 54;
    pub const DOT3: u16 = 55;
    pub const DOT4: u16 = 56;
    pub const CREATE_HANDLE: u16 = 57;
    pub const CBUFFER_LOAD: u16 = 58;
    pub const CBUFFER_LOAD_LEGACY: u16 = 59;
    pub const SAMPLE: u16 = 60;
    pub const SAMPLE_BIAS: u16 = 61;
    pub const SAMPLE_LEVEL: u16 = 62;
    pub const SAMPLE_GRAD: u16 = 63;
    pub const SAMPLE_CMP: u16 = 64;
    pub const SAMPLE_CMP_LEVEL_ZERO: u16 = 65;
    pub const TEXTURE_LOAD: u16 = 66;
    pub const TEXTURE_STORE: u16 = 67;
    pub const BUFFER_LOAD: u16 = 68;
    pub const BUFFER_STORE: u16 = 69;
    pub const BUFFER_UPDATE_COUNTER: u16 = 70;
    pub const CHECK_ACCESS_FULLY_MAPPED: u16 = 71;
    pub const GET_DIMENSIONS: u16 = 72;
    pub const TEXTURE_GATHER: u16 = 73;
    pub const TEXTURE_GATHER_CMP: u16 = 74;
    pub const TEXTURE2DMS_GET_SAMPLE_POSITION: u16 = 75;
    pub const RENDER_TARGET_GET_SAMPLE_POSITION: u16 = 76;
    pub const RENDER_TARGET_GET_SAMPLE_COUNT: u16 = 77;
    pub const ATOMIC_BIN_OP: u16 = 78;
    pub const ATOMIC_COMPARE_EXCHANGE: u16 = 79;
    pub const BARRIER: u16 = 80;
    pub const CALCULATE_LOD: u16 = 81;
    pub const DISCARD: u16 = 82;
    pub const DERIV_COARSE_X: u16 = 83;
    pub const DERIV_COARSE_Y: u16 = 84;
    pub const DERIV_FINE_X: u16 = 85;
    pub const DERIV_FINE_Y: u16 = 86;
    pub const EVAL_SNAPPED: u16 = 87;
    pub const EVAL_SAMPLE_INDEX: u16 = 88;
    pub const EVAL_CENTROID: u16 = 89;
    pub const SAMPLE_INDEX: u16 = 90;
    pub const COVERAGE: u16 = 91;
    pub const INNER_COVERAGE: u16 = 92;
    pub const THREAD_ID: u16 = 93;
    pub const GROUP_ID: u16 = 94;
    pub const THREAD_ID_IN_GROUP: u16 = 95;
    pub const FLATTENED_THREAD_ID_IN_GROUP: u16 = 96;
    pub const EMIT_STREAM: u16 = 97;
    pub const CUT_STREAM: u16 = 98;
    pub const EMIT_THEN_CUT_STREAM: u16 = 99;
    pub const GS_INSTANCE_ID: u16 = 100;
    pub const MAKE_DOUBLE: u16 = 101;
    pub const SPLIT_DOUBLE: u16 = 102;
    pub const LOAD_OUTPUT_CONTROL_POINT: u16 = 103;
    pub const LOAD_PATCH_CONSTANT: u16 = 104;
    pub const DOMAIN_LOCATION: u16 = 105;
    pub const STORE_PATCH_CONSTANT: u16 = 106;
    pub const OUTPUT_CONTROL_POINT_ID: u16 = 107;
    pub const PRIMITIVE_ID: u16 = 108;
    pub const CYCLE_COUNTER_LEGACY: u16 = 109;
    pub const WAVE_IS_FIRST_LANE: u16 = 110;
    pub const WAVE_GET_LANE_INDEX: u16 = 111;
    pub const WAVE_GET_LANE_COUNT: u16 = 112;
    pub const WAVE_ANY_TRUE: u16 = 113;
    pub const WAVE_ALL_TRUE: u16 = 114;
    pub const WAVE_ACTIVE_ALL_EQUAL: u16 = 115;
    pub const WAVE_ACTIVE_BALLOT: u16 = 116;
    pub const WAVE_READ_LANE_AT: u16 = 117;
    pub const WAVE_READ_LANE_FIRST: u16 = 118;
    pub const WAVE_ACTIVE_OP: u16 = 119;
    pub const WAVE_ACTIVE_BIT: u16 = 120;
    pub const WAVE_PREFIX_OP: u16 = 121;
    pub const QUAD_READ_LANE_AT: u16 = 122;
    pub const QUAD_OP: u16 = 123;
    pub const BITCAST_I16TO_F16: u16 = 124;
    pub const BITCAST_F16TO_I16: u16 = 125;
    pub const BITCAST_I32TO_F32: u16 = 126;
    pub const BITCAST_F32TO_I32: u16 = 127;
    pub const BITCAST_I64TO_F64: u16 = 128;
    pub const BITCAST_F64TO_I64: u16 = 129;
    pub const LEGACY_F32_TO_F16: u16 = 130;
    pub const LEGACY_F16_TO_F32: u16 = 131;
    pub const LEGACY_DOUBLE_TO_FLOAT: u16 = 132;
    pub const LEGACY_DOUBLE_TO_S_INT32: u16 = 133;
    pub const LEGACY_DOUBLE_TO_U_INT32: u16 = 134;
    pub const WAVE_ALL_BIT_COUNT: u16 = 135;
    pub const WAVE_PREFIX_BIT_COUNT: u16 = 136;
    pub const ATTRIBUTE_AT_VERTEX: u16 = 137;
    pub const VIEW_ID: u16 = 138;
    pub const RAW_BUFFER_LOAD: u16 = 139;
    pub const RAW_BUFFER_STORE: u16 = 140;
    pub const INSTANCE_ID: u16 = 141;
    pub const INSTANCE_INDEX: u16 = 142;
    pub const HIT_KIND: u16 = 143;
    pub const RAY_FLAGS: u16 = 144;
    pub const DISPATCH_RAYS_INDEX: u16 = 145;
    pub const DISPATCH_RAYS_DIMENSIONS: u16 = 146;
    pub const WORLD_RAY_ORIGIN: u16 = 147;
    pub const WORLD_RAY_DIRECTION: u16 = 148;
    pub const OBJECT_RAY_ORIGIN: u16 = 149;
    pub const OBJECT_RAY_DIRECTION: u16 = 150;
    pub const OBJECT_TO_WORLD: u16 = 151;
    pub const WORLD_TO_OBJECT: u16 = 152;
    pub const RAY_T_MIN: u16 = 153;
    pub const RAY_T_CURRENT: u16 = 154;
    pub const IGNORE_HIT: u16 = 155;
    pub const ACCEPT_HIT_AND_END_SEARCH: u16 = 156;
    pub const TRACE_RAY: u16 = 157;
    pub const REPORT_HIT: u16 = 158;
    pub const CALL_SHADER: u16 = 159;
    pub const CREATE_HANDLE_FOR_LIB: u16 = 160;
    pub const PRIMITIVE_INDEX: u16 = 161;
    pub const DOT2_ADD_HALF: u16 = 162;
    pub const DOT4_ADD_I8_PACKED: u16 = 163;
    pub const DOT4_ADD_U8_PACKED: u16 = 164;
    pub const WAVE_MATCH: u16 = 165;
    pub const WAVE_MULTI_PREFIX_OP: u16 = 166;
    pub const WAVE_MULTI_PREFIX_BIT_COUNT: u16 = 167;
    pub const SET_MESH_OUTPUT_COUNTS: u16 = 168;
    pub const EMIT_INDICES: u16 = 169;
    pub const GET_MESH_PAYLOAD: u16 = 170;
    pub const STORE_VERTEX_OUTPUT: u16 = 171;
    pub const STORE_PRIMITIVE_OUTPUT: u16 = 172;
    pub const DISPATCH_MESH: u16 = 173;
    pub const WRITE_SAMPLER_FEEDBACK: u16 = 174;
    pub const WRITE_SAMPLER_FEEDBACK_BIAS: u16 = 175;
    pub const WRITE_SAMPLER_FEEDBACK_LEVEL: u16 = 176;
    pub const WRITE_SAMPLER_FEEDBACK_GRAD: u16 = 177;
    pub const ALLOCATE_RAY_QUERY: u16 = 178;
    pub const RAY_QUERY_TRACE_RAY_INLINE: u16 = 179;
    pub const RAY_QUERY_PROCEED: u16 = 180;
    pub const RAY_QUERY_ABORT: u16 = 181;
    pub const RAY_QUERY_COMMIT_NON_OPAQUE_TRIANGLE_HIT: u16 = 182;
    pub const RAY_QUERY_COMMIT_PROCEDURAL_PRIMITIVE_HIT: u16 = 183;
    pub const RAY_QUERY_COMMITTED_STATUS: u16 = 184;
    pub const RAY_QUERY_CANDIDATE_TYPE: u16 = 185;
    pub const RAY_QUERY_CANDIDATE_OBJECT_TO_WORLD3X4: u16 = 186;
    pub const RAY_QUERY_CANDIDATE_WORLD_TO_OBJECT3X4: u16 = 187;
    pub const RAY_QUERY_COMMITTED_OBJECT_TO_WORLD3X4: u16 = 188;
    pub const RAY_QUERY_COMMITTED_WORLD_TO_OBJECT3X4: u16 = 189;
    pub const RAY_QUERY_CANDIDATE_PROCEDURAL_PRIMITIVE_NON_OPAQUE: u16 = 190;
    pub const RAY_QUERY_CANDIDATE_TRIANGLE_FRONT_FACE: u16 = 191;
    pub const RAY_QUERY_COMMITTED_TRIANGLE_FRONT_FACE: u16 = 192;
    pub const RAY_QUERY_CANDIDATE_TRIANGLE_BARYCENTRICS: u16 = 193;
    pub const RAY_QUERY_COMMITTED_TRIANGLE_BARYCENTRICS: u16 = 194;
    pub const RAY_QUERY_RAY_FLAGS: u16 = 195;
    pub const RAY_QUERY_WORLD_RAY_ORIGIN: u16 = 196;
    pub const RAY_QUERY_WORLD_RAY_DIRECTION: u16 = 197;
    pub const RAY_QUERY_RAY_T_MIN: u16 = 198;
    pub const RAY_QUERY_CANDIDATE_TRIANGLE_RAY_T: u16 = 199;
    pub const RAY_QUERY_COMMITTED_RAY_T: u16 = 200;
    pub const RAY_QUERY_CANDIDATE_INSTANCE_INDEX: u16 = 201;
    pub const RAY_QUERY_CANDIDATE_INSTANCE_ID: u16 = 202;
    pub const RAY_QUERY_CANDIDATE_GEOMETRY_INDEX: u16 = 203;
    pub const RAY_QUERY_CANDIDATE_PRIMITIVE_INDEX: u16 = 204;
    pub const RAY_QUERY_CANDIDATE_OBJECT_RAY_ORIGIN: u16 = 205;
    pub const RAY_QUERY_CANDIDATE_OBJECT_RAY_DIRECTION: u16 = 206;
    pub const RAY_QUERY_COMMITTED_INSTANCE_INDEX: u16 = 207;
    pub const RAY_QUERY_COMMITTED_INSTANCE_ID: u16 = 208;
    pub const RAY_QUERY_COMMITTED_GEOMETRY_INDEX: u16 = 209;
    pub const RAY_QUERY_COMMITTED_PRIMITIVE_INDEX: u16 = 210;
    pub const RAY_QUERY_COMMITTED_OBJECT_RAY_ORIGIN: u16 = 211;
    pub const RAY_QUERY_COMMITTED_OBJECT_RAY_DIRECTION: u16 = 212;
    pub const GEOMETRY_INDEX: u16 = 213;
    pub const RAY_QUERY_CANDIDATE_INSTANCE_CONTRIBUTION_TO_HIT_GROUP_INDEX: u16 = 214;
    pub const RAY_QUERY_COMMITTED_INSTANCE_CONTRIBUTION_TO_HIT_GROUP_INDEX: u16 = 215;
    pub const ANNOTATE_HANDLE: u16 = 216;
    pub const CREATE_HANDLE_FROM_BINDING: u16 = 217;
    pub const CREATE_HANDLE_FROM_HEAP: u16 = 218;
    pub const UNPACK4X8: u16 = 219;
    pub const PACK4X8: u16 = 220;
    pub const IS_HELPER_LANE: u16 = 221;
    pub const QUAD_VOTE: u16 = 222;
    pub const TEXTURE_GATHER_RAW: u16 = 223;
    pub const SAMPLE_CMP_LEVEL: u16 = 224;
    pub const TEXTURE_STORE_SAMPLE: u16 = 225;
    pub const ALLOCATE_NODE_OUTPUT_RECORDS: u16 = 238;
    pub const GET_NODE_RECORD_PTR: u16 = 239;
    pub const INCREMENT_OUTPUT_COUNT: u16 = 240;
    pub const OUTPUT_COMPLETE: u16 = 241;
    pub const GET_INPUT_RECORD_COUNT: u16 = 242;
    pub const FINISHED_CROSS_GROUP_SHARING: u16 = 243;
    pub const BARRIER_BY_MEMORY_TYPE: u16 = 244;
    pub const BARRIER_BY_MEMORY_HANDLE: u16 = 245;
    pub const BARRIER_BY_NODE_RECORD_HANDLE: u16 = 246;
    pub const CREATE_NODE_OUTPUT_HANDLE: u16 = 247;
    pub const INDEX_NODE_HANDLE: u16 = 248;
    pub const ANNOTATE_NODE_HANDLE: u16 = 249;
    pub const CREATE_NODE_INPUT_RECORD_HANDLE: u16 = 250;
    pub const ANNOTATE_NODE_RECORD_HANDLE: u16 = 251;
    pub const NODE_OUTPUT_IS_VALID: u16 = 252;
    pub const GET_REMAINING_RECURSION_LEVELS: u16 = 253;
    pub const SAMPLE_CMP_GRAD: u16 = 254;
    pub const SAMPLE_CMP_BIAS: u16 = 255;
    pub const START_VERTEX_LOCATION: u16 = 256;
    pub const START_INSTANCE_LOCATION: u16 = 257;
    pub const ALLOCATE_RAY_QUERY2: u16 = 258;
    pub const HIT_OBJECT_TRACE_RAY: u16 = 262;
    pub const HIT_OBJECT_FROM_RAY_QUERY: u16 = 263;
    pub const HIT_OBJECT_FROM_RAY_QUERY_WITH_ATTRS: u16 = 264;
    pub const HIT_OBJECT_MAKE_MISS: u16 = 265;
    pub const HIT_OBJECT_MAKE_NOP: u16 = 266;
    pub const HIT_OBJECT_INVOKE: u16 = 267;
    pub const MAYBE_REORDER_THREAD: u16 = 268;
    pub const HIT_OBJECT_IS_MISS: u16 = 269;
    pub const HIT_OBJECT_IS_HIT: u16 = 270;
    pub const HIT_OBJECT_IS_NOP: u16 = 271;
    pub const HIT_OBJECT_RAY_FLAGS: u16 = 272;
    pub const HIT_OBJECT_RAY_T_MIN: u16 = 273;
    pub const HIT_OBJECT_RAY_T_CURRENT: u16 = 274;
    pub const HIT_OBJECT_WORLD_RAY_ORIGIN: u16 = 275;
    pub const HIT_OBJECT_WORLD_RAY_DIRECTION: u16 = 276;
    pub const HIT_OBJECT_OBJECT_RAY_ORIGIN: u16 = 277;
    pub const HIT_OBJECT_OBJECT_RAY_DIRECTION: u16 = 278;
    pub const HIT_OBJECT_OBJECT_TO_WORLD3X4: u16 = 279;
    pub const HIT_OBJECT_WORLD_TO_OBJECT3X4: u16 = 280;
    pub const HIT_OBJECT_GEOMETRY_INDEX: u16 = 281;
    pub const HIT_OBJECT_INSTANCE_INDEX: u16 = 282;
    pub const HIT_OBJECT_INSTANCE_ID: u16 = 283;
    pub const HIT_OBJECT_PRIMITIVE_INDEX: u16 = 284;
    pub const HIT_OBJECT_HIT_KIND: u16 = 285;
    pub const HIT_OBJECT_SHADER_TABLE_INDEX: u16 = 286;
    pub const HIT_OBJECT_SET_SHADER_TABLE_INDEX: u16 = 287;
    pub const HIT_OBJECT_LOAD_LOCAL_ROOT_TABLE_CONSTANT: u16 = 288;
    pub const HIT_OBJECT_ATTRIBUTES: u16 = 289;
    pub const RAW_BUFFER_VECTOR_LOAD: u16 = 303;
    pub const RAW_BUFFER_VECTOR_STORE: u16 = 304;
    pub const VECTOR_REDUCE_AND: u16 = 309;
    pub const VECTOR_REDUCE_OR: u16 = 310;
    pub const F_DOT: u16 = 311;
    pub const GET_GROUP_WAVE_INDEX: u16 = 312;
    pub const GET_GROUP_WAVE_COUNT: u16 = 313;
    pub const CLUSTER_ID: u16 = 314;
    pub const RAY_QUERY_CANDIDATE_CLUSTER_ID: u16 = 315;
    pub const RAY_QUERY_COMMITTED_CLUSTER_ID: u16 = 316;
    pub const HIT_OBJECT_CLUSTER_ID: u16 = 317;
    pub const TRIANGLE_OBJECT_POSITION: u16 = 318;
    pub const RAY_QUERY_CANDIDATE_TRIANGLE_OBJECT_POSITION: u16 = 319;
    pub const RAY_QUERY_COMMITTED_TRIANGLE_OBJECT_POSITION: u16 = 320;
    pub const HIT_OBJECT_TRIANGLE_OBJECT_POSITION: u16 = 321;
    pub const LIN_ALG_MATRIX_MULTIPLY_ACCUMULATE: u16 = 322;
    pub const LIN_ALG_FILL_MATRIX: u16 = 323;
    pub const LIN_ALG_COPY_CONVERT_MATRIX: u16 = 324;
    pub const LIN_ALG_MATRIX_LOAD_FROM_DESCRIPTOR: u16 = 325;
    pub const LIN_ALG_MATRIX_LOAD_FROM_MEMORY: u16 = 326;
    pub const LIN_ALG_MATRIX_LENGTH: u16 = 327;
    pub const LIN_ALG_MATRIX_GET_COORDINATE: u16 = 328;
    pub const LIN_ALG_MATRIX_GET_ELEMENT: u16 = 329;
    pub const LIN_ALG_MATRIX_SET_ELEMENT: u16 = 330;
    pub const LIN_ALG_MATRIX_STORE_TO_DESCRIPTOR: u16 = 331;
    pub const LIN_ALG_MATRIX_STORE_TO_MEMORY: u16 = 332;
    pub const LIN_ALG_MATRIX_QUERY_ACCUMULATOR_LAYOUT: u16 = 333;
    pub const LIN_ALG_MATRIX_MULTIPLY: u16 = 334;
    pub const LIN_ALG_MATRIX_ACCUMULATE: u16 = 335;
    pub const LIN_ALG_MAT_VEC_MUL: u16 = 336;
    pub const LIN_ALG_MAT_VEC_MUL_ADD: u16 = 337;
    pub const LIN_ALG_MATRIX_ACCUMULATE_TO_DESCRIPTOR: u16 = 338;
    pub const LIN_ALG_MATRIX_ACCUMULATE_TO_MEMORY: u16 = 339;
    pub const LIN_ALG_MATRIX_OUTER_PRODUCT: u16 = 340;
    pub const LIN_ALG_CONVERT: u16 = 341;
    pub const LIN_ALG_VECTOR_ACCUMULATE_TO_DESCRIPTOR: u16 = 342;
    pub const DEBUG_BREAK: u16 = 343;
    pub const IS_DEBUGGING_ENABLED: u16 = 344;
}

/// Every operation, by its number.
#[rustfmt::skip]
pub static OPS: &[Row] = &[
    row("TempRegLoad", "tempRegLoad", "hfwi", "oi", "index", Attr::ReadOnly, 0, 0x0),
    row("TempRegStore", "tempRegStore", "hfwi", "vio", "index,value", Attr::None, 0, 0x0),
    row("MinPrecXRegLoad", "minPrecXRegLoad", "hw", "opic", "regIndex,index,component", Attr::ReadOnly, 0, 0x0),
    row("MinPrecXRegStore", "minPrecXRegStore", "hw", "vpico", "regIndex,index,component,value", Attr::None, 0, 0x0),
    row("LoadInput", "loadInput", "hfwi", "oiici", "inputSigId,rowIndex,colIndex,gsVertexAxis", Attr::ReadNone, 0, 0x0),
    row("StoreOutput", "storeOutput", "hfwi", "viico", "outputSigId,rowIndex,colIndex,value", Attr::None, 0, 0x0),
    row("FAbs", "unary", "hfd<hfd", "oo", "value", Attr::ReadNone, 0, 0x0),
    row("Saturate", "unary", "hfd<hfd", "oo", "value", Attr::ReadNone, 0, 0x0),
    row("IsNaN", "isSpecialFloat", "hf<hf", "Bo", "value", Attr::ReadNone, 0, 0x0),
    row("IsInf", "isSpecialFloat", "hf<hf", "Bo", "value", Attr::ReadNone, 0, 0x0),
    row("IsFinite", "isSpecialFloat", "hf<hf", "Bo", "value", Attr::ReadNone, 0, 0x0),
    row("IsNormal", "isSpecialFloat", "hf<hf", "Bo", "value", Attr::ReadNone, 0, 0x0),
    row("Cos", "unary", "hf<hf", "oo", "value", Attr::ReadNone, 0, 0x0),
    row("Sin", "unary", "hf<hf", "oo", "value", Attr::ReadNone, 0, 0x0),
    row("Tan", "unary", "hf<hf", "oo", "value", Attr::ReadNone, 0, 0x0),
    row("Acos", "unary", "hf<hf", "oo", "value", Attr::ReadNone, 0, 0x0),
    row("Asin", "unary", "hf<hf", "oo", "value", Attr::ReadNone, 0, 0x0),
    row("Atan", "unary", "hf<hf", "oo", "value", Attr::ReadNone, 0, 0x0),
    row("Hcos", "unary", "hf<hf", "oo", "value", Attr::ReadNone, 0, 0x0),
    row("Hsin", "unary", "hf<hf", "oo", "value", Attr::ReadNone, 0, 0x0),
    row("Htan", "unary", "hf<hf", "oo", "value", Attr::ReadNone, 0, 0x0),
    row("Exp", "unary", "hf<hf", "oo", "value", Attr::ReadNone, 0, 0x0),
    row("Frc", "unary", "hf<hf", "oo", "value", Attr::ReadNone, 0, 0x0),
    row("Log", "unary", "hf<hf", "oo", "value", Attr::ReadNone, 0, 0x0),
    row("Sqrt", "unary", "hf<hf", "oo", "value", Attr::ReadNone, 0, 0x0),
    row("Rsqrt", "unary", "hf<hf", "oo", "value", Attr::ReadNone, 0, 0x0),
    row("Round_ne", "unary", "hf<hf", "oo", "value", Attr::ReadNone, 0, 0x0),
    row("Round_ni", "unary", "hf<hf", "oo", "value", Attr::ReadNone, 0, 0x0),
    row("Round_pi", "unary", "hf<hf", "oo", "value", Attr::ReadNone, 0, 0x0),
    row("Round_z", "unary", "hf<hf", "oo", "value", Attr::ReadNone, 0, 0x0),
    row("Bfrev", "unary", "wil<wil", "oo", "value", Attr::ReadNone, 0, 0x0),
    row("Countbits", "unaryBits", "wil<wil", "Io", "value", Attr::ReadNone, 0, 0x0),
    row("FirstbitLo", "unaryBits", "wil<wil", "Io", "value", Attr::ReadNone, 0, 0x0),
    row("FirstbitHi", "unaryBits", "wil<wil", "Io", "value", Attr::ReadNone, 0, 0x0),
    row("FirstbitSHi", "unaryBits", "wil<wil", "Io", "value", Attr::ReadNone, 0, 0x0),
    row("FMax", "binary", "hfd<hfd", "ooo", "a,b", Attr::ReadNone, 0, 0x0),
    row("FMin", "binary", "hfd<hfd", "ooo", "a,b", Attr::ReadNone, 0, 0x0),
    row("IMax", "binary", "wil<wil", "ooo", "a,b", Attr::ReadNone, 0, 0x0),
    row("IMin", "binary", "wil<wil", "ooo", "a,b", Attr::ReadNone, 0, 0x0),
    row("UMax", "binary", "wil<wil", "ooo", "a,b", Attr::ReadNone, 0, 0x0),
    row("UMin", "binary", "wil<wil", "ooo", "a,b", Attr::ReadNone, 0, 0x0),
    row("IMul", "binaryWithTwoOuts", "i", "2oo", "a,b", Attr::ReadNone, 0, 0x0),
    row("UMul", "binaryWithTwoOuts", "i", "2oo", "a,b", Attr::ReadNone, 0, 0x0),
    row("UDiv", "binaryWithTwoOuts", "i", "2oo", "a,b", Attr::ReadNone, 0, 0x0),
    row("UAddc", "binaryWithCarryOrBorrow", "i", "Yoo", "a,b", Attr::ReadNone, 0, 0x0),
    row("USubb", "binaryWithCarryOrBorrow", "i", "Yoo", "a,b", Attr::ReadNone, 0, 0x0),
    row("FMad", "tertiary", "hfd<hfd", "oooo", "a,b,c", Attr::ReadNone, 0, 0x0),
    row("Fma", "tertiary", "d<d", "oooo", "a,b,c", Attr::ReadNone, 0, 0x0),
    row("IMad", "tertiary", "wil<wil", "oooo", "a,b,c", Attr::ReadNone, 0, 0x0),
    row("UMad", "tertiary", "wil<wil", "oooo", "a,b,c", Attr::ReadNone, 0, 0x0),
    row("Msad", "tertiary", "i", "oooo", "a,b,c", Attr::ReadNone, 0, 0x0),
    row("Ibfe", "tertiary", "i", "oooo", "a,b,c", Attr::ReadNone, 0, 0x0),
    row("Ubfe", "tertiary", "i", "oooo", "a,b,c", Attr::ReadNone, 0, 0x0),
    row("Bfi", "quaternary", "i", "ooooo", "width,offset,value,replacedValue", Attr::ReadNone, 0, 0x0),
    row("Dot2", "dot2", "hf", "ooooo", "ax,ay,bx,by", Attr::ReadNone, 0, 0x0),
    row("Dot3", "dot3", "hf", "ooooooo", "ax,ay,az,bx,by,bz", Attr::ReadNone, 0, 0x0),
    row("Dot4", "dot4", "hf", "ooooooooo", "ax,ay,az,aw,bx,by,bz,bw", Attr::ReadNone, 0, 0x0),
    row("CreateHandle", "createHandle", "v", "Hciib", "resourceClass,rangeId,index,nonUniformIndex", Attr::ReadOnly, 0, 0x0),
    row("CBufferLoad", "cbufferLoad", "hfd8wil", "oHii", "handle,byteOffset,alignment", Attr::ReadOnly, 0, 0x0),
    row("CBufferLoadLegacy", "cbufferLoadLegacy", "hfdwil", "CHi", "handle,regIndex", Attr::ReadOnly, 0, 0x0),
    row("Sample", "sample", "hfwi", "RHHffffiiif", "srv,sampler,coord0,coord1,coord2,coord3,offset0,offset1,offset2,clamp", Attr::ReadOnly, 0, 0x3e2),
    row("SampleBias", "sampleBias", "hfwi", "RHHffffiiiff", "srv,sampler,coord0,coord1,coord2,coord3,offset0,offset1,offset2,bias,clamp", Attr::ReadOnly, 0, 0x3e2),
    row("SampleLevel", "sampleLevel", "hfwi", "RHHffffiiif", "srv,sampler,coord0,coord1,coord2,coord3,offset0,offset1,offset2,LOD", Attr::ReadOnly, 0, 0x0),
    row("SampleGrad", "sampleGrad", "hfwi", "RHHffffiiifffffff", "srv,sampler,coord0,coord1,coord2,coord3,offset0,offset1,offset2,ddx0,ddx1,ddx2,ddy0,ddy1,ddy2,clamp", Attr::ReadOnly, 0, 0x0),
    row("SampleCmp", "sampleCmp", "hf", "RHHffffiiiff", "srv,sampler,coord0,coord1,coord2,coord3,offset0,offset1,offset2,compareValue,clamp", Attr::ReadOnly, 0, 0x3e2),
    row("SampleCmpLevelZero", "sampleCmpLevelZero", "hf", "RHHffffiiif", "srv,sampler,coord0,coord1,coord2,coord3,offset0,offset1,offset2,compareValue", Attr::ReadOnly, 0, 0x0),
    row("TextureLoad", "textureLoad", "hfwi", "RHiiiiiii", "srv,mipLevelOrSampleCount,coord0,coord1,coord2,offset0,offset1,offset2", Attr::ReadOnly, 0, 0x0),
    row("TextureStore", "textureStore", "hfwi", "vHiiiooooc", "srv,coord0,coord1,coord2,value0,value1,value2,value3,mask", Attr::None, 0, 0x0),
    row("BufferLoad", "bufferLoad", "hfwi", "RHii", "srv,index,wot", Attr::ReadOnly, 0, 0x0),
    row("BufferStore", "bufferStore", "hfwi", "vHiiooooc", "uav,coord0,coord1,value0,value1,value2,value3,mask", Attr::None, 0, 0x0),
    row("BufferUpdateCounter", "bufferUpdateCounter", "v", "iHc", "uav,inc", Attr::None, 0, 0x0),
    row("CheckAccessFullyMapped", "checkAccessFullyMapped", "i", "bo", "status", Attr::ReadOnly, 0, 0x0),
    row("GetDimensions", "getDimensions", "v", "DHi", "handle,mipLevel", Attr::ReadOnly, 0, 0x0),
    row("TextureGather", "textureGather", "hfwi", "RHHffffiii", "srv,sampler,coord0,coord1,coord2,coord3,offset0,offset1,channel", Attr::ReadOnly, 0, 0x0),
    row("TextureGatherCmp", "textureGatherCmp", "hfwi", "RHHffffiiif", "srv,sampler,coord0,coord1,coord2,coord3,offset0,offset1,channel,compareValue", Attr::ReadOnly, 0, 0x0),
    row("Texture2DMSGetSamplePosition", "texture2DMSGetSamplePosition", "v", "MHi", "srv,index", Attr::ReadOnly, 0, 0x0),
    row("RenderTargetGetSamplePosition", "renderTargetGetSamplePosition", "v", "Mi", "index", Attr::ReadOnly, 0, 0x2),
    row("RenderTargetGetSampleCount", "renderTargetGetSampleCount", "v", "i", "", Attr::ReadOnly, 0, 0x2),
    row("AtomicBinOp", "atomicBinOp", "li", "oHiiiio", "handle,atomicOp,offset0,offset1,offset2,newValue", Attr::None, 0, 0x0),
    row("AtomicCompareExchange", "atomicCompareExchange", "li", "oHiiioo", "handle,offset0,offset1,offset2,compareValue,newValue", Attr::None, 0, 0x0),
    row("Barrier", "barrier", "v", "vi", "barrierMode", Attr::NoDuplicate, 0, 0x0),
    row("CalculateLOD", "calculateLOD", "f", "fHHooob", "handle,sampler,coord0,coord1,coord2,clamped", Attr::ReadOnly, 0, 0x3e2),
    row("Discard", "discard", "v", "vb", "condition", Attr::None, 0, 0x2),
    row("DerivCoarseX", "unary", "hf<hf", "oo", "value", Attr::ReadNone, 0, 0x3e2),
    row("DerivCoarseY", "unary", "hf<hf", "oo", "value", Attr::ReadNone, 0, 0x3e2),
    row("DerivFineX", "unary", "hf<hf", "oo", "value", Attr::ReadNone, 0, 0x3e2),
    row("DerivFineY", "unary", "hf<hf", "oo", "value", Attr::ReadNone, 0, 0x3e2),
    row("EvalSnapped", "evalSnapped", "hf", "oiicii", "inputSigId,inputRowIndex,inputColIndex,offsetX,offsetY", Attr::ReadNone, 0, 0x2),
    row("EvalSampleIndex", "evalSampleIndex", "hf", "oiici", "inputSigId,inputRowIndex,inputColIndex,sampleIndex", Attr::ReadNone, 0, 0x2),
    row("EvalCentroid", "evalCentroid", "hf", "oiic", "inputSigId,inputRowIndex,inputColIndex", Attr::ReadNone, 0, 0x2),
    row("SampleIndex", "sampleIndex", "i", "o", "", Attr::ReadNone, 0, 0x2),
    row("Coverage", "coverage", "i", "o", "", Attr::ReadNone, 0, 0x2),
    row("InnerCoverage", "innerCoverage", "i", "o", "", Attr::ReadNone, 0, 0x2),
    row("ThreadId", "threadId", "i", "oi", "component", Attr::ReadNone, 0, 0x2e0),
    row("GroupId", "groupId", "i", "oi", "component", Attr::ReadNone, 0, 0x2e0),
    row("ThreadIdInGroup", "threadIdInGroup", "i", "oi", "component", Attr::ReadNone, 0, 0x2e0),
    row("FlattenedThreadIdInGroup", "flattenedThreadIdInGroup", "i", "o", "", Attr::ReadNone, 0, 0x2e0),
    row("EmitStream", "emitStream", "v", "vc", "streamId", Attr::None, 0, 0x4),
    row("CutStream", "cutStream", "v", "vc", "streamId", Attr::None, 0, 0x4),
    row("EmitThenCutStream", "emitThenCutStream", "v", "vc", "streamId", Attr::None, 0, 0x4),
    row("GSInstanceID", "gsInstanceID", "i", "o", "", Attr::ReadNone, 0, 0x4),
    row("MakeDouble", "makeDouble", "d", "oii", "lo,hi", Attr::ReadNone, 0, 0x0),
    row("SplitDouble", "splitDouble", "d", "So", "value", Attr::ReadNone, 0, 0x0),
    row("LoadOutputControlPoint", "loadOutputControlPoint", "hfwi", "oiici", "inputSigId,row,col,index", Attr::ReadNone, 0, 0x18),
    row("LoadPatchConstant", "loadPatchConstant", "hfwi", "oiic", "inputSigId,row,col", Attr::ReadNone, 0, 0x18),
    row("DomainLocation", "domainLocation", "f", "oc", "component", Attr::ReadNone, 0, 0x10),
    row("StorePatchConstant", "storePatchConstant", "hfwi", "viico", "outputSigID,row,col,value", Attr::None, 0, 0x8),
    row("OutputControlPointID", "outputControlPointID", "i", "o", "", Attr::ReadNone, 0, 0x8),
    row("PrimitiveID", "primitiveID", "i", "o", "", Attr::ReadNone, 0, 0x1c),
    row("CycleCounterLegacy", "cycleCounterLegacy", "v", "2", "", Attr::None, 0, 0x0),
    row("WaveIsFirstLane", "waveIsFirstLane", "v", "b", "", Attr::None, 0, 0xffff),
    row("WaveGetLaneIndex", "waveGetLaneIndex", "v", "i", "", Attr::ReadOnly, 0, 0xffff),
    row("WaveGetLaneCount", "waveGetLaneCount", "v", "i", "", Attr::ReadNone, 0, 0xffff),
    row("WaveAnyTrue", "waveAnyTrue", "v", "bb", "cond", Attr::None, 0, 0xffff),
    row("WaveAllTrue", "waveAllTrue", "v", "bb", "cond", Attr::None, 0, 0xffff),
    row("WaveActiveAllEqual", "waveActiveAllEqual", "hfd18wil<hfd18wil", "Bo", "value", Attr::None, 0, 0xffff),
    row("WaveActiveBallot", "waveActiveBallot", "v", "4b", "cond", Attr::None, 0, 0xffff),
    row("WaveReadLaneAt", "waveReadLaneAt", "hfd18wil<hfd18wil", "ooi", "value,lane", Attr::None, 0, 0xffff),
    row("WaveReadLaneFirst", "waveReadLaneFirst", "hfd18wil<hfd18wil", "oo", "value", Attr::None, 0, 0xffff),
    row("WaveActiveOp", "waveActiveOp", "hfd18wil<hfd18wil", "oocc", "value,op,sop", Attr::None, 0, 0xffff),
    row("WaveActiveBit", "waveActiveBit", "8wil<8wil", "ooc", "value,op", Attr::None, 0, 0xffff),
    row("WavePrefixOp", "wavePrefixOp", "hfd8wil<hfd8wil", "oocc", "value,op,sop", Attr::None, 0, 0xffff),
    row("QuadReadLaneAt", "quadReadLaneAt", "hfd18wil<hfd18wil", "ooi", "value,quadLane", Attr::None, 0, 0x3e2),
    row("QuadOp", "quadOp", "hfd8wil<hfd8wil", "ooc", "value,op", Attr::None, 0, 0x3e2),
    row("BitcastI16toF16", "bitcastI16toF16", "v", "hs", "value", Attr::ReadNone, 0, 0x0),
    row("BitcastF16toI16", "bitcastF16toI16", "v", "sh", "value", Attr::ReadNone, 0, 0x0),
    row("BitcastI32toF32", "bitcastI32toF32", "v", "fi", "value", Attr::ReadNone, 0, 0x0),
    row("BitcastF32toI32", "bitcastF32toI32", "v", "if", "value", Attr::ReadNone, 0, 0x0),
    row("BitcastI64toF64", "bitcastI64toF64", "v", "dl", "value", Attr::ReadNone, 0, 0x0),
    row("BitcastF64toI64", "bitcastF64toI64", "v", "ld", "value", Attr::ReadNone, 0, 0x0),
    row("LegacyF32ToF16", "legacyF32ToF16", "v", "if", "value", Attr::ReadNone, 0, 0x0),
    row("LegacyF16ToF32", "legacyF16ToF32", "v", "fi", "value", Attr::ReadNone, 0, 0x0),
    row("LegacyDoubleToFloat", "legacyDoubleToFloat", "v", "fd", "value", Attr::ReadNone, 0, 0x0),
    row("LegacyDoubleToSInt32", "legacyDoubleToSInt32", "v", "id", "value", Attr::ReadNone, 0, 0x0),
    row("LegacyDoubleToUInt32", "legacyDoubleToUInt32", "v", "id", "value", Attr::ReadNone, 0, 0x0),
    row("WaveAllBitCount", "waveAllOp", "v", "ib", "value", Attr::None, 0, 0xffff),
    row("WavePrefixBitCount", "wavePrefixOp", "v", "ib", "value", Attr::None, 0, 0xffff),
    row("AttributeAtVertex", "attributeAtVertex", "hfiw", "oiicc", "inputSigId,inputRowIndex,inputColIndex,VertexID", Attr::ReadNone, 1, 0x2),
    row("ViewID", "viewID", "i", "o", "", Attr::ReadNone, 1, 0x9f),
    row("RawBufferLoad", "rawBufferLoad", "hfwidl", "RHiici", "srv,index,elementOffset,mask,alignment", Attr::ReadOnly, 2, 0x0),
    row("RawBufferStore", "rawBufferStore", "hfwidl", "vHiiooooci", "uav,index,elementOffset,value0,value1,value2,value3,mask,alignment", Attr::None, 2, 0x0),
    row("InstanceID", "instanceID", "i", "o", "", Attr::ReadNone, 3, 0x3900),
    row("InstanceIndex", "instanceIndex", "i", "o", "", Attr::ReadNone, 3, 0x3900),
    row("HitKind", "hitKind", "i", "o", "", Attr::ReadNone, 3, 0x3900),
    row("RayFlags", "rayFlags", "i", "o", "", Attr::ReadNone, 3, 0x7900),
    row("DispatchRaysIndex", "dispatchRaysIndex", "i", "oc", "col", Attr::ReadNone, 3, 0xfd00),
    row("DispatchRaysDimensions", "dispatchRaysDimensions", "i", "oc", "col", Attr::ReadNone, 3, 0xfd00),
    row("WorldRayOrigin", "worldRayOrigin", "f", "oc", "col", Attr::ReadNone, 3, 0x7900),
    row("WorldRayDirection", "worldRayDirection", "f", "oc", "col", Attr::ReadNone, 3, 0x7900),
    row("ObjectRayOrigin", "objectRayOrigin", "f", "oc", "col", Attr::ReadNone, 3, 0x3900),
    row("ObjectRayDirection", "objectRayDirection", "f", "oc", "col", Attr::ReadNone, 3, 0x3900),
    row("ObjectToWorld", "objectToWorld", "f", "oic", "row,col", Attr::ReadNone, 3, 0x3900),
    row("WorldToObject", "worldToObject", "f", "oic", "row,col", Attr::ReadNone, 3, 0x3900),
    row("RayTMin", "rayTMin", "f", "o", "", Attr::ReadNone, 3, 0x7900),
    row("RayTCurrent", "rayTCurrent", "f", "o", "", Attr::ReadOnly, 3, 0x7900),
    row("IgnoreHit", "ignoreHit", "v", "v", "", Attr::NoReturn, 3, 0x1000),
    row("AcceptHitAndEndSearch", "acceptHitAndEndSearch", "v", "v", "", Attr::NoReturn, 3, 0x1000),
    row("TraceRay", "traceRay", "u", "vHiiiiiffffffffo", "AccelerationStructure,RayFlags,InstanceInclusionMask,RayContributionToHitGroupIndex,MultiplierForGeometryContributionToShaderIndex,MissShaderIndex,Origin_X,Origin_Y,Origin_Z,TMin,Direction_X,Direction_Y,Direction_Z,TMax,payload", Attr::None, 3, 0x6500),
    row("ReportHit", "reportHit", "u", "bfio", "THit,HitKind,Attributes", Attr::None, 3, 0x900),
    row("CallShader", "callShader", "u", "vio", "ShaderIndex,Parameter", Attr::None, 3, 0xe500),
    row("CreateHandleForLib", "createHandleForLib", "o", "H?", "Resource", Attr::ReadOnly, 3, 0x0),
    row("PrimitiveIndex", "primitiveIndex", "i", "o", "", Attr::ReadNone, 3, 0x3900),
    row("Dot2AddHalf", "dot2AddHalf", "f", "oohhhh", "acc,ax,ay,bx,by", Attr::ReadNone, 4, 0x0),
    row("Dot4AddI8Packed", "dot4AddPacked", "i", "ooii", "acc,a,b", Attr::ReadNone, 4, 0x0),
    row("Dot4AddU8Packed", "dot4AddPacked", "i", "ooii", "acc,a,b", Attr::ReadNone, 4, 0x0),
    row("WaveMatch", "waveMatch", "hfd8wil<hfd8wil", "4o", "value", Attr::None, 5, 0xffff),
    row("WaveMultiPrefixOp", "waveMultiPrefixOp", "hfd8wil<hfd8wil", "ooiiiicc", "value,mask0,mask1,mask2,mask3,op,sop", Attr::None, 5, 0xffff),
    row("WaveMultiPrefixBitCount", "waveMultiPrefixBitCount", "v", "ibiiii", "value,mask0,mask1,mask2,mask3", Attr::None, 5, 0xffff),
    row("SetMeshOutputCounts", "setMeshOutputCounts", "v", "vii", "numVertices,numPrimitives", Attr::None, 5, 0x80),
    row("EmitIndices", "emitIndices", "v", "viiii", "PrimitiveIndex,VertexIndex0,VertexIndex1,VertexIndex2", Attr::None, 5, 0x80),
    row("GetMeshPayload", "getMeshPayload", "u", "o", "", Attr::ReadOnly, 5, 0x80),
    row("StoreVertexOutput", "storeVertexOutput", "hfwi", "viicoi", "outputSigId,rowIndex,colIndex,value,vertexIndex", Attr::None, 5, 0x80),
    row("StorePrimitiveOutput", "storePrimitiveOutput", "hfwi", "viicoi", "outputSigId,rowIndex,colIndex,value,primitiveIndex", Attr::None, 5, 0x80),
    row("DispatchMesh", "dispatchMesh", "u", "viiio", "threadGroupCountX,threadGroupCountY,threadGroupCountZ,payload", Attr::None, 5, 0x40),
    row("WriteSamplerFeedback", "writeSamplerFeedback", "v", "vHHHfffff", "feedbackTex,sampledTex,sampler,c0,c1,c2,c3,clamp", Attr::None, 5, 0x102),
    row("WriteSamplerFeedbackBias", "writeSamplerFeedbackBias", "v", "vHHHffffff", "feedbackTex,sampledTex,sampler,c0,c1,c2,c3,bias,clamp", Attr::None, 5, 0x102),
    row("WriteSamplerFeedbackLevel", "writeSamplerFeedbackLevel", "v", "vHHHfffff", "feedbackTex,sampledTex,sampler,c0,c1,c2,c3,lod", Attr::None, 5, 0x0),
    row("WriteSamplerFeedbackGrad", "writeSamplerFeedbackGrad", "v", "vHHHfffffffffff", "feedbackTex,sampledTex,sampler,c0,c1,c2,c3,ddx0,ddx1,ddx2,ddy0,ddy1,ddy2,clamp", Attr::None, 5, 0x0),
    row("AllocateRayQuery", "allocateRayQuery", "v", "ii", "constRayFlags", Attr::None, 5, 0x0),
    row("RayQuery_TraceRayInline", "rayQuery_TraceRayInline", "v", "viHiiffffffff", "rayQueryHandle,accelerationStructure,rayFlags,instanceInclusionMask,origin_X,origin_Y,origin_Z,tMin,direction_X,direction_Y,direction_Z,tMax", Attr::None, 5, 0x0),
    row("RayQuery_Proceed", "rayQuery_Proceed", "1", "oi", "rayQueryHandle", Attr::None, 5, 0x0),
    row("RayQuery_Abort", "rayQuery_Abort", "v", "vi", "rayQueryHandle", Attr::None, 5, 0x0),
    row("RayQuery_CommitNonOpaqueTriangleHit", "rayQuery_CommitNonOpaqueTriangleHit", "v", "vi", "rayQueryHandle", Attr::None, 5, 0x0),
    row("RayQuery_CommitProceduralPrimitiveHit", "rayQuery_CommitProceduralPrimitiveHit", "v", "vif", "rayQueryHandle,t", Attr::None, 5, 0x0),
    row("RayQuery_CommittedStatus", "rayQuery_StateScalar", "i", "oi", "rayQueryHandle", Attr::ReadOnly, 5, 0x0),
    row("RayQuery_CandidateType", "rayQuery_StateScalar", "i", "oi", "rayQueryHandle", Attr::ReadOnly, 5, 0x0),
    row("RayQuery_CandidateObjectToWorld3x4", "rayQuery_StateMatrix", "f", "oiic", "rayQueryHandle,row,col", Attr::ReadOnly, 5, 0x0),
    row("RayQuery_CandidateWorldToObject3x4", "rayQuery_StateMatrix", "f", "oiic", "rayQueryHandle,row,col", Attr::ReadOnly, 5, 0x0),
    row("RayQuery_CommittedObjectToWorld3x4", "rayQuery_StateMatrix", "f", "oiic", "rayQueryHandle,row,col", Attr::ReadOnly, 5, 0x0),
    row("RayQuery_CommittedWorldToObject3x4", "rayQuery_StateMatrix", "f", "oiic", "rayQueryHandle,row,col", Attr::ReadOnly, 5, 0x0),
    row("RayQuery_CandidateProceduralPrimitiveNonOpaque", "rayQuery_StateScalar", "1", "oi", "rayQueryHandle", Attr::ReadOnly, 5, 0x0),
    row("RayQuery_CandidateTriangleFrontFace", "rayQuery_StateScalar", "1", "oi", "rayQueryHandle", Attr::ReadOnly, 5, 0x0),
    row("RayQuery_CommittedTriangleFrontFace", "rayQuery_StateScalar", "1", "oi", "rayQueryHandle", Attr::ReadOnly, 5, 0x0),
    row("RayQuery_CandidateTriangleBarycentrics", "rayQuery_StateVector", "f", "oic", "rayQueryHandle,component", Attr::ReadOnly, 5, 0x0),
    row("RayQuery_CommittedTriangleBarycentrics", "rayQuery_StateVector", "f", "oic", "rayQueryHandle,component", Attr::ReadOnly, 5, 0x0),
    row("RayQuery_RayFlags", "rayQuery_StateScalar", "i", "oi", "rayQueryHandle", Attr::ReadOnly, 5, 0x0),
    row("RayQuery_WorldRayOrigin", "rayQuery_StateVector", "f", "oic", "rayQueryHandle,component", Attr::ReadOnly, 5, 0x0),
    row("RayQuery_WorldRayDirection", "rayQuery_StateVector", "f", "oic", "rayQueryHandle,component", Attr::ReadOnly, 5, 0x0),
    row("RayQuery_RayTMin", "rayQuery_StateScalar", "f", "oi", "rayQueryHandle", Attr::ReadOnly, 5, 0x0),
    row("RayQuery_CandidateTriangleRayT", "rayQuery_StateScalar", "f", "oi", "rayQueryHandle", Attr::ReadOnly, 5, 0x0),
    row("RayQuery_CommittedRayT", "rayQuery_StateScalar", "f", "oi", "rayQueryHandle", Attr::ReadOnly, 5, 0x0),
    row("RayQuery_CandidateInstanceIndex", "rayQuery_StateScalar", "i", "oi", "rayQueryHandle", Attr::ReadOnly, 5, 0x0),
    row("RayQuery_CandidateInstanceID", "rayQuery_StateScalar", "i", "oi", "rayQueryHandle", Attr::ReadOnly, 5, 0x0),
    row("RayQuery_CandidateGeometryIndex", "rayQuery_StateScalar", "i", "oi", "rayQueryHandle", Attr::ReadOnly, 5, 0x0),
    row("RayQuery_CandidatePrimitiveIndex", "rayQuery_StateScalar", "i", "oi", "rayQueryHandle", Attr::ReadOnly, 5, 0x0),
    row("RayQuery_CandidateObjectRayOrigin", "rayQuery_StateVector", "f", "oic", "rayQueryHandle,component", Attr::ReadOnly, 5, 0x0),
    row("RayQuery_CandidateObjectRayDirection", "rayQuery_StateVector", "f", "oic", "rayQueryHandle,component", Attr::ReadOnly, 5, 0x0),
    row("RayQuery_CommittedInstanceIndex", "rayQuery_StateScalar", "i", "oi", "rayQueryHandle", Attr::ReadOnly, 5, 0x0),
    row("RayQuery_CommittedInstanceID", "rayQuery_StateScalar", "i", "oi", "rayQueryHandle", Attr::ReadOnly, 5, 0x0),
    row("RayQuery_CommittedGeometryIndex", "rayQuery_StateScalar", "i", "oi", "rayQueryHandle", Attr::ReadOnly, 5, 0x0),
    row("RayQuery_CommittedPrimitiveIndex", "rayQuery_StateScalar", "i", "oi", "rayQueryHandle", Attr::ReadOnly, 5, 0x0),
    row("RayQuery_CommittedObjectRayOrigin", "rayQuery_StateVector", "f", "oic", "rayQueryHandle,component", Attr::ReadOnly, 5, 0x0),
    row("RayQuery_CommittedObjectRayDirection", "rayQuery_StateVector", "f", "oic", "rayQueryHandle,component", Attr::ReadOnly, 5, 0x0),
    row("GeometryIndex", "geometryIndex", "i", "o", "", Attr::ReadNone, 5, 0x3900),
    row("RayQuery_CandidateInstanceContributionToHitGroupIndex", "rayQuery_StateScalar", "i", "oi", "rayQueryHandle", Attr::ReadOnly, 5, 0x0),
    row("RayQuery_CommittedInstanceContributionToHitGroupIndex", "rayQuery_StateScalar", "i", "oi", "rayQueryHandle", Attr::ReadOnly, 5, 0x0),
    row("AnnotateHandle", "annotateHandle", "v", "HHP", "res,props", Attr::ReadNone, 6, 0x0),
    row("CreateHandleFromBinding", "createHandleFromBinding", "v", "HGib", "bind,index,nonUniformIndex", Attr::ReadNone, 6, 0x0),
    row("CreateHandleFromHeap", "createHandleFromHeap", "v", "Hibb", "index,samplerHeap,nonUniformIndex", Attr::ReadNone, 6, 0x0),
    row("Unpack4x8", "unpack4x8", "iw", "Vci", "unpackMode,pk", Attr::ReadNone, 6, 0x0),
    row("Pack4x8", "pack4x8", "iw", "icoooo", "packMode,x,y,z,w", Attr::ReadNone, 6, 0x0),
    row("IsHelperLane", "isHelperLane", "1", "o", "", Attr::ReadOnly, 6, 0x0),
    row("QuadVote", "quadVote", "1", "Bbc", "cond,op", Attr::None, 7, 0x3e2),
    row("TextureGatherRaw", "textureGatherRaw", "wil", "RHHffffii", "srv,sampler,coord0,coord1,coord2,coord3,offset0,offset1", Attr::ReadOnly, 7, 0x0),
    row("SampleCmpLevel", "sampleCmpLevel", "hf", "RHHffffiiiff", "srv,sampler,coord0,coord1,coord2,coord3,offset0,offset1,offset2,compareValue,lod", Attr::ReadOnly, 7, 0x0),
    row("TextureStoreSample", "textureStoreSample", "hfwi", "vHiiiooooci", "srv,coord0,coord1,coord2,value0,value1,value2,value3,mask,sampleIdx", Attr::None, 7, 0x0),
    row("", "", "v", "v", "", Attr::None, 0, 0),
    row("", "", "v", "v", "", Attr::None, 0, 0),
    row("", "", "v", "v", "", Attr::None, 0, 0),
    row("", "", "v", "v", "", Attr::None, 0, 0),
    row("", "", "v", "v", "", Attr::None, 0, 0),
    row("", "", "v", "v", "", Attr::None, 0, 0),
    row("", "", "v", "v", "", Attr::None, 0, 0),
    row("", "", "v", "v", "", Attr::None, 0, 0),
    row("", "", "v", "v", "", Attr::None, 0, 0),
    row("", "", "v", "v", "", Attr::None, 0, 0),
    row("", "", "v", "v", "", Attr::None, 0, 0),
    row("", "", "v", "v", "", Attr::None, 0, 0),
    row("AllocateNodeOutputRecords", "allocateNodeOutputRecords", "v", "WNib", "output,numRecords,perThread", Attr::None, 8, 0x200),
    row("GetNodeRecordPtr", "getNodeRecordPtr", "u", "oWi", "recordhandle,arrayIndex", Attr::ReadNone, 8, 0x200),
    row("IncrementOutputCount", "incrementOutputCount", "v", "vNib", "output,count,perThread", Attr::None, 8, 0x200),
    row("OutputComplete", "outputComplete", "v", "vW", "output", Attr::None, 8, 0x200),
    row("GetInputRecordCount", "getInputRecordCount", "v", "iW", "input", Attr::ReadOnly, 8, 0x200),
    row("FinishedCrossGroupSharing", "finishedCrossGroupSharing", "v", "bW", "input", Attr::None, 8, 0x200),
    row("BarrierByMemoryType", "barrierByMemoryType", "v", "vii", "MemoryTypeFlags,SemanticFlags", Attr::NoDuplicate, 8, 0x0),
    row("BarrierByMemoryHandle", "barrierByMemoryHandle", "v", "vHi", "object,SemanticFlags", Attr::NoDuplicate, 8, 0x0),
    row("BarrierByNodeRecordHandle", "barrierByNodeRecordHandle", "v", "vWi", "object,SemanticFlags", Attr::NoDuplicate, 8, 0x200),
    row("CreateNodeOutputHandle", "createNodeOutputHandle", "v", "Ni", "MetadataIdx", Attr::ReadNone, 8, 0x200),
    row("IndexNodeHandle", "indexNodeHandle", "v", "NNi", "NodeOutputHandle,ArrayIndex", Attr::ReadNone, 8, 0x200),
    row("AnnotateNodeHandle", "annotateNodeHandle", "v", "NNn", "node,props", Attr::ReadNone, 8, 0x200),
    row("CreateNodeInputRecordHandle", "createNodeInputRecordHandle", "v", "Wi", "MetadataIdx", Attr::ReadNone, 8, 0x200),
    row("AnnotateNodeRecordHandle", "annotateNodeRecordHandle", "v", "WWw", "noderecord,props", Attr::ReadNone, 8, 0x200),
    row("NodeOutputIsValid", "nodeOutputIsValid", "v", "bN", "output", Attr::ReadOnly, 8, 0x200),
    row("GetRemainingRecursionLevels", "getRemainingRecursionLevels", "v", "i", "", Attr::ReadOnly, 8, 0x200),
    row("SampleCmpGrad", "sampleCmpGrad", "hf", "RHHffffiiiffffffff", "srv,sampler,coord0,coord1,coord2,coord3,offset0,offset1,offset2,compareValue,ddx0,ddx1,ddx2,ddy0,ddy1,ddy2,clamp", Attr::ReadOnly, 8, 0x0),
    row("SampleCmpBias", "sampleCmpBias", "hf", "RHHffffiiifff", "srv,sampler,coord0,coord1,coord2,coord3,offset0,offset1,offset2,compareValue,bias,clamp", Attr::ReadOnly, 8, 0x3e2),
    row("StartVertexLocation", "startVertexLocation", "i", "o", "", Attr::ReadNone, 8, 0x1),
    row("StartInstanceLocation", "startInstanceLocation", "i", "o", "", Attr::ReadNone, 8, 0x1),
    row("AllocateRayQuery2", "allocateRayQuery2", "v", "iii", "constRayFlags,constRayQueryFlags", Attr::None, 9, 0x0),
    row("", "", "v", "v", "", Attr::None, 0, 0),
    row("", "", "v", "v", "", Attr::None, 0, 0),
    row("", "", "v", "v", "", Attr::None, 0, 0),
    row("HitObject_TraceRay", "hitObject_TraceRay", "u", "OHiiiiiffffffffo", "accelerationStructure,rayFlags,instanceInclusionMask,rayContributionToHitGroupIndex,multiplierForGeometryContributionToHitGroupIndex,missShaderIndex,Origin_X,Origin_Y,Origin_Z,TMin,Direction_X,Direction_Y,Direction_Z,TMax,payload", Attr::None, 9, 0x6500),
    row("HitObject_FromRayQuery", "hitObject_FromRayQuery", "v", "Oi", "rayQueryHandle", Attr::ReadOnly, 9, 0x6500),
    row("HitObject_FromRayQueryWithAttrs", "hitObject_FromRayQueryWithAttrs", "u", "Oiio", "rayQueryHandle,HitKind,CommittedAttribs", Attr::ReadOnly, 9, 0x6500),
    row("HitObject_MakeMiss", "hitObject_MakeMiss", "v", "Oiiffffffff", "RayFlags,MissShaderIndex,Origin_X,Origin_Y,Origin_Z,TMin,Direction_X,Direction_Y,Direction_Z,TMax", Attr::ReadNone, 9, 0x6500),
    row("HitObject_MakeNop", "hitObject_MakeNop", "v", "O", "", Attr::ReadNone, 9, 0x6500),
    row("HitObject_Invoke", "hitObject_Invoke", "u", "vOo", "hitObject,payload", Attr::None, 9, 0x6500),
    row("MaybeReorderThread", "maybeReorderThread", "v", "vOii", "hitObject,coherenceHint,numCoherenceHintBitsFromLSB", Attr::None, 9, 0x500),
    row("HitObject_IsMiss", "hitObject_StateScalar", "1", "oO", "hitObject", Attr::ReadNone, 9, 0x6500),
    row("HitObject_IsHit", "hitObject_StateScalar", "1", "oO", "hitObject", Attr::ReadNone, 9, 0x6500),
    row("HitObject_IsNop", "hitObject_StateScalar", "1", "oO", "hitObject", Attr::ReadNone, 9, 0x6500),
    row("HitObject_RayFlags", "hitObject_StateScalar", "i", "oO", "hitObject", Attr::ReadNone, 9, 0x6500),
    row("HitObject_RayTMin", "hitObject_StateScalar", "f", "oO", "hitObject", Attr::ReadNone, 9, 0x6500),
    row("HitObject_RayTCurrent", "hitObject_StateScalar", "f", "oO", "hitObject", Attr::ReadNone, 9, 0x6500),
    row("HitObject_WorldRayOrigin", "hitObject_StateVector", "f", "oOi", "hitObject,component", Attr::ReadNone, 9, 0x6500),
    row("HitObject_WorldRayDirection", "hitObject_StateVector", "f", "oOi", "hitObject,component", Attr::ReadNone, 9, 0x6500),
    row("HitObject_ObjectRayOrigin", "hitObject_StateVector", "f", "oOi", "hitObject,component", Attr::ReadNone, 9, 0x6500),
    row("HitObject_ObjectRayDirection", "hitObject_StateVector", "f", "oOi", "hitObject,component", Attr::ReadNone, 9, 0x6500),
    row("HitObject_ObjectToWorld3x4", "hitObject_StateMatrix", "f", "oOii", "hitObject,row,col", Attr::ReadNone, 9, 0x6500),
    row("HitObject_WorldToObject3x4", "hitObject_StateMatrix", "f", "oOii", "hitObject,row,col", Attr::ReadNone, 9, 0x6500),
    row("HitObject_GeometryIndex", "hitObject_StateScalar", "i", "oO", "hitObject", Attr::ReadNone, 9, 0x6500),
    row("HitObject_InstanceIndex", "hitObject_StateScalar", "i", "oO", "hitObject", Attr::ReadNone, 9, 0x6500),
    row("HitObject_InstanceID", "hitObject_StateScalar", "i", "oO", "hitObject", Attr::ReadNone, 9, 0x6500),
    row("HitObject_PrimitiveIndex", "hitObject_StateScalar", "i", "oO", "hitObject", Attr::ReadNone, 9, 0x6500),
    row("HitObject_HitKind", "hitObject_StateScalar", "i", "oO", "hitObject", Attr::ReadNone, 9, 0x6500),
    row("HitObject_ShaderTableIndex", "hitObject_StateScalar", "i", "oO", "hitObject", Attr::ReadNone, 9, 0x6500),
    row("HitObject_SetShaderTableIndex", "hitObject_SetShaderTableIndex", "v", "OOi", "hitObject,shaderTableIndex", Attr::ReadNone, 9, 0x6500),
    row("HitObject_LoadLocalRootTableConstant", "hitObject_LoadLocalRootTableConstant", "v", "iOi", "hitObject,offset", Attr::ReadOnly, 9, 0x6500),
    row("HitObject_Attributes", "hitObject_Attributes", "u", "vOo", "hitObject,attributes", Attr::ArgMemOnly, 9, 0x6500),
    row("", "", "v", "v", "", Attr::None, 0, 0),
    row("", "", "v", "v", "", Attr::None, 0, 0),
    row("", "", "v", "v", "", Attr::None, 0, 0),
    row("", "", "v", "v", "", Attr::None, 0, 0),
    row("", "", "v", "v", "", Attr::None, 0, 0),
    row("", "", "v", "v", "", Attr::None, 0, 0),
    row("", "", "v", "v", "", Attr::None, 0, 0),
    row("", "", "v", "v", "", Attr::None, 0, 0),
    row("", "", "v", "v", "", Attr::None, 0, 0),
    row("", "", "v", "v", "", Attr::None, 0, 0),
    row("", "", "v", "v", "", Attr::None, 0, 0),
    row("", "", "v", "v", "", Attr::None, 0, 0),
    row("", "", "v", "v", "", Attr::None, 0, 0),
    row("RawBufferVectorLoad", "rawBufferVectorLoad", "hfwidl<hfwidl", "RHiii", "buf,index,elementOffset,alignment", Attr::ReadOnly, 9, 0x0),
    row("RawBufferVectorStore", "rawBufferVectorStore", "hfwidl<hfwidl", "vHiioi", "uav,index,elementOffset,value0,alignment", Attr::None, 9, 0x0),
    row("", "", "v", "v", "", Attr::None, 0, 0),
    row("", "", "v", "v", "", Attr::None, 0, 0),
    row("", "", "v", "v", "", Attr::None, 0, 0),
    row("", "", "v", "v", "", Attr::None, 0, 0),
    row("VectorReduceAnd", "vectorReduce", "<18wil", "?o", "a", Attr::ReadNone, 0, 0x0),
    row("VectorReduceOr", "vectorReduce", "<18wil", "?o", "a", Attr::ReadNone, 0, 0x0),
    row("FDot", "dot", "<hf", "?oo", "a,b", Attr::ReadNone, 0, 0x0),
    row("GetGroupWaveIndex", "getGroupWaveIndex", "v", "i", "", Attr::ReadNone, 10, 0xe0),
    row("GetGroupWaveCount", "getGroupWaveCount", "v", "i", "", Attr::ReadNone, 10, 0xe0),
    row("ClusterID", "clusterID", "v", "i", "", Attr::ReadNone, 10, 0x3100),
    row("RayQuery_CandidateClusterID", "rayQuery_StateScalar", "i", "oi", "rayQueryHandle", Attr::ReadOnly, 10, 0x0),
    row("RayQuery_CommittedClusterID", "rayQuery_StateScalar", "i", "oi", "rayQueryHandle", Attr::ReadOnly, 10, 0x0),
    row("HitObject_ClusterID", "hitObject_StateScalar", "i", "oO", "hitObject", Attr::ReadNone, 10, 0x6500),
    row("TriangleObjectPosition", "triangleObjectPosition", "f", "9", "", Attr::ReadNone, 10, 0x3100),
    row("RayQuery_CandidateTriangleObjectPosition", "rayQuery_CandidateTriangleObjectPosition", "f", "9i", "rayQueryHandle", Attr::ReadOnly, 10, 0x0),
    row("RayQuery_CommittedTriangleObjectPosition", "rayQuery_CommittedTriangleObjectPosition", "f", "9i", "rayQueryHandle", Attr::ReadOnly, 10, 0x0),
    row("HitObject_TriangleObjectPosition", "hitObject_TriangleObjectPosition", "f", "9O", "hitObject", Attr::ReadNone, 10, 0x6500),
    row("LinAlgMatrixMultiplyAccumulate", "linAlgMatrixMultiplyAccumulate", "o,o,o,o", "????", "matrixA,matrixB,matrixC", Attr::None, 10, 0x20),
    row("LinAlgFillMatrix", "linAlgFillMatrix", "o,hfdwil", "?b?", "isInputSigned,value", Attr::None, 10, 0x20),
    row("LinAlgCopyConvertMatrix", "linAlgCopyConvertMatrix", "o,o", "??b", "srcMatrix,transpose", Attr::None, 10, 0x20),
    row("LinAlgMatrixLoadFromDescriptor", "linAlgMatrixLoadFromDescriptor", "o", "oHiiii", "handle,offset,stride,layout,align", Attr::None, 10, 0x0),
    row("LinAlgMatrixLoadFromMemory", "linAlgMatrixLoadFromMemory", "o,hfdwil<hfdwil", "??iii", "memory,offset,stride,layout", Attr::None, 10, 0x20),
    row("LinAlgMatrixLength", "linAlgMatrixLength", "o", "io", "matrix", Attr::None, 10, 0x20),
    row("LinAlgMatrixGetCoordinate", "linAlgMatrixGetCoordinate", "o", "?oi", "matrix,threadLocalIndex", Attr::None, 10, 0x20),
    row("LinAlgMatrixGetElement", "linAlgMatrixGetElement", "hfdwil,o", "??i", "matrix,threadLocalIndex", Attr::None, 10, 0x20),
    row("LinAlgMatrixSetElement", "linAlgMatrixSetElement", "o,o,hfdwil", "??i?", "matrix,threadLocalIndex,value", Attr::None, 10, 0x20),
    row("LinAlgMatrixStoreToDescriptor", "linAlgMatrixStoreToDescriptor", "o", "voHiiii", "matrix,handle,offset,stride,layout,align", Attr::None, 10, 0x20),
    row("LinAlgMatrixStoreToMemory", "linAlgMatrixStoreToMemory", "o,hfdwil<hfdwil", "v??iii", "matrix,memory,offset,stride,layout", Attr::None, 10, 0x20),
    row("LinAlgMatrixQueryAccumulatorLayout", "linAlgMatrixQueryAccumulatorLayout", "v", "i", "", Attr::None, 10, 0x0),
    row("LinAlgMatrixMultiply", "linAlgMatrixMultiply", "o,o,o", "???", "matrixA,matrixB", Attr::None, 10, 0x20),
    row("LinAlgMatrixAccumulate", "linAlgMatrixAccumulate", "o,o,o", "???", "matrixLHS,matrixRHS", Attr::None, 10, 0x20),
    row("LinAlgMatVecMul", "linAlgMatVecMul", "<hfdwil,o,<hfdwil", "??b?i", "matrix,isOutputSigned,inputVector,interpretation", Attr::None, 10, 0x0),
    row("LinAlgMatVecMulAdd", "linAlgMatVecMulAdd", "<hfdwil,o,<hfdwil,<hfdwil", "??b?i?", "matrix,isOutputSigned,inputVector,inputInterpretation,biasVector", Attr::None, 10, 0x0),
    row("LinAlgMatrixAccumulateToDescriptor", "linAlgMatrixAccumulateToDescriptor", "o", "voHiiii", "matrix,handle,offset,stride,layout,align", Attr::None, 10, 0x0),
    row("LinAlgMatrixAccumulateToMemory", "linAlgMatrixAccumulateToMemory", "o,hfdwil<hfdwil", "v??iii", "matrix,memory,offset,stride,layout", Attr::None, 10, 0x20),
    row("LinAlgMatrixOuterProduct", "linAlgMatrixOuterProduct", "o,<hfdwil,<hfdwil", "?b??", "isInputSigned,vectorA,vectorB", Attr::None, 10, 0x0),
    row("LinAlgConvert", "linAlgConvert", "<hfdwil,<hfdwil", "??ii", "inputVector,inputInterpretation,outputInterpretation", Attr::None, 10, 0x0),
    row("LinAlgVectorAccumulateToDescriptor", "linAlgVectorAccumulateToDescriptor", "<hfdwil", "vHiio", "handle,offset,align,vector", Attr::None, 10, 0x0),
    row("DebugBreak", "debugBreak", "v", "v", "", Attr::NoDuplicate, 10, 0x0),
    row("IsDebuggingEnabled", "isDebuggingEnabled", "v", "b", "", Attr::None, 10, 0x0),
];
