// Products of weights with the vectors of all threads of a wave at once, and the vectors that use them.
//
// The vectors of a wave are the columns of a matrix.
// A matrix is cut into tiles, because targets only multiply matrices of a few sizes, and what is behind the end of a vector or a matrix counts as zero.
// Numbers get from threads into tiles and back through shared memory, of which each wave has a part of its own.
// All steps give it the same size, so waves do not have to wait for each other.
implementing neural;

#define REAL(T) where T : __BuiltinFloatingPointType where T.Differential == T
#define ADDRESS where Address : IPointerLikeAddress<T> where Address.Differential : IPointerLikeAddress<T>
#define TRANSFORMS where Layout : IStorageLayout where OutputVector : IVector<T>
#define UP(SIZE, STEP) (((SIZE) + (STEP) - 1) / (STEP))
#define EACH(I, COUNT) [ForceUnroll] for (int I = 0; I < COUNT; I++)

public int getWaveCount() { return int(WaveGetNumWaves()); }

// The order of the numbers of a matrix with `M` rows and `K` columns in memory.
internal struct Place<let Tiled : bool, let Side : int, let M : int, let K : int>
{
    // Metal loads tiles out of whole rows.
    // The others have the numbers of each tile together.
    static const bool Apart = Tiled && Side == 16;
    static const int Row = Apart ? UP(K, 16) * 16 : K;
    static const int Stride = Apart ? 16 : Row;
    [ForceInline]
    static uint of(int row, int column)
    {
        if (Apart)
            return uint((row / 16 * (Row / 16) + column / 16) * 256 + row % 16 * 16 + column % 16);
        return uint(row * Row + column);
    }
}

