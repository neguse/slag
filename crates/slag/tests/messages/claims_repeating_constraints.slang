// An extension can claim what a constraint of its type says already. The claim counts then, so it has to give everything itself.
interface IBase { uint first(); static const int count; }
interface IShape : IBase { }
interface ILarge : IShape { }
interface IOther : IBase { }

extension<T> T : IShape where T : IShape { bool2 first() { return true; } }

// What the constraint promises through another interface is there, and nobody asks for these members.
extension<T : IShape> T : ILarge { bool2 first() { return true; } }
extension<T : IOther> T : IShape { bool2 first() { return true; } }
