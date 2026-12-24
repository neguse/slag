// Values with derivatives, and the derivatives of library functions that do not follow from their bodies.
//
// A function that stands for one instruction needs nothing here, because the compiler knows the derivative of each instruction.
// Names, parameters, costs and ranks are those of upstream.

/// Types that refer to memory, whose derivative is in other memory.
[__magic("differentiable_ptr")]
interface IDifferentiablePtrType
{
    associatedtype Differential : IDifferentiablePtrType;
}

/// A derivative for types that have none of their own.
[__magic("null_differential")]
struct NullDifferential : IDifferentiable
{
    typedef NullDifferential Differential;

    // An empty struct could not be stored everywhere.
    float dummy;

    [Differentiable]
    static Differential dzero() { return { 0.0f }; }
    [Differentiable]
    static Differential dadd(Differential, Differential) { return { 0.0f }; }
}

/// Says what the derivative of a value of an interface is: a value of `IDifferentiable` with the derivative of what is inside.
///
/// Zero is a `NullDifferential`, because it is not known which type the derivative would have.
/// The compiler gives this type the number 0, so a value with zeros in all its bits is one.
[__magic("boxed")]
struct __Boxed : IDifferentiable
{
    typealias Differential = IDifferentiable;

    [Differentiable]
    static IDifferentiable dzero() { return NullDifferential(); }
    [Differentiable]
    static IDifferentiable dadd(IDifferentiable a, IDifferentiable b)
    {
        if (a is NullDifferential)
            return b;
        if (b is NullDifferential)
            return a;
        return __addInside(a, b);
    }
}
/// Both values have the same type inside.
[Differentiable]
IDifferentiable __addInside<D : IDifferentiable>(D a, IDifferentiable b)
{
    let x = __slang_noop_cast<D.Differential>(a);
    return D.dadd(x, __derivativeInside<D>(b));
}
/// The derivative of a value of type `T` that is inside of a value of an interface.
[Differentiable] [__magic("derivative_inside")]
T.Differential __derivativeInside<T : IDifferentiable>(IDifferentiable d)
{
    if (let x = d as T.Differential)
        return x;
    return T.dzero();
}

/// Values whose types depend on a value of an interface are kept in boxes for the reverse derivative. Each kind has its own.
[__magic("kept")] interface __IKept<F> {}
/// What the first half of the reverse derivative of a function keeps, when the function depends on a value of an interface.
[__magic("context_of")] struct __ContextOf<F> {}

/// A value together with its derivative.
[__magic("pair")]
struct DifferentialPair<T : IDifferentiable> : IDifferentiable
{
    typealias Differential = DifferentialPair<T.Differential>;
    typealias DifferentialElementType = T.Differential;

    private T primal;
    private T.Differential differential;

    [Differentiable] [__op("make")] __init(T _primal, T.Differential _differential);

    property T p { [Differentiable] [__op("field.0")] get; }
    property T v { [Differentiable] [__op("field.0")] get; }
    property T.Differential d { [Differentiable] [__op("field.1")] get; }

    [__unsafeForceInlineEarly] T.Differential getDifferential() { return d; }
    [__unsafeForceInlineEarly] T getPrimal() { return p; }

    [Differentiable]
    static Differential dzero()
    {
        return Differential(T.dzero(), T.Differential.dzero());
    }
    [Differentiable]
    static Differential dadd(Differential a, Differential b)
    {
        return Differential(T.dadd(a.p, b.p), T.Differential.dadd(a.d, b.d));
    }
}

/// Something that refers to memory, together with what refers to the memory of its derivative.
[__magic("ptr_pair")]
struct DifferentialPtrPair<T : IDifferentiablePtrType> : IDifferentiablePtrType
{
    typealias Differential = DifferentialPtrPair<T.Differential>;
    typealias DifferentialElementType = T.Differential;

    private T primal;
    private T.Differential differential;

    [__op("make")] __init(T _primal, T.Differential _differential);

    property T p { [__op("field.0")] get; }
    property T v { [__op("field.0")] get; }
    property T.Differential d { [__op("field.1")] get; }
}

/// What the first half of a reverse derivative keeps for the second. Only the compiler makes values of this type.
[__magic("context")] struct __Context<each T> {}

[Differentiable] [__op("make")]
DifferentialPair<T> diffPair<T : IDifferentiable>(T primal, T.Differential diff);

[Differentiable]
DifferentialPair<T> diffPair<T : IDifferentiable>(T primal)
{
    return diffPair(primal, T.dzero());
}

/// The product of a value and a derivative, for programs that give derivatives of their own.
[Differentiable]
T.Differential __mul_p_d<T : __BuiltinFloatingPointType>(T a, T.Differential b)
{
    return __slang_noop_cast<T.Differential>(a * __slang_noop_cast<T>(b));
}
[Differentiable]
T __mul_p_d<T : __BuiltinFloatingPointType>(T a, T b) { return a * b; }
[Differentiable]
vector<T, N> __mul_p_d<T : __BuiltinFloatingPointType, let N : int>(vector<T, N> a, vector<T, N> b) { return a * b; }

