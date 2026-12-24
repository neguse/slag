// targets: spirv metal-3.2 glsl
// The address is printed, and not what is there.
struct Node
{
    Node* next;
    int value;
}

uniform Node* first;

[shader("compute")]
[numthreads(1, 1, 1)]
void compute_main()
{
    printf("%p: %d", first, first.value);
    printf("%p", first.next);
    Node* none = nullptr;
    printf("%p", none);
    // The type of a pointer can also say how things lie behind it.
    Ptr<Node, Access.ReadWrite, AddressSpace.Device, ScalarDataLayout> packed = nullptr;
    printf("%p", packed);
}
