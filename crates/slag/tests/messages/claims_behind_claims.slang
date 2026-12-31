// The nearest claim gives the members of `IShape`, and the extension hands on what the constraint found for `IBase`. Whichever claim that is, its members are checked.
interface IBase { uint first(); }
interface IShape : IBase { }
interface ILarge : IShape { }
interface IHuge : ILarge { }
interface IOther : IBase { }

struct Shape { int x; }
extension Shape : IHuge { }
extension Shape : ILarge { bool2 first() { return true; } }
extension<T> T : IOther where T : IShape { }

// The first name in the list leads to `IBase`, too, but the second one is what counts.
struct Twice : IShape, IBase { bool2 first() { return true; } }

uint read<T : IBase>(T t) { return t.first(); }
uint use(Shape s) { return read(s); }
