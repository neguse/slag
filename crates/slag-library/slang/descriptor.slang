// Resources that the host names by numbers.

#define ALL cpp_cuda_glsl_hlsl_metal_spirv_wgsl

enum DescriptorKind
{
    Unknown,
    Texture,
    CombinedTextureSampler,
    ConstantBuffer,
    StorageBuffer,
    Buffer = StorageBuffer,
    Sampler,
    AccelerationStructure,
    UniformTexelBuffer,
    StorageTexelBuffer,
}

enum DescriptorAccess
{
    Unknown = -1,
    Read = 0,
    Write = 2,
    ReadWrite = 1,
    RasterizerOrdered = 3,
    Feedback = 4,
}

[sealed] interface IOpaqueDescriptor
{
    static const DescriptorKind kind;
    static const DescriptorAccess descriptorAccess;
}

enum __DynamicResourceKind
{
    General = 0,
    Sampler = 1,
}

// A descriptor whose type the program chooses where it uses the descriptor.
[__magic("dynamic")]
struct __DynamicResource<let kind : __DynamicResourceKind = __DynamicResourceKind.General>
{
    [__op("resource_as")] T as<T : __IDynamicResourceCastable<kind>>();
    [__op("resource_as")] T asOpaqueDescriptor<T : IOpaqueDescriptor>();
}

interface __IDynamicResourceCastable<let kind : __DynamicResourceKind = __DynamicResourceKind.General> : IOpaqueDescriptor {}

// The name of a resource, which can be in buffers like a number.
// On Vulkan and D3D it is the place in an array of descriptors. A texture with its own sampler has a second number for the sampler.
[__magic("descriptor")]
struct DescriptorHandle<T : IOpaqueDescriptor> : IComparable
{
    [require(glsl_hlsl_spirv_wgsl, descriptor_handle)] [__magic("same_bits")] __init(uint2 handleValue);
    [require(spvBindlessTextureNV, descriptor_handle)] [require(cuda, descriptor_handle)] [__magic("same_bits")] __init(uint64_t handleValue);
    // Handles that are one number for a target are compared as such a number there.
    bool equals(DescriptorHandle<T> other) { return all(uint2(this) == uint2(other)); }
    bool lessThan(DescriptorHandle<T> other)
    {
        if (__isOneNumber<T>())
            return bit_cast<uint64_t>(uint2(this)) < bit_cast<uint64_t>(uint2(other));
        let a = uint2(this);
        let b = uint2(other);
        return a.x < b.x || (a.x == b.x && a.y < b.y);
    }
    bool lessThanOrEquals(DescriptorHandle<T> other)
    {
        if (__isOneNumber<T>())
            return bit_cast<uint64_t>(uint2(this)) <= bit_cast<uint64_t>(uint2(other));
        let a = uint2(this);
        let b = uint2(other);
        return a.x < b.x || (a.x == b.x && a.y <= b.y);
    }
}

extension uint2
{
    [require(glsl_spirv)] [require(hlsl, sm_6_6)] [require(wgsl)] [__magic("same_bits")] __init<T : IOpaqueDescriptor>(DescriptorHandle<T> bindless);
}
extension uint64_t
{
    [require(spvBindlessTextureNV)] [require(cuda)] [__magic("same_bits")] __init<T : IOpaqueDescriptor>(DescriptorHandle<T> bindless);
}

__generic<T : IOpaqueDescriptor>
[require(ALL, descriptor_handle)] [ForceInline]
__prefix T operator *(DescriptorHandle<T> value) { return getDescriptorFromHandle(value); }

[__op("nonuniform")] DescriptorHandle<T> nonuniform<T : IOpaqueDescriptor>(DescriptorHandle<T> ptr);

// What an index into `ResourceDescriptorHeap` or `SamplerDescriptorHeap` gives. The type of the resource follows from where the value goes.
struct UntypedResourceHandle
{
    internal uint index;
    [require(glsl_hlsl_spirv_wgsl, descriptor_handle)] [ForceInline] __init(uint index) { this.index = index; }
}
struct UntypedSamplerHandle
{
    internal uint index;
    [require(glsl_hlsl_spirv_wgsl, descriptor_handle)] [ForceInline] __init(uint index) { this.index = index; }
}
[ForceInline] uint __getUntypedResourceHandleIndex(UntypedResourceHandle h) { return h.index; }
[ForceInline] uint __getUntypedSamplerHandleIndex(UntypedSamplerHandle h) { return h.index; }

