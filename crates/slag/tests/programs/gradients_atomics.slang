// What an atomic operation returns and what it adds have no derivative, but the operation happens.
groupshared Atomic<float> total;
groupshared Atomic<int> count;

[Differentiable]
float square(float x)
{
    float old = total.add(x * 2.0f);
    count.add(1);
    return x * x + old;
}

[shader("compute")]
[numthreads(1, 1, 1)]
void main()
{
    total = 1.0f;
    count = 0;
    printf("%f\n", square(3.0f));
    let forward = fwd_diff(square)(diffPair(3.0f, 1.0f));
    printf("%f %f\n", forward.p, forward.d);
    var backward = diffPair(5.0f, 0.0f);
    bwd_diff(square)(backward, 2.0f);
    printf("%f\n", backward.d);
    printf("%f %d\n", total.load(), count.load());
}
