// Types whose values would contain themselves.
struct Tree { Tree children[2]; int value; }
struct Left { Right right; }
struct Right { Left left; int value; }
struct Grown<T> { Grown<T[2]> next; T value; }
struct Holder { Grown<int> grown; }
interface ILinked { associatedtype Next; }
struct Link : ILinked { typealias Next = Chain; }
struct Linked<T : ILinked> { T.Next next; }
struct Chain { Linked<Link> rest; int value; }
struct Node { StructuredBuffer<Node> children; int value; }
StructuredBuffer<Node> nodes;
RWStructuredBuffer<int> result;
[shader("compute")][numthreads(1, 1, 1)] void main(int3 id : SV_DispatchThreadID)
{
    Tree tree;
    Holder holder;
    Chain chain = { 5 };
    result[0] = tree.value + holder.grown.value + chain.value + nodes[0].value;
}
