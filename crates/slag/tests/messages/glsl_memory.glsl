#version 450
layout(binding = 0) readonly buffer Source { int count; int list[]; } source;
layout(binding = 1) writeonly buffer Target { int count; int list[]; } target;
layout(binding = 2) buffer Mixed { readonly int seen; writeonly int told; int both; } mixed;
layout(binding = 3) readonly buffer Open { int open[]; };
layout(binding = 4) uniform Settings { int setting; } settings;
void main()
{
    source.count = 1;
    source.list[1] = 2;
    target.list[1] = source.list[2];
    target.count = target.list[2];
    mixed.seen = 3;
    mixed.told = mixed.seen;
    mixed.both = mixed.told;
    open[1] = 4;
    settings.setting = 5;
    int copy = target.count;
}
