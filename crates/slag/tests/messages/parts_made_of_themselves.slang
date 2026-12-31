// The associated type of a box is a box around the associated type of that box, so that there is always a smaller type with another name for the bigger one.
interface IBase {}
interface INext : IBase { int next(); }
interface IPart { associatedtype Part : INext; }
struct Box<U> { U u; }
extension<U> Box<U> : IPart { typealias Part = Box<Box<U>.Part>; }

// This asks about bigger and bigger boxes, which are looked into from the inside.
extension<T : IBase> T : IPart where Box<Box<T>> : IBase { typealias Part = T; }
