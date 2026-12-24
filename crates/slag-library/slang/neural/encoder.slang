// Positions as numbers that a network can learn from: tables of features at the corners of a grid of simplices, in several sizes.
//
// The steps are those of upstream (Apache License 2.0 with LLVM exception), because trained tables only fit to them.
implementing neural;

#define REAL(T) where T : __BuiltinFloatingPointType where T.Differential == T
#define ADDRESS where Address : IPointerLikeAddress<T> where Address.Differential : IPointerLikeAddress<T>
#define EACH(I, FROM, TO) [ForceUnroll] for (int I = FROM; I < TO; I++)

public interface IStaticEncoder<T, InArray, OutArray> REAL(T)
    where InArray : IArrayAccessor<T>
    where OutArray : IArrayAccessor<T>
{
    public associatedtype HyperParameters;
    [Differentiable] public OutArray encode(in InArray input);
}
public interface ITrainableEncoder<T, InArray, OutArray> REAL(T)
    where InArray : IArrayAccessor<T>
    where InArray : IDifferentiable
    where OutArray : IArrayAccessor<T>
    where OutArray : IDifferentiable
{
    public associatedtype HyperParameters;
    [Differentiable] public OutArray encode<Address>(in InArray input, Address parametersAddress) ADDRESS;
}

public struct PermutoEncoder<T, int Dimensions, int FeatureDimensionPerEntry, uint Log2HashmapSize, uint MaxLevels, InArray, OutArray>
    : ITrainableEncoder<T, InArray, OutArray> REAL(T)
    where InArray : IArrayAccessor<T>, IDifferentiable
    where OutArray : IArrayAccessor<T>, IDifferentiable
{
    public struct PerLevelInfo
    {
        public uint currentLevelIndex;
        // In entries of the table.
        public uint offsetOfFeatureTable;
        public uint featureTableSize;
        public float scale;
        public float scalesPerDim[Dimensions];
        public float shiftsPerDim[Dimensions];
    }
    public struct HyperParameters
    {
        // Levels above this one give zeros.
        public float maxLevel;
        public PerLevelInfo[MaxLevels] levelInfo;
    };
    internal HyperParameters params;
    public __init(HyperParameters params) { this.params = params; }

    // A simplex has one corner more than there are dimensions.
    internal static const int Corners = Dimensions + 1;

    // Puts a position into the plane in which the grid lies.
    [Differentiable]
    internal static void lift(InArray position, no_diff PerLevelInfo level, out float result[Corners])
    {
        float sum = 0.0f;
        [ForceUnroll]
        for (int d = Dimensions - 1; d >= 0; --d)
        {
            float x = (__realCast<float>(position[d]) + level.shiftsPerDim[d]) * level.scalesPerDim[d];
            result[d + 1] = sum - float(d + 1) * x;
            sum += x;
        }
        result[0] = sum;
    }
    // Finds the simplex around a point: its first corner, and the order in which the others follow.
    internal static void findSimplex(float point[Corners], out int corner[Corners], out int rank[Corners])
    {
        rank = {};
        int sum = 0;
        EACH(d, 0, Corners)
        {
            float v = point[d] * (1.0f / float(Corners));
            float up = ceil(v) * float(Corners);
            float down = floor(v) * float(Corners);
            corner[d] = int(up - point[d] < point[d] - down ? up : down);
            sum += corner[d];
        }
        sum /= Corners;
        EACH(d, 0, Dimensions)
        {
            float distance = point[d] - float(corner[d]);
            EACH(e, d + 1, Corners)
            {
                if (distance < point[e] - float(corner[e]))
                    rank[d]++;
                else
                    rank[e]++;
            }
        }
        EACH(d, 0, Corners)
        {
            rank[d] += sum;
            int turn = rank[d] < 0 ? Corners : rank[d] > Dimensions ? -Corners : 0;
            rank[d] += turn;
            corner[d] += turn;
        }
    }
    // How near the point is to each corner.
    [Differentiable]
    internal static void weigh(float point[Corners], no_diff int corner[Corners], no_diff int rank[Corners], out float weights[Corners + 1])
    {
        weights = {};
        EACH(d, 0, Corners)
        {
            float delta = (point[d] - float(corner[d])) * (1.0f / float(Corners));
            weights[Dimensions - rank[d]] += delta;
            weights[Corners - rank[d]] -= delta;
        }
        weights[0] += 1.0f + weights[Corners];
    }

    // The place of the features of a corner in the table.
    internal static uint find(PerLevelInfo level, uint32_t key[Dimensions])
    {
        uint32_t hash = 0;
        EACH(d, 0, Dimensions)
            hash = (hash + key[d]) * 2531011u;
        return (level.offsetOfFeatureTable + hash % level.featureTableSize) * FeatureDimensionPerEntry;
    }
    [HasTrivialForwardDerivative]
    [BackwardDerivative(readFeaturesBwd)]
    internal static T[FeatureDimensionPerEntry] readFeatures<Address>(Address table, uint first) ADDRESS
    {
        T result[FeatureDimensionPerEntry];
        EACH(f, 0, FeatureDimensionPerEntry)
            result[f] = table[first + f];
        return result;
    }
    internal static void readFeaturesBwd<Address>(DifferentialPtrPair<Address> table, uint first, T.Differential[FeatureDimensionPerEntry] change) ADDRESS
    {
        EACH(f, 0, FeatureDimensionPerEntry)
            table.d.atomicAdd(first + f, change[f]);
    }

    [Differentiable]
    internal static void encodeLevel<Address>(InArray position, no_diff PerLevelInfo level, Address table, inout OutArray result) ADDRESS
    {
        float point[Corners];
        lift(position, level, point);
        int corner[Corners];
        int rank[Corners];
        no_diff findSimplex(point, corner, rank);
        float weights[Corners + 1];
        weigh(point, corner, rank, weights);

        let first = level.currentLevelIndex * FeatureDimensionPerEntry;
        EACH(k, 0, Corners)
        {
            uint32_t key[Dimensions];
            EACH(d, 0, Dimensions)
                key[d] = uint(corner[d] + k) - (rank[d] > Dimensions - k ? uint(Corners) : 0u);
            T features[FeatureDimensionPerEntry] = readFeatures(table, no_diff find(level, key));
            EACH(f, 0, FeatureDimensionPerEntry)
                result[first + f] += T(weights[k]) * features[f];
        }
    }

    [Differentiable]
    public OutArray encode<Address>(in InArray input, Address parametersAddress) ADDRESS
    {
        OutArray result = OutArray();
        EACH(i, 0, int(MaxLevels))
        {
            EACH(f, 0, FeatureDimensionPerEntry)
                result[params.levelInfo[i].currentLevelIndex * FeatureDimensionPerEntry + f] = T(0);
            if (float(params.levelInfo[i].currentLevelIndex) < params.maxLevel + 1e-3f)
                encodeLevel<Address>(input, params.levelInfo[i], parametersAddress, result);
        }
        return result;
    }
}