struct __ResourceDescriptorHeapType
{
    [require(glsl_hlsl_spirv_wgsl, descriptor_handle)] __subscript(uint index) -> UntypedResourceHandle { [ForceInline] get { return UntypedResourceHandle(index); } }
}
struct __SamplerDescriptorHeapType
{
    [require(glsl_hlsl_spirv_wgsl, descriptor_handle)] __subscript(uint index) -> UntypedSamplerHandle { [ForceInline] get { return UntypedSamplerHandle(index); } }
}
static const __ResourceDescriptorHeapType ResourceDescriptorHeap = {};
static const __SamplerDescriptorHeapType SamplerDescriptorHeap = {};

// The bindings of the arrays of descriptors, when each kind has one of its own.
enum DefaultVkBindlessBindings : uint
{
    Sampler = 0,
    CombinedTextureSampler = 1,
    SampledImage = 2,
    StorageImage = 3,
    UniformTexelBuffer = 4,
    StorageTexelBuffer = 5,
    ConstantBuffer_Read = 6,
    StorageBuffer_Read = 7,
    StorageBuffer_ReadWrite = 7,
    Unknown = 8,
}
// The same with `VK_EXT_mutable_descriptor_type`, where one array has descriptors of several kinds.
enum VkMutableBindlessBindings : uint
{
    Sampler = 0,
    CombinedTextureSampler = 1,
    SampledImage = 2,
    StorageImage = 2,
    UniformTexelBuffer = 2,
    StorageTexelBuffer = 2,
    ConstantBuffer_Read = 2,
    StorageBuffer_Read = 2,
    StorageBuffer_ReadWrite = 2,
    Unknown = 3,
}
public enum BindlessDescriptorOptions
{
    None = 0,
    VkMutable = 1,
}

[require(descriptor_handle)] [__op("descriptor_heap")] T[] __getDynamicResourceHeap<T : IOpaqueDescriptor>(constexpr uint bindingIndex = 0);
[__op("descriptor")] T __descriptor<T : IOpaqueDescriptor>(uint2 handle);
[__magic("same_bits")] uint2 __numbersOfHandle<T : IOpaqueDescriptor>(DescriptorHandle<T> handle);

// In Metal a handle is the resource, and so it is for the interpreter when it runs a program in the place of Metal.
[__magic("same_value")] T __resourceOfHandle<T : IOpaqueDescriptor>(DescriptorHandle<T> handle);
[__magic("is_resource")] bool __isResource<T>();

// The device knows these resources by the number itself, so no array is needed.
[__magic("same_bits")] uint64_t __numberOfHandle<T : IOpaqueDescriptor>(DescriptorHandle<T> handle);
[__op("resource_at")] T __resourceOfNumber<T : IOpaqueDescriptor>(uint64_t number);

#define BINDING(TABLE) \
    T.kind == DescriptorKind.Sampler ? TABLE.Sampler \
    : T.kind == DescriptorKind.CombinedTextureSampler ? TABLE.CombinedTextureSampler \
    : T.kind == DescriptorKind.Texture ? (T.descriptorAccess == DescriptorAccess.Read ? TABLE.SampledImage : TABLE.StorageImage) \
    : T.kind == DescriptorKind.UniformTexelBuffer ? TABLE.UniformTexelBuffer \
    : T.kind == DescriptorKind.StorageTexelBuffer ? TABLE.StorageTexelBuffer \
    : T.kind == DescriptorKind.ConstantBuffer ? TABLE.ConstantBuffer_Read \
    : T.kind == DescriptorKind.StorageBuffer ? (T.descriptorAccess == DescriptorAccess.Read ? TABLE.StorageBuffer_Read : TABLE.StorageBuffer_ReadWrite) \
    : TABLE.Unknown

[require(glsl_hlsl_spirv_wgsl, descriptor_handle)]
T getDescriptorFromDynamicResourceHeap<T : IOpaqueDescriptor>(DescriptorHandle<T> handleValue, constexpr BindlessDescriptorOptions bindlessOptions)
{
    // Vulkan has no array for these. The handle is the address that the device gives for the structure.
    if (T.kind == DescriptorKind.AccelerationStructure)
        return __accelerationStructureAt<T>(uint2(handleValue));
    let binding = bindlessOptions == BindlessDescriptorOptions.None ? uint(BINDING(DefaultVkBindlessBindings)) : uint(BINDING(VkMutableBindlessBindings));
    return __getDynamicResourceHeap<T>(binding)[uint2(handleValue).x];
}

[require(spvDescriptorHeapEXT)]
T getDescriptorFromDescriptorHeapEXT<T : IOpaqueDescriptor>(uint2 handle) { return __descriptor<T>(handle); }

[ForceInline]
bool __isBindlessTextureNVEncodable<T>() { return __isTextureOrSampler<T>(); }
[__magic("encodable")] bool __isTextureOrSampler<T>();

