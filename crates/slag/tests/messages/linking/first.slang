module first;
import wanted;
export static const float number = 1;
export int function(float x) { return 1; }
export struct Fields { float b; int a; }
struct OnlyShape : IShape { int id() { return 1; } }
export struct Promise : IShape = OnlyShape;
export static const int late = firstbithigh(8);
export static const int twice = 1;
export int twiceFunction(int x) { return x * 2; }
