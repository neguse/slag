#version 450
// The other stages reach the variables of this file only through an entry point.

layout(location = 0) in vec4 given;
layout(location = 0) out vec4 result;

export float across() { return gl_FragCoord.x; }
export vec4 passes() { return given * 2.0; }
export void gives(vec4 v) { result = v; }
export float half_of(float v) { return v / 2.0; }
