// Copies the weights of a whole network from one order in memory to the other.
implementing neural;

#define REAL(T) where T : __BuiltinFloatingPointType where T.Differential == T
#define UP(SIZE) (((SIZE) + 15) / 16 * 16)
#define ON_TARGETS [require(cuda, compute)] [require(metal, compute)] [require(spirv, spirv_1_0, compute)]

// Numbers of the layers that follow each other, row by row and in the order of the target.
internal interface ILayerCounts
{
    static const int Linear;
    static const int Filled;
}
internal struct NoCounts : ILayerCounts
{
    static const int Linear = 0;
    static const int Filled = 0;
}
// Each bit of `Biases` stands for a layer, the lowest for the first.
internal struct LayerCounts<uint64_t Biases, int In, int Out, let each Rest : int> : ILayerCounts
{
    typealias Others = __packBranch(Rest, NoCounts, LayerCounts<(Biases >> 1), Out, __first(Rest), __trimFirst(Rest)>);
    static const int Linear = In * Out + ((Biases & 1ull) != 0ull ? Out : 0) + Others.Linear;
    static const int Filled = UP(In) * UP(Out) + UP(Out) + Others.Filled;
}

// Where the layer is of which a number is copied.
internal struct LayerPlace
{
    uint64_t biases;
    int inputs;
    int linear;
    int filled;
}

[ForceInline]
internal int filledPlace(int row, int column, int columns)
{
    __target_switch
    {
    // Here rows are filled up, but products read rows of the exact size, as in upstream.
    // So sizes on Metal have to be multiples of 16.
    case metal: return row * UP(columns) + column;
    default: return (row / 16 * (UP(columns) / 16) + column / 16) * 256 + row % 16 * 16 + column % 16;
    }
}
[ForceInline]
internal void copyLinear<T, From, To>(inout LayerPlace layer, From source, To target, int outputs, int index) REAL(T)
    where From : IPointerLikeAddress<T>
    where To : IPointerLikeAddress<T>
{
    bool hasBias = (layer.biases & 1ull) != 0ull;
    int weights = layer.inputs * outputs;
    int count = weights + (hasBias ? outputs : 0);
    int filledWeights = UP(layer.inputs) * UP(outputs);
    int at = index - layer.linear;
    if (at >= 0 && at < count)
    {
        int from = at < weights ? filledPlace(at / layer.inputs, at % layer.inputs, layer.inputs) : filledWeights + at - weights;
        target[uint(index)] = source[uint(layer.filled + from)];
    }
    layer = { layer.biases >> 1, outputs, layer.linear + count, layer.filled + filledWeights + UP(outputs) };
}
[ForceInline]
internal void copyFilled<T, From, To>(inout LayerPlace layer, From source, To target, int outputs, int index) REAL(T)
    where From : IPointerLikeAddress<T>
    where To : IPointerLikeAddress<T>
{
    bool hasBias = (layer.biases & 1ull) != 0ull;
    int weights = layer.inputs * outputs;
    int columns = UP(layer.inputs);
    int filledWeights = columns * UP(outputs);
    int at = index - layer.filled;
    if (at >= 0 && at < filledWeights + UP(outputs))
    {
        int row;
        int column;
        __target_switch
        {
        case metal:
            row = at / columns;
            column = at % columns;
        default:
            row = at / 256 / (columns / 16) * 16 + at % 256 / 16;
            column = at / 256 % (columns / 16) * 16 + at % 16;
        }
        int bias = at - filledWeights;
        T value = T(0);
        if (bias >= 0)
        {
            if (hasBias && bias < outputs)
                value = source[uint(layer.linear + weights + bias)];
        }
        else if (row < outputs && column < layer.inputs)
        {
            value = source[uint(layer.linear + row * layer.inputs + column)];
        }
        target[uint(index)] = value;
    }
    layer = { layer.biases >> 1, outputs, layer.linear + weights + (hasBias ? outputs : 0), layer.filled + filledWeights + UP(outputs) };
}

public struct NetworkParameterLayoutConverter<T : __BuiltinFloatingPointType, uint64_t BiasMask, int InputSize, int OutputSize, let each RestDim : int>
    where T.Differential == T
{
    internal typealias Counts = LayerCounts<BiasMask, InputSize, OutputSize, RestDim>;
    public static const int ElementCountLogical = Counts.Linear;
    public static const int ElementCountPhysical = Counts.Filled;
    public static const int BytesLogical = ElementCountLogical * sizeof(T);
    public static const int BytesPhysical = ElementCountPhysical * sizeof(T);

    // Every thread copies the numbers from its own index on, in steps of the count of all threads.
    #define COPY(HOW, COUNT, FROM, TO) \
        if (threadCount == 0) \
            return; \
        for (uint index = threadIndex; index < uint(COUNT); index += threadCount) \
        { \
            LayerPlace layer = { BiasMask, InputSize, 0, 0 }; \
            HOW<T>(layer, FROM, TO, OutputSize, int(index)); \
            expand HOW<T>(layer, FROM, TO, each RestDim, int(index)); \
        }
    ON_TARGETS
    public static void toOptimalLayout<PortableAddress, OptimalAddress>(
        PortableAddress portableLayoutStorage, OptimalAddress optimalLayoutStorage, uint threadIndex, uint threadCount)
        where PortableAddress : IPointerLikeAddress<T>
        where OptimalAddress : IPointerLikeAddress<T>
    {
        COPY(copyFilled, ElementCountPhysical, portableLayoutStorage, optimalLayoutStorage)
    }
    ON_TARGETS
    public static void toPortableLayout<OptimalAddress, PortableAddress>(
        OptimalAddress optimalLayoutStorage, PortableAddress portableLayoutStorage, uint threadIndex, uint threadCount)
        where OptimalAddress : IPointerLikeAddress<T>
        where PortableAddress : IPointerLikeAddress<T>
    {
        COPY(copyLinear, ElementCountLogical, optimalLayoutStorage, portableLayoutStorage)
    }
}
