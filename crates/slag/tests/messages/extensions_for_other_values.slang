// As a `bool`, 2 is the same as 1. An extension for `Level<true>` is one for `Level<1>`, and `Level<2>` gets nothing from it.
interface INamed { int name(); }
struct Level<let N : int> { int x; }
extension<let N : bool> Level<N> : INamed { int name() { return N ? 1 : 0; } }
extension<let N : int8_t> Level<N> { int small() { return N; } }
extension<T, let N : bool> vector<T, N> : INamed { int name() { return 3; } }

int read<T : INamed>(T t) { return t.name(); }

int useOne(Level<1> level) { return read(level) + level.name() + level.small(); }
int useTwo(Level<2> level) { return read(level); }
int nameTwo(Level<2> level) { return level.name(); }
int useLarge(Level<300> level) { return level.small(); }
int useVector(float2 v) { return read(v); }
