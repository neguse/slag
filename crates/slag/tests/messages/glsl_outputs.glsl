// Outputs and variables of a file in GLSL that nothing sets.
#version 450
layout(location = 0) in vec4 given;
layout(location = 0) out vec4 set;
layout(location = 1) out vec4 set_in_part;
layout(location = 2) out vec4 never_set;
vec4 variable;
uniform vec4 from_host;

void main()
{
    set = given + from_host;
    set_in_part.x = 1.0;
    set += set_in_part + never_set;
    set += variable;
}
