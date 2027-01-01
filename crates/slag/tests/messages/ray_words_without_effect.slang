// The stages of ray tracing exchange only variables that are 'static'. Elsewhere their words say nothing.
struct Light { float4 color; };

[__vulkanRayPayload] static Light fine;
hitAttributeEXT static float2 corner;

[__vulkanRayPayload(1)] Light sun;
layout(location = 2) rayPayloadEXT float4 lamp;
hitAttributeEXT float2 place;
hitAttributeEXT ConstantBuffer<Light> lights;
[__vulkanCallablePayload] cbuffer Frame { float time; }

struct Hit {
    hitAttributeEXT float2 place;
    [__vulkanHitObjectAttributes] float angle;
    hitAttributeEXT property float half { get { return angle / 2; } }
}
hitAttributeEXT float bright(hitAttributeEXT float2 a, [__vulkanRayPayload] inout Light b) {
    hitAttributeEXT float c = a.x;
    [__vulkanRayPayload] Light d = b;
    return c + d.color.x;
}

// The same for the word for variables of the program.
__global float total;
struct Sum { __global float part; }
void add(__global float x) { __global float y = x; total += y; }
__global cbuffer Other { float other; }
__global void nothing() {}
