struct Meters
{
    float length;
    __init(float x) { length = x; }
}
struct Feet { float length; }

float measured<T>(T x) where T(float) implicit { return 1.0; }
float joined<T>(T x) where T(Feet) { return 1.0; }

float distance(Meters m)
{
    return measured<Meters>(m) + joined<Meters>(m);
}
