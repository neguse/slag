#version 450
// `invariant` in front of nothing but names is about variables that are declared elsewhere.
layout(location = 0) in vec4 place;
layout(location = 0) out vec4 color;
vec4 kept;
void bend() {}

invariant color, gl_PointSize;
invariant place, kept;
invariant colour;
invariant bend;
void main()
{
    gl_Position = place;
    color = place;
}
