// Values that a constant of the host cannot have by default, because nothing runs before there is a pipeline.

[[vk::constant_id(0)]] const float root = sqrt(4.0);
[[vk::constant_id(1)]] const int larger = max(count, 3);
[[vk::constant_id(2)]] const int count = 2;
[[vk::constant_id(3)]] const int broken = 1 / (count - 2);
// Nobody uses it, so it does no harm.
[[vk::constant_id(4)]] const float unused = sqrt(2.0);

RWStructuredBuffer<float> result;

[shader("compute")]
[numthreads(1, 1, 1)]
void main()
{
    result[0] = root + larger + broken;
}
