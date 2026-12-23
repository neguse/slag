// Types whose values would contain themselves.
struct Tree { Tree children[2]; int value; }
struct Left { Right right; }
struct Right { Left left; int value; }
struct Grown<T> { Grown<T[2]> next; T value; }
struct Holder { Grown<int> grown; }
struct Node { StructuredBuffer<Node> children; int value; }
StructuredBuffer<Node> nodes;
RWStructuredBuffer<int> result;
[shader("compute")][numthreads(1, 1, 1)] void main(int3 id : SV_DispatchThreadID)
{
    Tree tree;
    Holder holder;
    result[0] = tree.value + holder.grown.value + nodes[0].value;
}
