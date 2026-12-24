// The shared memory that products of matrices need, and how large it has to be.
implementing neural;

#define REAL(T) where T : __BuiltinFloatingPointType where T.Differential == T
#define MAX(A, B) ((A) > (B) ? (A) : (B))
#define UP(SIZE, STEP) (((SIZE) + (STEP) - 1) / (STEP))

public enum TargetEnum : uint32_t
{
    CUDA = 0,
    SPIR_V = 1,
    Metal = 2,
}
public enum ExecutionMode : uint32_t
{
    Inference = 0,
    Training = 1,
}

public interface ISharedMemorySize
{
    static const uint Bytes;
}
public struct SharedMemoryPool<ShMemSize : ISharedMemorySize>
{
    internal static groupshared uint4 data[ShMemSize.Bytes / sizeof(uint4)];

    // The number `index` of those that start at a place of the memory and follow each other.
    [ForceInline]
    internal static T read<T>(uint first, int index) where T : __BuiltinFloatingPointType
    {
        static const int Each = sizeof(uint4) / sizeof(T);
        return bit_cast<T[Each]>(data[first + index / Each])[index % Each];
    }
    // Numbers of an array, as many as fill this many places of the memory.
    [ForceInline]
    internal static void write<F, let Places : int, T, let Size : int>(uint first, T[Size] values, int from)
        where F : __BuiltinFloatingPointType
        where T : __BuiltinFloatingPointType
    {
        static const int Each = sizeof(uint4) / sizeof(F);
        [ForceUnroll]
        for (int place = 0; place < Places; place++)
        {
            F[Each] line;
            [ForceUnroll]
            for (int i = 0; i < Each; i++)
                line[i] = __realCast<F>(values[from + place * Each + i]);
            data[first + place] = bit_cast<uint4>(line);
        }
    }
}

// What one layer needs.
// The sizes are part of the interface, because programs put them into their own declarations.
// Tiles have 16 rows and columns, and 8 for Metal.
// `Vector` is the number of values of the type `half` in a `uint4`.
internal struct LayerSize<T, TargetEnum Target, ExecutionMode Mode, int N, int Waves, int In, int Out> REAL(T)
{
    static const bool Trains = Mode == ExecutionMode.Training;
    static const int Vector = 8;
    static const int Rows = UP(Out, 16);
    static const int Columns = UP(In, 16);
    static const int Lanes = UP(N, 16);
    static const int PerTile = 256 * sizeof(T) / sizeof(uint4);

    static const int HeightA = (Trains ? MAX(Rows, Columns) : Rows) * 16;
    static const int WidthB = (Trains ? MAX(Lanes, Columns) : Lanes) * 16;
    static const uint Product = (HeightA * 16 / Vector + WidthB * 16 / Vector * sizeof(T) / sizeof(half) * Waves) * sizeof(uint4);

    static const int LineMetal = UP(8 * sizeof(T), sizeof(uint4));
    static const uint ProductMetal = uint(Waves) * uint(N * LineMetal) * sizeof(uint4);
    static const uint GradientMetal = Trains ? uint(Waves) * uint(2 * 8 * N + 2 * 8 * N + 64) * sizeof(T) : 0;

    static const uint Gradient = Waves * N * Rows * 16 / Vector * sizeof(uint4)
        + MAX(Waves * N * Columns * 16 / Vector * sizeof(uint4), Columns * 256 * sizeof(T));
    static const int Registers = UP(256 / N * sizeof(T), 4);
    static const uint Exchange = MAX(Waves / 2, 1) * Rows * Columns * UP(Registers * N * 4, sizeof(uint4)) * sizeof(uint4);
    static const uint Bias = (Waves * N * 16 / Vector + Waves * PerTile) * sizeof(uint4)
        + UP(Waves * ((Out + 1) & ~1) * sizeof(T), sizeof(uint4)) * sizeof(uint4);
    static const uint Training = Trains ? MAX(MAX(Gradient, Exchange), Bias) : 0;

    static const uint Bytes = MAX(Target == TargetEnum.Metal ? MAX(ProductMetal, GradientMetal) : Product, Training);
}
internal interface ILayerSizes
{
    static const uint Bytes;
}
internal struct NoLayers : ILayerSizes
{
    static const uint Bytes = 0;
}
internal struct LayerSizes<T, TargetEnum Target, ExecutionMode Mode, int N, int Waves, int In, int Out, let each Rest : int> : ILayerSizes REAL(T)
{
    static const uint First = LayerSize<T, Target, Mode, N, Waves, In, Out>.Bytes;
    typealias Others = __packBranch(Rest, NoLayers, LayerSizes<T, Target, Mode, N, Waves, Out, __first(Rest), __trimFirst(Rest)>);
    static const uint Bytes = MAX(First, Others.Bytes);
}

// The memory for a network, of which the sizes of all layers follow each other.
public struct SharedMemorySize<T, TargetEnum Target, ExecutionMode ExeMode, int SubgroupSize, int SubgroupCount, int FirstLayerSize, int SecondLayerSize, let each RestLayerSize : int> : ISharedMemorySize REAL(T)
{
    public static const uint Bytes = LayerSizes<T, Target, ExeMode, SubgroupSize, SubgroupCount, FirstLayerSize, SecondLayerSize, RestLayerSize>.Bytes;
}
