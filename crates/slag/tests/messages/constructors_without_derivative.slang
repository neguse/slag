// An interface promises that a derivative goes through a constructor, and the one that answers for it has none.
interface IMade : IDifferentiable { [Differentiable] __init(float x, int k); }
interface IFurther : IMade {}
struct Lost : IFurther { float v; __init(float x, int k) { v = x; } }
struct Extended { float v; __init(double x, int k) { v = float(x); } }
extension Extended : IMade {}

// Here nothing gets lost: no derivative goes in, none comes out, or the constructor says that it wants none.
interface IWhole : IDifferentiable { [Differentiable] __init(int k); }
interface IPlain { [Differentiable] __init(float x, int k); }
struct Whole : IWhole { float v; __init(int k) { v = k; } }
struct Plain : IPlain { float v; __init(float x, int k) { v = x; } }
struct Meant : IMade { float v; __init(no_diff float x, int k) { v = x; } }
struct Kept : IMade { float v; [Differentiable] __init(float x, int k) { v = x; } }
[Differentiable] float use<T : IMade>(float x) { T t = T(x, 2); return x; }
