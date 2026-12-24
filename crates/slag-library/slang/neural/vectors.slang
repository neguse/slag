// The module `slang.neural`: small networks inside of shaders, with derivatives.
//
// Names, parameters and layouts of numbers in memory are those of upstream, and so are the bodies of the activations and of the encoder (Apache License 2.0 with LLVM exception).
// The products of matrices are slag's own.

[ExperimentalModule]
module neural;

#define REAL(T) where T : __BuiltinFloatingPointType where T.Differential == T
#define ADDRESS where Address : IPointerLikeAddress<T> where Address.Differential : IPointerLikeAddress<T>
#define TRANSFORMS where Layout : IStorageLayout where OutputVector : IVector<T>

// What a layer can take numbers from and put them into.
internal interface IArrayAccessor<T> : IDifferentiable REAL(T)
{
    // An encoder has to find a derivative for the position that it is given in this form.
    __subscript(int index) -> T { [Differentiable] get; [Differentiable] set; }
}
internal extension<T, int N> Array<T, N> : IArrayAccessor<T> REAL(T)
{
    internal __subscript(int index) -> T
    {
        [ForceInline] [Differentiable] get { return this[index]; }
        [ForceInline] [Differentiable] set { this[index] = newValue; }
    }
}

public interface IVector<T> : IDifferentiable, IArrayAccessor<T> REAL(T)
{
    public static const int Size;
    __constraint Differential : IVector<T>;

    public __subscript(int index) -> T
    {
        [Differentiable] get;
        [Differentiable] set;
    }
    public __init();
    public __init(T value);
    public __init(T[This.Size] data);
    public __init<InputArray : IArray<T>>(InputArray data);
    public __init(This other);

    // The product of a matrix with this vector.
    // The matrix has a row for each number of the result.
    [Differentiable] public OutputVector linearTransform<Address, Layout, OutputVector>(Address weightAddress) ADDRESS TRANSFORMS;
    [Differentiable] public OutputVector linearTransform<Address, Layout, OutputVector>(Address weightAddress, Address biasAddress) ADDRESS TRANSFORMS;
}

// A vector of which every thread has its own, for calculations without other threads.
public struct InlineVector<T, int N> : IVector<T> REAL(T)
{
    public typealias Differential = InlineVector<T, N>;
    public static const int Size = N;
    internal T[N] data;
    public int getCount() { return N; }

    public __init() { this.data = {}; }
    public __init(T value)
    {
        [ForceUnroll]
        for (int i = 0; i < N; i++)
            this.data[i] = value;
    }
    public __init(T[Size] data) { this.data = data; }
    public __init(This other) { this.data = other.data; }
    public __init<InputArray : IArray<T>>(InputArray data)
    {
        static_assert(data.getCount() >= N, "an array needs a number for each place of the vector");
        [ForceUnroll]
        for (int i = 0; i < N; i++)
            this.data[i] = data[i];
    }
    public __subscript(int index) -> T
    {
        [ForceInline] [Differentiable] get { return this.data[index]; }
        [ForceInline] [Differentiable] set { this.data[index] = newValue; }
    }

    [HasTrivialForwardDerivative]
    [BackwardDerivative(linearTransformBwd)]
    public OutputVector linearTransform<Address, Layout, OutputVector>(Address weightAddress) ADDRESS TRANSFORMS
    {
        OutputVector output = OutputVector();
        [MaxIters(OutputVector.Size)]
        for (int row = 0; row < OutputVector.Size; row++)
        {
            let weights = weightAddress.getOffset(row * N);
            T sum = T(0);
            [ForceUnroll]
            for (int column = 0; column < N; column++)
                sum += data[column] * weights[column];
            output[row] = sum;
        }
        return output;
    }
    [HasTrivialForwardDerivative]
    [BackwardDerivative(linearTransformBwd)]
    public OutputVector linearTransform<Address, Layout, OutputVector>(Address weightAddress, Address biasAddress) ADDRESS TRANSFORMS
    {
        OutputVector output = this.linearTransform<Address, Layout, OutputVector>(weightAddress);
        [ForceUnroll]
        for (int i = 0; i < OutputVector.Size; i++)
            output[i] = output[i] + biasAddress[i];
        return output;
    }

    public static void linearTransformBwd<Address, Layout, OutputVector>(
        inout DifferentialPair<This> dthis,
        DifferentialPtrPair<Address> dparameters,
        OutputVector.Differential doutput) ADDRESS TRANSFORMS
    {
        T[N] sums = {};
        [MaxIters(OutputVector.Size)]
        for (int row = 0; row < OutputVector.Size; row++)
        {
            let weights = dparameters.p.getOffset(row * N);
            let gradients = dparameters.d.getOffset(row * N);
            T change = doutput[row];
            [ForceUnroll]
            for (int column = 0; column < N; column++)
            {
                sums[column] += weights[column] * change;
                gradients.atomicAdd(column, dthis.p.data[column] * change);
            }
        }
        dthis = DifferentialPair<This>(dthis.p, This.Differential(sums));
    }
    public static void linearTransformBwd<Address, Layout, OutputVector>(
        inout DifferentialPair<This> dthis,
        DifferentialPtrPair<Address> dWeightAddress,
        DifferentialPtrPair<Address> dBiasAddress,
        OutputVector.Differential doutput) ADDRESS TRANSFORMS
    {
        linearTransformBwd<Address, Layout, OutputVector>(dthis, dWeightAddress, doutput);
        [ForceUnroll]
        for (int i = 0; i < OutputVector.Size; i++)
            dBiasAddress.d.atomicAdd(i, doutput[i]);
    }
}