[__unsafeForceInlineEarly]
void updatePrimal<T : IDifferentiable>(inout DifferentialPair<T> p, T newPrimal)
{
    p = DifferentialPair<T>(newPrimal, p.d);
}
[__unsafeForceInlineEarly]
void updateDiff<T : IDifferentiable>(inout DifferentialPair<T> p, T.Differential newDiff)
{
    p = DifferentialPair<T>(p.p, newDiff);
}
[__unsafeForceInlineEarly]
void updatePair<T : IDifferentiable>(inout DifferentialPair<T> p, T newPrimal, T.Differential newDiff)
{
    p = DifferentialPair<T>(newPrimal, newDiff);
}

/// The same value with a derivative of zero.
[__magic("detach")] [Differentiable] T detach<T : IDifferentiable>(T x) { return x; }

// Types that are made of others.

[__op("add")] T __internal_add<T>(T a, T b);
[__op("splat")] vector<T, N> __splat<T, let N : int>(T value);
[__op("splat")] matrix<T, N, M, L> __splat<T, let N : int, let M : int, let L : MatrixLayoutMode>(T value);

extension<T : IDifferentiable, let N : int> vector<T, N> : IDifferentiable
{
    typealias Differential = vector<T, N>;
    [Differentiable] static Differential dzero() { return __splat<T, N>(__cast<T>(T.dzero())); }
    [Differentiable] static Differential dadd(Differential a, Differential b) { return __internal_add(a, b); }
}

extension<T : IDifferentiable, let N : int, let M : int, let L : MatrixLayoutMode> matrix<T, N, M, L> : IDifferentiable
{
    typealias Differential = matrix<T, N, M, L>;
    [Differentiable] static Differential dzero() { return __splat<T, N, M, L>(__cast<T>(T.dzero())); }
    [Differentiable] static Differential dadd(Differential a, Differential b) { return __internal_add(a, b); }
}

extension<T : IDifferentiable, let N : int> Array<T, N> : IDifferentiable
{
    typealias Differential = Array<T.Differential, N>;
    [Differentiable]
    static Differential dzero()
    {
        return makeArrayFromElement<T.Differential, N>(T.dzero());
    }
    [Differentiable]
    static Differential dadd(Differential a, Differential b)
    {
        Array<T.Differential, N> result;
        [ForceUnroll]
        for (int i = 0; i < N; i++)
            result[i] = T.dadd(a[i], b[i]);
        return result;
    }
}

extension<T : IDifferentiablePtrType, let N : int> Array<T, N> : IDifferentiablePtrType
{
    typealias Differential = Array<T.Differential, N>;
}

extension<T : IDifferentiable> Optional<T> : IDifferentiable
{
    typealias Differential = Optional<T.Differential>;
    [Differentiable]
    static Differential dzero()
    {
        return Optional<T.Differential>();
    }
    [Differentiable]
    static Differential dadd(Differential a, Differential b)
    {
        if (!a.hasValue)
            return b;
        if (b.hasValue)
            return T.dadd(a.value, b.value);
        else
            return a;
    }
}

extension<T : IDifferentiablePtrType> Optional<T> : IDifferentiablePtrType
{
    typealias Differential = Optional<T.Differential>;
}

extension<T : IDifferentiable, let hasValue : bool> Conditional<T, hasValue> : IDifferentiable
{
    typealias Differential = Conditional<T.Differential, hasValue>;
    [Differentiable]
    static Differential dzero()
    {
        return Differential(T.dzero());
    }
    [Differentiable]
    static Differential dadd(Differential a, Differential b)
    {
        if (hasValue)
            return Differential(T.dadd(a.value, b.value));
        return dzero();
    }
}

__generic<each T : IDifferentiable>
extension Tuple<T> : IDifferentiable
{
    typealias Differential = Tuple<expand (each T).Differential>;
    [Differentiable]
    static Differential dzero()
    {
        return makeTuple(expand (each T).dzero());
    }
    [Differentiable]
    static Differential dadd(Differential a, Differential b)
    {
        return makeTuple(expand (each T).dadd(each a, each b));
    }
}

// Derivatives of functions whose bodies look at bits.
// Such a function names its derivatives itself, because these are read only when something asks for their names.

[Differentiable]
DifferentialPair<vector<T, N>> __copysign_forward<T : __BuiltinFloatingPointType, let N : int>(
    DifferentialPair<vector<T, N>> x, DifferentialPair<vector<T, N>> y)
{
    return diffPair(copysign(x.p, y.p), __copysign_slope(x.p, y.p) * x.d);
}
void __copysign_backward<T : __BuiltinFloatingPointType, let N : int>(
    inout DifferentialPair<vector<T, N>> x, inout DifferentialPair<vector<T, N>> y, vector<T, N> d)
{
    x = diffPair(x.p, __copysign_slope(x.p, y.p) * d);
    y = diffPair(y.p);
}
/// The derivative for the first argument. It is zero where one of the two is zero.
vector<T, N> __copysign_slope<T : __BuiltinFloatingPointType, let N : int>(vector<T, N> x, vector<T, N> y)
{
    return __cast<vector<T, N>>(sign(x) * sign(y));
}
