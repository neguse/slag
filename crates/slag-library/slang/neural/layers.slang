// Layers of networks and what they do with their results.
implementing neural;

#define REAL(T) where T : __BuiltinFloatingPointType where T.Differential == T
#define VECTORS where Layout : IStorageLayout where InputVector : IVector<T> where OutputVector : IVector<T> where Activation : IActivation<T>
#define ADDRESS where A : IPointerLikeAddress<T> where A.Differential : IPointerLikeAddress<T>
#define UP(SIZE) (((SIZE) + 15) / 16 * 16)

public interface IActivation<T> REAL(T)
{
    __init();
    [ForceInline] [NoDiffThis] [Differentiable] public Vector eval<Vector>(Vector input) where Vector : IVector<T>;
}

// `RESULT` is made from `x`, a number of the input.
#define EVAL(RESULT) \
    [ForceInline] [NoDiffThis] [Differentiable] \
    public Vector eval<Vector>(Vector input) where Vector : IVector<T> \
    { \
        Vector output = Vector(); \
        [ForceUnroll] \
        for (int i = 0; i < Vector.Size; i++) \
        { \
            let x = input[i]; \
            output[i] = RESULT; \
        } \
        return output; \
    }
#define ACTIVATION(NAME, RESULT) \
    public struct NAME<T> : IActivation<T> REAL(T) \
    { \
        public __init() {} \
        EVAL(RESULT) \
    }
// `NUMERATOR / (1 + exp(-X))`, where no part becomes too large for its type.
[ForceInline] [Differentiable]
internal T dividedBySlope<T>(T numerator, T x) REAL(T)
{
    let small = exp(x >= T(0) ? -x : x);
    return x >= T(0) ? numerator / (T(1) + small) : numerator * small / (T(1) + small);
}

public struct IdentityActivation<T> : IActivation<T> REAL(T)
{
    public __init() {}
    [ForceInline] [NoDiffThis] [Differentiable] public Vector eval<Vector>(Vector input) where Vector : IVector<T> { return input; }
}
ACTIVATION(ReLU, max(x, T(0)))
public struct LeakyReLU<T> : IActivation<T> REAL(T)
{
    public T alpha;
    public __init(T alpha = T(0.01)) { this.alpha = alpha; }
    EVAL((x < T(0)) ? alpha * x : x)
}
ACTIVATION(Sigmoid, dividedBySlope<T>(T(1), x))
ACTIVATION(TanhActivation, tanh(x))
ACTIVATION(ExpActivation, exp(x))
ACTIVATION(SineActivation, sin(x))
ACTIVATION(SiLU, dividedBySlope<T>(x, x))
ACTIVATION(QuickGELU, dividedBySlope<T>(x, T(1.702) * x))

public interface ILayer<T, InputVector, OutputVector, Layout, Activation> REAL(T) VECTORS
{
    // The weights stand at the address, and the bias behind them.
    [Differentiable] public OutputVector eval<A>(InputVector input, A parameterAddr) ADDRESS;
}

// A layer in which each number of the result depends on all numbers of the input.
public struct FFLayer<T, InputVector, OutputVector, Layout, Activation, let HasBias : bool = true> : ILayer<T, InputVector, OutputVector, Layout, Activation> REAL(T) VECTORS
{
    public static const int ParameterCount = OutputVector.Size * InputVector.Size + (HasBias ? OutputVector.Size : 0);
    internal static const bool Filled = Layout.Layout == LayoutType.Optimal;
    public static const int WeightStorageSize = Filled ? UP(OutputVector.Size) * UP(InputVector.Size) : OutputVector.Size * InputVector.Size;
    // The other layout has the room for a bias even when there is none.
    public static const int BiasStorageSize = Filled ? UP(OutputVector.Size) : (HasBias ? OutputVector.Size : 0);
    public static const int StorageSize = WeightStorageSize + BiasStorageSize;

    internal Activation activation;
    public __init(Activation act = Activation()) { activation = act; }
    public static int nextOffset(int baseOffset) { return baseOffset + StorageSize; }

    [Differentiable] [ForceInline]
    public OutputVector eval<A>(InputVector input, A parameterAddr) ADDRESS
    {
        OutputVector y;
        if (HasBias)
        {
            let biasAddr = parameterAddr.getOffset(WeightStorageSize);
            y = input.linearTransform<A, Layout, OutputVector>(parameterAddr, biasAddr);
        }
        else
        {
            y = input.linearTransform<A, Layout, OutputVector>(parameterAddr);
        }
        return activation.eval<OutputVector>(y);
    }
}