// Products with tiles of `Side` rows and columns, of which the factors have the type `F` and the sums the type `T`, for a matrix with `M` rows and `K` columns.
[require(cooperative_matrix, subgroup_basic)]
internal struct Products<T, F, let Side : int, let Tiled : bool, let M : int, let K : int, ShMemSize : ISharedMemorySize, let N : int, let Waves : int> REAL(T)
    where F : __BuiltinFloatingPointType
{
    typealias Pool = SharedMemoryPool<ShMemSize>;
    typealias Use = linalg.CoopMatMatrixUse;
    typealias Order = linalg.CoopMatMatrixLayout;
    typealias Matrix<U : __BuiltinFloatingPointType, let R : Use> = linalg.CoopMat<U, MemoryScope.Subgroup, Side, Side, R>;
    typealias Left = Matrix<F, Use.MatrixA>;
    typealias Right = Matrix<F, Use.MatrixB>;
    typealias Sum = Matrix<T, Use.MatrixAccumulator>;
    typealias At = Place<Tiled, Side, M, K>;

    // How many places of the shared memory a line of a tile takes.
    static const int Line = UP(Side * sizeof(F), sizeof(uint4));
    static const int SumLine = UP(Side * sizeof(T), sizeof(uint4));
    static const int Lanes = UP(N, Side);
    // A wave has room for whole tiles, even with fewer threads than a tile has lines.
    static const int Room = Lanes * Side * (Line > SumLine ? Line : SumLine);
    // Tiles can be loaded from where they are when they do not end behind the matrix, or when there is room for them.
    static const bool Whole = Tiled || M % Side == 0 && K % Side == 0;

    [ForceInline]
    static uint own()
    {
        static_assert(uint(Waves * Room) * sizeof(uint4) <= ShMemSize.Bytes, "'ShMemSize' of 'WaveTangledVector' has too few bytes for this type of numbers and these waves");
        return __waveIndex() * uint(Room);
    }

    // Makes tiles from `Side` numbers of each thread, which are a line of them in the given order.
    [ForceInline]
    static void gather<let R : Use, let Along : Order, let Size : int>(T[Size] values, int tile, out Matrix<F, R>[Lanes] result)
    {
        let first = own();
        Pool.write<F, Line>(first + WaveGetLaneIndex() * Line, values, tile * Side);
        // Lines without a thread count as zero.
        if (N % Side != 0)
            for (uint line = WaveGetLaneIndex() + N; line < uint(Lanes * Side); line += N)
                EACH(i, Line)
                    Pool.data[first + line * Line + i] = uint4(0);
        GroupMemoryBarrierWithWaveSync();
        EACH(l, Lanes)
            result[l] = Matrix<F, R>.Load<Along, uint4>(Pool.data, first + uint(l * Side * Line), uint(Line));
        GroupMemoryBarrierWithWaveSync();
    }

    // The tile of the weights, or of their transpose, at this row and column of tiles.
    [ForceInline]
    static Left weightTile<let Turned : bool, Address>(Address weights, int row, int column) where Address : IPointerLikeAddress<T>
    {
        static const Order Rows = Turned ? Order.ColumnMajor : Order.RowMajor;
        if (Whole)
        {
            let first = Turned ? At.of(column * Side, row * Side) : At.of(row * Side, column * Side);
            return Left.__sameUse(weights.loadTile<Side, Use.MatrixA, Rows>(first, uint(At.Stride)));
        }
        static const int Each = Side / Line;
        let first = own();
        for (uint place = WaveGetLaneIndex(); place < uint(Side * Line); place += uint(N))
        {
            F[Each] line;
            EACH(i, Each)
            {
                int x = row * Side + int(place) / Line;
                int y = column * Side + int(place) % Line * Each + i;
                int r = Turned ? y : x;
                int c = Turned ? x : y;
                line[i] = r < M && c < K ? __realCast<F>(weights[At.of(r, c)]) : F(0);
            }
            Pool.write<F, 1>(first + place, line, 0);
        }
        GroupMemoryBarrierWithWaveSync();
        let tile = Left.Load<Order.RowMajor, uint4>(Pool.data, first, uint(Line));
        GroupMemoryBarrierWithWaveSync();
        return tile;
    }

    // The product of the weights with the vectors, or of their transpose.
    [ForceInline]
    static T[UP(Turned ? K : M, Side) * Side] multiply<let Turned : bool, Address, let Size : int>(T[Size] values, Address weights) where Address : IPointerLikeAddress<T>
    {
        static const int Rows = UP(Turned ? K : M, Side);
        static const int Columns = UP(Turned ? M : K, Side);
        Sum[Rows * Lanes] sums;
        EACH(i, Rows * Lanes)
            sums[i] = Sum(T(0));
        EACH(column, Columns)
        {
            Right[Lanes] right;
            gather<Use.MatrixB, Order.ColumnMajor>(values, column, right);
            EACH(row, Rows)
            {
                let left = weightTile<Turned>(weights, row, column);
                EACH(l, Lanes)
                    sums[row * Lanes + l] = linalg.coopMatMulAdd<T, false>(left, right[l], sums[row * Lanes + l]);
            }
        }
        T[Rows * Side] result;
        let first = own();
        EACH(row, Rows)
        {
            EACH(l, Lanes)
                sums[row * Lanes + l].Store<Order.ColumnMajor, uint4>(Pool.data, first + uint(l * Side * SumLine), uint(SumLine));
            GroupMemoryBarrierWithWaveSync();
            EACH(i, Side)
                result[row * Side + i] = Pool.read<T>(first + WaveGetLaneIndex() * SumLine, i);
            GroupMemoryBarrierWithWaveSync();
        }
        return result;
    }

    // Adds the products of all numbers of two vectors to the derivatives of the weights, summed over the threads.
    [ForceInline]
    static void addProducts<Address, let SizeM : int, let SizeK : int>(T[SizeM] changes, T[SizeK] values, Address gradients) where Address : IPointerLikeAddress<T>
    {
        static const int Rows = UP(M, Side);
        static const int Columns = UP(K, Side);
        Right[Lanes][Columns] right;
        EACH(column, Columns)
            gather<Use.MatrixB, Order.RowMajor>(values, column, right[column]);
        let first = own();
        EACH(row, Rows)
        {
            Left[Lanes] left;
            gather<Use.MatrixA, Order.ColumnMajor>(changes, row, left);
            EACH(column, Columns)
            {
                Sum sum = Sum(T(0));
                EACH(l, Lanes)
                    sum = linalg.coopMatMulAdd<T, false>(left[l], right[column][l], sum);
                sum.Store<Order.RowMajor, uint4>(Pool.data, first, uint(SumLine));
                GroupMemoryBarrierWithWaveSync();
                for (int i = int(WaveGetLaneIndex()); i < Side * Side; i += N)
                {
                    int r = row * Side + i / Side;
                    int c = column * Side + i % Side;
                    if (r < M && c < K)
                        gradients.atomicAdd(At.of(r, c), Pool.read<T>(first, i));
                }
                GroupMemoryBarrierWithWaveSync();
            }
        }
    }

    // Adds a vector to the derivatives of the bias, summed over the threads.
    [ForceInline]
    static void addSums<Address, let Size : int>(T[Size] changes, Address gradients) where Address : IPointerLikeAddress<T>
    {
        let first = own();
        EACH(row, UP(M, Side))
        {
            Pool.write<T, SumLine>(first + WaveGetLaneIndex() * SumLine, changes, row * Side);
            GroupMemoryBarrierWithWaveSync();
            for (int i = int(WaveGetLaneIndex()); i < Side && row * Side + i < M; i += N)
            {
                T sum = T(0);
                for (int lane = 0; lane < N; lane++)
                    sum += Pool.read<T>(first, lane * Side + i);
                gradients.atomicAdd(uint(row * Side + i), sum);
            }
            GroupMemoryBarrierWithWaveSync();
        }
    }
}

