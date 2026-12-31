// targets: spirv
// The address of a shared variable is a number only on Metal.
RWByteAddressBuffer bytes;
groupshared uint sum;

[shader("compute")]
[numthreads(1, 1, 1)]
void main()
{
    bytes.Store(0, __getAddress(sum));
    printf("%p", __getAddress(sum));
}
