// What only takes integers takes no other number.
RWStructuredBuffer<float> result;
cbuffer Given { float number; uint many; bool isSet; float2 pair; }
int only<T : __BuiltinIntegerType>(T x) { return 1; }

void refused()
{
    result[0] = countbits(number);
    result[1] = reversebits(pair).x;
    result[2] = only(number);
    result[3] = only<float>(number);
    result[4] = only(isSet);
    result[5] = only(many);
}
