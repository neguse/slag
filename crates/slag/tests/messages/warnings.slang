// What is only a warning, because the program still means something.
RWStructuredBuffer<float> buffer;
int late(bool b)
{
    if (b) return 1;
}
[PreferRecompute] [Differentiable]
float counted(float x)
{
    buffer[0] += 1;
    return x * x;
}
[PreferRecompute(SideEffectBehavior.Allow)] [Differentiable]
float allowed(float x)
{
    buffer[0] += 1;
    return x * x;
}
[Differentiable] float looped(float x)
{
    [MaxIters(3)] for (int i = 0; i < 5; i++) x *= x;
    return x;
}
void main() { }