// Metal multiplies tiles of 8 rows and columns with one type of numbers.
// The other targets have tiles of 16, and more of them multiply `half` than `float`.
#define FOR_TARGET(CODE) \
    __target_switch \
    { \
    case metal: CODE(T, 8) \
    default: CODE(half, 16) \
    }

// A vector of which the threads of a wave calculate the products together.
[require(cuda_metal_spirv, cooperative_matrix, subgroup_basic)]
public struct WaveTangledVector<T, ShMemSize : ISharedMemorySize, int N, int SubgroupSize, int SubgroupCount> : IVector<T> REAL(T)
{
    public typealias Differential = WaveTangledVector<T, ShMemSize, N, SubgroupSize, SubgroupCount>;
    public typealias ShMemPool = SharedMemoryPool<ShMemSize>;
    public static const int Size = N;
    // What is behind the last number stays zero.
    internal static const int Room = UP(N, 16) * 16;
    internal T[Room] data;
    public int getCount() { return N; }

    [ForceInline] public __init() { this.data = {}; }
    [ForceInline] public __init(T value)
    {
        this.data = {};
        EACH(i, N) this.data[i] = value;
    }
    [ForceInline] public __init(T[Size] inData)
    {
        this.data = {};
        EACH(i, N) this.data[i] = inData[i];
    }
    [ForceInline] public __init(This other) { this.data = other.data; }
    [ForceInline] public __init<InputArray : IArray<T>>(InputArray inData)
    {
        this.data = {};
        EACH(i, N) this.data[i] = inData[i];
    }
    public __subscript(int index) -> T
    {
        [ForceInline] [Differentiable] get { return this.data[index]; }
        [ForceInline] [Differentiable] set { this.data[index] = newValue; }
    }

    internal typealias For<F : __BuiltinFloatingPointType, let Side : int, Layout : IStorageLayout, let Out : int> =
        Products<T, F, Side, Layout.Layout == LayoutType.Optimal, Out, N, ShMemSize, SubgroupSize, SubgroupCount>;

    [ForceInline]
    [HasTrivialForwardDerivative]
    [BackwardDerivative(linearTransformBwd)]
    [require(cuda_metal_spirv)]
    public OutputVector linearTransform<Address, Layout, OutputVector>(Address weightAddress) ADDRESS TRANSFORMS
    {
        #define PRODUCT(F, SIDE) return OutputVector(For<F, SIDE, Layout, OutputVector.Size>.multiply<false>(data, weightAddress));
        FOR_TARGET(PRODUCT)
    }
    [ForceInline]
    [HasTrivialForwardDerivative]
    [BackwardDerivative(linearTransformBwd)]
    [require(cuda_metal_spirv)]
    public OutputVector linearTransform<Address, Layout, OutputVector>(Address weightAddress, Address biasAddress) ADDRESS TRANSFORMS
    {
        OutputVector output = this.linearTransform<Address, Layout, OutputVector>(weightAddress);
        EACH(i, OutputVector.Size)
            output[i] = output[i] + biasAddress[i];
        return output;
    }

    [ForceInline]
    internal static void linearTransformBwd<Address, Layout, OutputVector>(
        inout DifferentialPair<This> dthis,
        DifferentialPtrPair<Address> dWeightAddress,
        OutputVector.Differential doutput) ADDRESS TRANSFORMS
    {
        static const int Out = OutputVector.Size;
        T[UP(Out, 16) * 16] changes = {};
        EACH(i, Out)
            changes[i] = doutput[i];
        #define GRADIENTS(F, SIDE) \
            typealias P = For<F, SIDE, Layout, Out>; \
            P.addProducts(changes, dthis.p.data, dWeightAddress.d); \
            dthis = DifferentialPair<This>(dthis.p, This(P.multiply<true>(changes, dWeightAddress.p)));
        FOR_TARGET(GRADIENTS)
        // Whoever goes on finds the derivatives of all threads.
        AllMemoryBarrierWithGroupSync();
    }
    [ForceInline]
    internal static void linearTransformBwd<Address, Layout, OutputVector>(
        inout DifferentialPair<This> dthis,
        DifferentialPtrPair<Address> dWeightAddress,
        DifferentialPtrPair<Address> dBiasAddress,
        OutputVector.Differential doutput) ADDRESS TRANSFORMS
    {
        static const int Out = OutputVector.Size;
        T[UP(Out, 16) * 16] changes = {};
        EACH(i, Out)
            changes[i] = doutput[i];
        #define SUMS(F, SIDE) For<F, SIDE, Layout, Out>.addSums(changes, dBiasAddress.d);
        FOR_TARGET(SUMS)
        linearTransformBwd<Address, Layout, OutputVector>(dthis, dWeightAddress, doutput);
    }
}