// The type decides, because it is that of the code also when the interpreter runs the program.
[__magic("is_number")] bool __isNumber<T>();
[ForceInline]
bool usesNativeSpirvDescriptorHandle<T : IOpaqueDescriptor>()
{
    return __isNumber<DescriptorHandle<T>>();
}
[ForceInline]
bool __isOneNumber<T : IOpaqueDescriptor>()
{
    __target_switch
    {
    case cuda: return true;
    default: return usesNativeSpirvDescriptorHandle<T>();
    }
}

[require(glsl_hlsl_spirv_wgsl, descriptor_handle)]
T getDescriptorFromExplicitHeapIndex<T : IOpaqueDescriptor>(uint2 handle)
{
    // Nobody compares what the first value of a `static` variable needs with the target, so it can come here for any.
    __target_switch
    {
    case metal:
        static_assert(false, "Metal has no heap where a number finds a resource; declare the resource, or read a 'DescriptorHandle' from memory");
        return __declVal<T>();
    default: break;
    }
    if (usesNativeSpirvDescriptorHandle<T>())
    {
        __target_switch
        {
        case spvDescriptorHeapEXT: return getDescriptorFromDescriptorHeapEXT<T>(handle);
        case spirv:
        default: break;
        }
    }
    return getDescriptorFromHandle(DescriptorHandle<T>(handle));
}

[require(ALL, descriptor_handle)]
T defaultGetDescriptorFromHandle<T : IOpaqueDescriptor>(DescriptorHandle<T> handleValue, constexpr BindlessDescriptorOptions bindlessOptions = BindlessDescriptorOptions.VkMutable)
{
    __target_switch
    {
    case spirv:
    case glsl: return getDescriptorFromDynamicResourceHeap<T>(handleValue, bindlessOptions);
    case metal: return __resourceOfHandle(handleValue);
    case wgsl: return __getDynamicResourceHeap<T>()[uint2(handleValue).x];
    case spvBindlessTextureNV:
        if (__isBindlessTextureNVEncodable<T>())
            return __resourceOfNumber<T>(__numberOfHandle(handleValue));
        return getDescriptorFromDynamicResourceHeap<T>(handleValue, bindlessOptions);
    case spvDescriptorHeapEXT:
        __target_switch
        {
        case spvBindlessTextureNV:
            if (__isBindlessTextureNVEncodable<T>())
                return __resourceOfNumber<T>(__numberOfHandle(handleValue));
            break;
        default: break;
        }
        return getDescriptorFromDescriptorHeapEXT<T>(uint2(handleValue));
    default:
        if (__isResource<DescriptorHandle<T>>())
            return __resourceOfHandle(handleValue);
        return __descriptor<T>(__numbersOfHandle(handleValue));
    }
}

// A program can define this function with `export` to say where its descriptors are.
[require(ALL, descriptor_handle)]
extern T getDescriptorFromHandle<T : IOpaqueDescriptor>(DescriptorHandle<T> handleValue) { return defaultGetDescriptorFromHandle(handleValue); }

// The resources with names.

#define FROM_HANDLES(UNTYPED, INDEX, CHECK) \
    typealias Handle = DescriptorHandle<This>; \
    [__op("resource_as")] __implicit_conversion(1) __init(__DynamicResource res); \
    [require(ALL, descriptor_handle)] [ForceInline] __implicit_conversion(10) __init(DescriptorHandle<This> bindless) { this = getDescriptorFromHandle(bindless); } \
    [require(glsl_hlsl_spirv_wgsl, descriptor_handle)] [ForceInline] __implicit_conversion(10) __init(UNTYPED h) \
    { \
        CHECK \
        this = getDescriptorFromExplicitHeapIndex<This>(uint2(INDEX(h), 0)); \
    }

#define DESCRIPTOR(KIND, ACCESS) \
    static const DescriptorKind kind = DescriptorKind.KIND; \
    static const DescriptorAccess descriptorAccess = DescriptorAccess.ACCESS; \
    FROM_HANDLES(UntypedResourceHandle, __getUntypedResourceHandleIndex, )

#define STRUCTURED(TYPE, ACCESS) \
    extension<T, L : IBufferDataLayout> TYPE<T, L> : __IDynamicResourceCastable<__DynamicResourceKind.General> { DESCRIPTOR(StorageBuffer, ACCESS) }
STRUCTURED(StructuredBuffer, Read)
STRUCTURED(__UnsizedStructuredBuffer, Read)
STRUCTURED(RWStructuredBuffer, ReadWrite)
STRUCTURED(__UnsizedRWStructuredBuffer, ReadWrite)
STRUCTURED(AppendStructuredBuffer, ReadWrite)
STRUCTURED(ConsumeStructuredBuffer, ReadWrite)
STRUCTURED(RasterizerOrderedStructuredBuffer, RasterizerOrdered)

