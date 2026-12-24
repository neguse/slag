struct Meters
{
    float value;

    // Only `set` gets something, and only one thing.
    property float a { get(int i) { return value; } }
    property float b { set(float v, float w) { value = v; } }
    // The type is that of the property, and nobody gives or reads the parameter.
    property float c { set(int v) { value = v; } }
    property float d { set(float v = 1) { value = v; } }
    property float e { set(out float v) { v = 1; } }
    property float f { set(const __ref float v) { value = v; } }

    __subscript(inout int i) -> float { get { return value; } }
    __subscript(const __ref int i, int j) -> float { get { return value; } }
}
// What is wrong with a subscript says nothing about the interface.
interface IRow { __subscript(int i) -> float { get; } }
struct Row : IRow { __subscript(__ref int i) -> float { get { return i; } } }
interface ILent { __subscript(__constref int i) -> float { get; } }
struct Lent : ILent { __subscript(__ref int i) -> float { get { return i; } } }
