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

    __subscript(inout int i) -> float { get { return value; } }
}
