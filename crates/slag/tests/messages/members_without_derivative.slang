// An interface promises a derivative, and the member that answers for it has none.
interface IMore : IDifferentiable { [Differentiable] float more(float x); }
interface IShared : IDifferentiable { [Differentiable] static float shared(float x); }
interface ITwo : IDifferentiable { [Differentiable] float two(float x, no_diff float y); }
interface ICounted : IDifferentiable { [Differentiable] float counted(float x, int k); }
interface IMade : IDifferentiable { [Differentiable] __init(float x); }
interface IStill : IDifferentiable { [Differentiable] [NoDiffThis] float more(float x); }

// The interface asks for exactly this member, and only the mark is missing.
struct Direct : IMore { float v; float more(float x) { return x; } }
extension float : IMore { float more(float x) { return x; } }
extension<T : IFloat> T : IShared { static float shared(float x) { return x; } }
struct Marked : ITwo { float v; float two(float x, no_diff float y) { return x; } }
struct Made : IMade { float v; __init(float x) { v = x; } }
struct Counted : ICounted { float v; float counted(float x, no_diff int k) { return x; } }

// Another function has to call it, or it does not say what is passed without a derivative.
struct Base { float more(float x) { return x; } static float shared(float x) { return x; } }
struct Inherited : Base, IMore { float v; }
struct Shared : IMore { float v; static float more(float x) { return x; } }
struct Wide : IMore { float v; float more(double x) { return float(x); } }
struct Long : IMore { float v; float more(float x, float y = 1) { return x; } }
struct Open : ITwo { float v; float two(float x, float y) { return x; } }
struct Number : ICounted { float v; float counted(float x, int k) { return x; } }
struct Still : IMore { float v; [NoDiffThis] float more(float x) { return x; } }
struct Moving : Base, IStill { float v; }

// A member of a base that has a derivative is as good as one of the type.
struct Known { [Differentiable] float more(float x) { return x; } }
struct Fine : Known, IMore { float v; }
