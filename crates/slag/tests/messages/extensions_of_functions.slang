[Differentiable]
float square(float x) { return x * x; }

__func_extension __apply(square)(float x) -> float { return x; }
__func_extension __dispatch_kernel(square, uint3(1), uint3(1))(float x) -> float { return x; }
__func_extension __func_as_type(square)(float x) -> float { return x; }
