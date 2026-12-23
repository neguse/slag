// Modules that say different things about the derivatives of what they share.
import wanted;
import given;

RWStructuredBuffer<float> numbers;

[shader("compute")]
[numthreads(1, 1, 1)]
void main()
{
    let x = diffPair(numbers[0], 1.0);
    Shade s = {};
    numbers[0] = fwd_diff(first)(x).d;
    numbers[1] = second(2);
    numbers[2] = fwd_diff(third)(x).d;
    numbers[3] = fwd_diff(fourth)(s, x).d;
    Turned t = {};
    numbers[4] = fifth(t);
    Even e = {};
    numbers[5] = sixthForward(e);
}
