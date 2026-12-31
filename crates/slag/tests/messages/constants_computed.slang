// A type can compute what its interface asks for as a constant. The length of an array and everything else that a type depends on has to be known here.
interface IRows { static const int count; }
RWStructuredBuffer<int> numbers;
int asked() { return numbers[7]; }
struct Computed : IRows { static const int count = asked(); }
struct Rows<R : IRows> { int all[R.count]; }

int from<R : IRows>(int i)
{
    static_assert(R.count > 2, "too few rows");
    Rows<R> rows;
    rows.all[i] = 1;
    vector<float, R.count> line = 1;
    return rows.all[i + 1] + int(line[i]);
}

[shader("compute")] [numthreads(1, 1, 1)]
void main() { numbers[0] = from<Computed>(numbers[1]); }
