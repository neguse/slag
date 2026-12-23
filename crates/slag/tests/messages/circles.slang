// Types whose values contain values of the interface to which they conform.
interface INode { int sum(); }
export struct Leaf : INode { int v; int sum() { return v; } }
export struct Branch : INode { INode left; INode right; int sum() { return left.sum() + right.sum(); } }

// No type of this one could ever be the innermost.
interface ILoop { int get(); }
export struct Loop : ILoop { ILoop inner[2]; int get() { return 1; } }

// The way back leads through another interface.
interface IFirst { int first(); }
interface ISecond { int second(); }
export struct HasSecond : IFirst { ISecond value; int first() { return 2; } }
export struct HasFirst : ISecond { IFirst value; int second() { return 3; } }
export struct Plain : ISecond { int v; int second() { return v; } }

// This one contains such values, but nothing leads back to it.
interface IOuter { int outer(); }
export struct Outer : IOuter { IFirst value; int outer() { return 4; } }

StructuredBuffer<INode> nodes;
StructuredBuffer<ILoop> loops;
StructuredBuffer<IOuter> outers;
RWStructuredBuffer<int> output;

[shader("compute")] [numthreads(1, 1, 1)]
void main(uint3 id : SV_DispatchThreadID)
{
    output[0] = nodes[id.x].sum();
    output[1] = loops[id.x].get();
    output[2] = outers[id.x].outer();
}