#define RAW(TYPE, ACCESS) \
    extension TYPE : __IDynamicResourceCastable<__DynamicResourceKind.General> { DESCRIPTOR(StorageBuffer, ACCESS) }
RAW(ByteAddressBuffer, Read)
RAW(__UnsizedByteAddressBuffer, Read)
RAW(RWByteAddressBuffer, ReadWrite)
RAW(__UnsizedRWByteAddressBuffer, ReadWrite)
RAW(RasterizerOrderedByteAddressBuffer, RasterizerOrdered)

extension<T, L : IBufferDataLayout> ConstantBuffer<T, L> : __IDynamicResourceCastable<__DynamicResourceKind.General> { DESCRIPTOR(ConstantBuffer, Read) }
extension<T> TextureBuffer<T> : __IDynamicResourceCastable<__DynamicResourceKind.General> { DESCRIPTOR(UniformTexelBuffer, Read) }
extension<T, let isMS : int> __SubpassImpl<T, isMS> : __IDynamicResourceCastable<__DynamicResourceKind.General> { DESCRIPTOR(Texture, Read) }

#define SAMPLER(TYPE) \
    extension TYPE : __IDynamicResourceCastable<__DynamicResourceKind.Sampler> \
    { \
        static const DescriptorKind kind = DescriptorKind.Sampler; \
        static const DescriptorAccess descriptorAccess = DescriptorAccess.Unknown; \
        FROM_HANDLES(UntypedSamplerHandle, __getUntypedSamplerHandleIndex, ) \
    }
SAMPLER(SamplerState)
SAMPLER(SamplerComparisonState)

// One number cannot name a texture and a sampler that are in different arrays.
#define TWO_NUMBERS(KIND) \
    __target_switch \
    { \
    case hlsl: \
    case spvDescriptorHeapEXT: \
        static_assert(KIND != DescriptorKind.CombinedTextureSampler, "a texture with its own sampler needs two numbers here, one in ResourceDescriptorHeap and one in SamplerDescriptorHeap"); \
        break; \
    case spirv: break; \
    default: break; \
    }

extension<T : ITexelElement, Shape : __ITextureShape, let isArray : int, let isMS : int, let sampleCount : int, let access : int, let isShadow : int, let isCombined : int, let format : int>
    _Texture<T, Shape, isArray, isMS, sampleCount, access, isShadow, isCombined, format> : __IDynamicResourceCastable<__DynamicResourceKind.General>
{
    static const DescriptorKind kind = Shape.flavor == __ShapeBuffer.flavor
        ? (access == 0 ? DescriptorKind.UniformTexelBuffer : DescriptorKind.StorageTexelBuffer)
        : (isCombined != 0 ? DescriptorKind.CombinedTextureSampler : DescriptorKind.Texture);
    static const DescriptorAccess descriptorAccess = (DescriptorAccess)access;
    FROM_HANDLES(UntypedResourceHandle, __getUntypedResourceHandleIndex, TWO_NUMBERS(This.kind))
}

#define NOT_ONE_NUMBER(MESSAGE, OTHERWISE) \
    __target_switch \
    { \
    case spvBindlessTextureNV: \
        if (__isBindlessTextureNVEncodable<T>()) \
            static_assert(false, MESSAGE); \
        break; \
    case spirv: OTHERWISE break; \
    default: OTHERWISE break; \
    }

extension<T : __IDynamicResourceCastable<__DynamicResourceKind.General>> DescriptorHandle<T>
{
    [require(glsl_hlsl_spirv_wgsl, descriptor_handle)] [ForceInline] __implicit_conversion(10) __init(UntypedResourceHandle h)
    {
        NOT_ONE_NUMBER("a number in ResourceDescriptorHeap is not a handle of this target; assign the element of the heap to a variable with the type of the resource", TWO_NUMBERS(T.kind))
        this = DescriptorHandle<T>(uint2(__getUntypedResourceHandleIndex(h), 0));
    }
}
extension<T : __IDynamicResourceCastable<__DynamicResourceKind.Sampler>> DescriptorHandle<T>
{
    [require(glsl_hlsl_spirv_wgsl, descriptor_handle)] [ForceInline] __implicit_conversion(10) __init(UntypedSamplerHandle h)
    {
        NOT_ONE_NUMBER("a number in SamplerDescriptorHeap is not a handle of this target; assign the element of the heap to a variable with the type of the sampler", )
        this = DescriptorHandle<T>(uint2(__getUntypedSamplerHandleIndex(h), 0));
    }
}
