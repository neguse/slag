// What an extension adds to a type that nobody knows cannot be compared with what its interface asks for. Only the type is wrong.
interface IShape { int area(); int edges(); }
struct Holder<T : IShape> { T value; }
struct Plain { }

extension Missing : IShape { int area() { return 1; } int edges() { return 2; } }
extension Holder<Missing> : IShape { int area() { return 1; } int edges() { return 2; } }
extension Holder<Plain> : IShape { int area() { return 1; } int edges() { return 2; } }

// This one is known.
extension Plain { int corners() { return edges(); } }
struct Other : IShape { int area() { return 1; } }
