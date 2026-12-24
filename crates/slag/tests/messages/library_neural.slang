// targets: spirv wgsl
// What a program asks of the module is wrong at the place where it asks.
import slang.neural;

typealias Address = BindlessAddress<float>;
typealias Small = SharedMemorySize<half, TargetEnum.SPIR_V, ExecutionMode.Inference, 32, 1, 16, 16>;
typealias Waves = WaveTangledVector<float, Small, 16, 32, 1>;

uniform RWStructuredBuffer<float>.Handle weights;
RWStructuredBuffer<float> numbers;

[shader("compute")]
[numthreads(32, 1, 1)]
void memory(uint id : SV_GroupIndex)
{
    let y = Waves(1.0f).linearTransform<Address, LinearLayout, Waves>(Address(weights));
    numbers[id] = y[int(id % 16)];
}
