// The values that the hardware exchanges with stages. Semantics name them, in small letters here.
//
// `get` is for what a stage reads and `set` for what it gives. The compiler compares their stages and types with the signatures of entry points.
// A semantic without any of them fits everywhere.

#define IN_GROUPS [require(compute)] [require(mesh)] [require(amplification)] [require(node)]
#define BEFORE_PIXELS [require(vertex)] [require(geometry)] [require(hull)] [require(domain)] [require(mesh)]
#define EVERYWHERE [require(vertex)] [require(hull)] [require(domain)] [require(geometry)] [require(fragment)] [require(compute)] [require(mesh)] [require(amplification)]

semantic sv_position
{
    [require(fragment)] [require(geometry)] get : float4;
    [require(fragment)] [require(geometry)] get : float3;
    [require(fragment)] [require(geometry)] get : float2;
    BEFORE_PIXELS set : float4;
    BEFORE_PIXELS set : float3;
    BEFORE_PIXELS set : float2;
}
semantic sv_depth { [require(fragment)] set : float; }
semantic sv_depthgreaterequal { [require(fragment)] set : float; }
semantic sv_depthlessequal { [require(fragment)] set : float; }
semantic sv_clipdistance
{
    [require(fragment)] get : float;
    [require(fragment)] get : float[];
    BEFORE_PIXELS set : float;
    BEFORE_PIXELS set : float[];
}
semantic sv_culldistance
{
    [require(fragment)] get : float;
    [require(fragment)] get : float[];
    BEFORE_PIXELS set : float;
    BEFORE_PIXELS set : float[];
}
semantic sv_target {}
semantic sv_stencilref { [require(fragment)] set : uint; }
semantic sv_coverage
{
    [require(fragment)] get : uint;
    [require(fragment)] set : uint;
}
semantic sv_innercoverage { [require(fragment)] get : uint; }
semantic sv_dispatchthreadid
{
    IN_GROUPS get : uint;
    IN_GROUPS get : uint2;
    IN_GROUPS get : uint3;
}
semantic sv_groupid
{
    IN_GROUPS get : uint;
    IN_GROUPS get : uint2;
    IN_GROUPS get : uint3;
}
semantic sv_groupindex { IN_GROUPS get : uint; }
semantic sv_groupthreadid
{
    IN_GROUPS get : uint;
    IN_GROUPS get : uint2;
    IN_GROUPS get : uint3;
}
semantic sv_vertexid { [require(vertex)] get : uint; }
semantic sv_instanceid
{
    [require(vertex)] get : uint;
    [require(vertex)] set : uint;
    [require(fragment)] get : uint;
}
semantic sv_isfrontface
{
    [require(fragment)] get : bool;
    [require(geometry)] set : bool;
}
semantic sv_sampleindex { [require(fragment)] get : uint; }
semantic sv_pointcoord { [require(fragment)] get : float2; }
semantic sv_primitiveid
{
    [require(fragment)] [require(geometry)] [require(hull)] [require(domain)] get : uint;
    [require(geometry)] [require(mesh)] set : uint;
}
semantic sv_viewportarrayindex
{
    [require(fragment)] get : uint;
    BEFORE_PIXELS set : uint;
}
semantic sv_rendertargetarrayindex
{
    [require(fragment)] get : uint;
    BEFORE_PIXELS set : uint;
}
semantic sv_domainlocation
{
    [require(domain)] get : float2;
    [require(domain)] get : float3;
}
semantic sv_outputcontrolpointid { [require(hull)] get : uint; }
semantic sv_tessfactor
{
    [require(hull)] set : float;
    [require(hull)] set : float[];
    [require(domain)] get : float;
    [require(domain)] get : float[];
}
semantic sv_insidetessfactor
{
    [require(hull)] set : float;
    [require(hull)] set : float[];
    [require(domain)] get : float;
    [require(domain)] get : float[];
}
semantic sv_gsinstanceid { [require(geometry)] get : uint; }
semantic sv_pointsize { [require(vertex)] [require(geometry)] [require(mesh)] set : float; }
semantic sv_drawindex { [require(vertex)] [require(mesh)] [require(amplification)] get : uint; }
semantic sv_deviceindex { EVERYWHERE get : uint; }
semantic sv_viewid { [require(vertex)] [require(hull)] [require(domain)] [require(geometry)] [require(mesh)] [require(fragment)] get : uint; }
semantic sv_wavelanecount { EVERYWHERE get : uint; }
semantic sv_wavelaneindex { EVERYWHERE get : uint; }
semantic sv_waveindex { [require(compute)] get : uint; }
semantic sv_barycentrics { [require(fragment, fragmentshaderbarycentric)] get : float3; }
semantic sv_startvertexlocation { [require(vertex)] get : uint; }
semantic sv_startinstancelocation { [require(vertex)] get : uint; }
semantic sv_raypayload {}
semantic sv_intersectionattributes {}
semantic sv_cullprimitive { [require(mesh)] set : bool; }
semantic sv_fragsize { [require(fragment)] get : int2; }
semantic sv_fraginvocationcount { [require(fragment)] get : int; }
semantic sv_shadingrate
{
    [require(fragment)] get : uint;
    [require(vertex)] [require(geometry)] [require(mesh)] set : uint;
}
semantic sv_vulkanvertexid { [require(vertex)] get : uint; }
semantic sv_vulkaninstanceid { [require(vertex)] get : uint; }
semantic sv_vulkansampleposition { [require(fragment)] get : float2; }
