// A module can declare upstream's class of arrays with a length of their own. What its members do is known nowhere here.
__intrinsic_type(RuntimeArrayObject)
class Memory<T>
{
    __intrinsic_op(allocRuntimeArrayObject) __init(int count);
    __intrinsic_op(getRuntimeArrayObjectCount) int getCount();
    __subscript(int index) -> T { __intrinsic_op(getRuntimeArrayObjectElementPtr) ref; }
}

[shader("compute")]
[numthreads(1, 1, 1)]
void main()
{
    let memory = new Memory<int>(4);
    memory[0] = memory.getCount();
    printf("%d\n", memory[0]);
}
