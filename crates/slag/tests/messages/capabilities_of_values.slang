// A value that is only named, and one that is made without a constructor, count like a call.
__require_capability nothing;

[require(spirv)]
struct Limits { static const int most = 3; }
[require(spirv)]
struct Filled<T> { T x; }
[require(spirv)]
struct Cell { int x; }
struct Holder { static Cell shared; }
Holder holder() { return {}; }

[require(hlsl)]
int constant() { return Limits.most; }
[require(hlsl)]
int throughValue() { return holder().shared.x; }
[require(hlsl)]
void made() { let f = Filled<int>(); }
