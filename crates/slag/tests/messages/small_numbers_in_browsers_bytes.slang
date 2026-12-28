// targets: wgsl
RWByteAddressBuffer bytes;

[shader("compute")]
[numthreads(1, 1, 1)]
void move()
{
    half a = bytes.Load<half>(2);
    bytes.Store<half>(4, a);
}
