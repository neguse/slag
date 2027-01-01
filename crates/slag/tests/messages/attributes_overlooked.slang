// Attributes that mean nothing where they stand. Those that upstream lets through there are only warnings.

interface IShape {
    [sealed] associatedtype Point;
    [open] [Flags] associatedtype Side;
    [patchconstantfunc("nothing")] void draw();
}

[sealed] struct Box { int depth; } box;
[sealed] int edge, corner;
[sealed] [mutating] struct Lid { int depth; } lid;

struct Cup {
    int water;
    property int level { [NoDiscard] get { return water; } [NoDiscard] set { water = newValue; } }
}
[NoDiscard] void spill() {}

[patchconstantfunc("nothing")] void divide() {}
void cut() {}
[patchconstantfunc("cut")] [patchconstantfunc("nothing")] void split() {}
[shader("vertex")] [patchconstantfunc("nothing")] void stand() {}
