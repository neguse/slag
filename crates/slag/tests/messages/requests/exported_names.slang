// The linker finds a function by its name, so a new one is worth a word.

struct technique { int count; };
export int count(technique t) { return t.count; }

namespace deep
{
    export int inside(int a) { return a; }
}
export int compile(int a) { return a; }
export int compile(float a) { return int(a); }

// DXC would call the function of its library with this name.
export float saturate(float a) { return a * 2; }
