// What the hardware tells a shader and gets from it.

out float4 gl_Position : SV_Position;
out float gl_PointSize : SV_PointSize;
in float2 gl_PointCoord : SV_PointCoord;
in vec4 gl_FragCoord : SV_Position;
out float gl_FragDepth : SV_Depth;
out int gl_FragStencilRef : SV_StencilRef;
in uvec3 gl_GlobalInvocationID : SV_DispatchThreadID;
in uvec3 gl_WorkGroupID : SV_GroupID;
in uint gl_LocalInvocationIndex : SV_GroupIndex;
in uvec3 gl_LocalInvocationID : SV_GroupThreadID;
in int gl_InvocationID : SV_GSInstanceID;
in bool gl_FrontFacing : SV_IsFrontFace;
in int gl_SampleID : SV_SampleIndex;
in int gl_ViewIndex : SV_ViewID;
in int gl_BaseVertex : SV_StartVertexLocation;
in int gl_BaseInstance : SV_StartInstanceLocation;
in int gl_DrawID : SV_DrawIndex;
in int gl_FragInvocationCountEXT : SV_FragInvocationCount;
in int2 gl_FragSizeEXT : SV_FragSize;
in float2 gl_SamplePosition : SV_VulkanSamplePosition;

in int __layer : SV_RenderTargetArrayIndex;
in int __viewport : SV_ViewportArrayIndex;
out int __layerToDrawOn : SV_RenderTargetArrayIndex;
out int __viewportToDrawIn : SV_ViewportArrayIndex;
in int __deviceIndex : SV_DeviceIndex;
in int __instance : SV_InstanceID;
in int __vertex : SV_VertexID;
in int __instanceFromBase : SV_VulkanInstanceID;
in int __vertexFromBase : SV_VulkanVertexID;

// A fragment shader gets what the stages before it choose for a primitive.
#define CHOSEN(NAME, GIVEN, TAKEN) \
    property int NAME \
    { \
        get \
        { \
            __stage_switch \
            { \
            case fragment: return GIVEN; \
            default: return TAKEN; \
            } \
        } \
        set { TAKEN = newValue; } \
    }

CHOSEN(gl_Layer, __layer, __layerToDrawOn)
CHOSEN(gl_ViewportIndex, __viewport, __viewportToDrawIn)

property int gl_DeviceIndex
{
    [require(glsl_spirv, GL_EXT_device_group)] get { return __deviceIndex; }
}
property uint3 gl_NumWorkGroups
{
    [require(glsl_spirv, GLSL_430_SPIRV_1_0_compute)] [require(glsl_metal_spirv, meshshading)] [require(metal, compute)] [require(wgsl, compute)] get { return WorkgroupCount(); }
}
property uint3 gl_WorkGroupSize
{
    [require(compute)] [require(meshshading)] get { return uint3(WorkgroupSize()); }
}

// These count from the first vertex or instance of the call where the target has such a number.
#define COUNTED(NAME, FROM_BASE, PLAIN) \
    property int NAME \
    { \
        [require(vertex)] get \
        { \
            __target_switch \
            { \
            case glsl: \
            case spirv: \
            case metal: \
            case wgsl: return FROM_BASE; \
            default: return PLAIN; \
            } \
        } \
    }

COUNTED(gl_InstanceIndex, __instanceFromBase, __instance)
COUNTED(gl_VertexIndex, __vertexFromBase, __vertex)

// The sides of a cube, as the third component of a place in an image.
static const int GL_TEXTURE_CUBE_MAP_POSITIVE_X = 0;
static const int GL_TEXTURE_CUBE_MAP_NEGATIVE_X = 1;
static const int GL_TEXTURE_CUBE_MAP_POSITIVE_Y = 2;
static const int GL_TEXTURE_CUBE_MAP_NEGATIVE_Y = 3;
static const int GL_TEXTURE_CUBE_MAP_POSITIVE_Z = 4;
static const int GL_TEXTURE_CUBE_MAP_NEGATIVE_Z = 5;
