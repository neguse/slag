#language slang 2026
module library;

public interface IHas {
    associatedtype Scalar;
    property int size { get; }
}

public struct Shape { }

// No word says who can use what an extension adds, so the module keeps it to itself.
public extension Shape : IHas {
    typealias Scalar = float;
    property int size { get { return 1; } }
    typealias Own = int;
    int area() { return 4; }
}
