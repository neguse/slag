int count<L>()
{
    return sizeof(count) + sizeof({ 1, 2 }) + sizeof(float3, L) + sizeof(float3, 14) + alignof(float3, int);
}
void main() {}
