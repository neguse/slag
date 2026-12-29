#version 450
struct Params { vec4 color; };
Params loose;
layout(binding = 3) Params placed;
uniform Params from_host;
layout(location = 0) out vec4 color;

[shader("fragment")]
void main()
{
    color = loose.color + placed.color + from_host.color;
}
