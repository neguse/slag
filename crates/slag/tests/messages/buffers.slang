// What a `cbuffer` contains is found beside it, and nobody can change it.
cbuffer Frame
{
    float time;
    private float hidden;
    float later(float by) { return time + by; }
    [mutating] void reset() { time = 0; }
}
cbuffer Light { float power; } light;

void main()
{
    float a = Frame.time;
    float b = power + hidden + light.power + later(1);
    time = 3;
    light.power = 3;
    reset();
    float c = Light.power + tme;
}
