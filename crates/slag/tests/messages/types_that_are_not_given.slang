// targets: hlsl
interface IShape { float area(); }
type_param Shape : IShape;
__generic_value_param Count : int;
RWStructuredBuffer<float> output;
RWStructuredBuffer<Shape> shapes;

[shader("compute")] [numthreads(1, 1, 1)]
void measure()
{
    output[0] = shapes[0].area() * Count;
}
