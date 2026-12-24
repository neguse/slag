interface IShape { float area(); }
RWStructuredBuffer<float> output;

[shader("compute")] [numthreads(1, 1, 1)]
void fill(uniform IShape shape) { output[0] = shape.area(); }
