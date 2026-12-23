RaytracingAccelerationStructure scene_0 : register(t0);

RWTexture2D<float4> image_0 : register(u0);

struct Sphere_0
{
    float3 center_0;
    float radius_0;
};

StructuredBuffer<Sphere_0> spheres_0 : register(t1);

struct Sphere_1
{
    float3 center_1;
    float radius_1;
};

cbuffer record_0 : register(b0)
{
    Sphere_1 record_0;
}

struct EntryPointParams_0
{
    float3 eye_0;
};

cbuffer entryPointParams_0 : register(b1)
{
    EntryPointParams_0 entryPointParams_0;
}

struct Payload_0
{
    float4 color_0;
    uint depth_1;
};

struct Hit_0
{
    float3 normal_0;
};

struct Light_0
{
    float3 at_2;
    float3 color_1;
};

struct BuiltInTriangleIntersectionAttributes_0
{
    float2 barycentrics_0;
};

float4 follow_0(float3 from_0, float3 to_0, uint depth_0)
{
    float3 _S1 = normalize(to_0 - from_0);
    Payload_0 p_0 = { (float4)0.0f, depth_0 };
    RayDesc _S2 = { from_0, 0.0099999997764825821f, _S1, 1000.0f };
    TraceRay(scene_0, 16U, 255U, 0U, 1U, 0U, _S2, p_0);
    return p_0.color_0;
}

float3x3 _cut_0(float3x4 value_0)
{
    float3x3 result_0;
    int r_0 = int(0);
    [unroll]
    for(;;)
    {
        if(!(r_0 < 3L))
        {
            break;
        }
        int c_0 = int(0);
        [unroll]
        for(;;)
        {
            if(!(c_0 < 3L))
            {
                break;
            }
            result_0[r_0][c_0] = value_0[r_0][c_0];
            c_0 = c_0 + 1L;
        }
        r_0 = r_0 + 1L;
    }
    return result_0;
}

float3x3 x24init_0(float3x4 value_1)
{
    return _cut_0(value_1);
}

[shader("raygeneration")]
void start()
{
    uint2 at_0 = DispatchRaysIndex().xy;
    float4 _S3 = follow_0(entryPointParams_0.eye_0, float3(float2(at_0) / float2(DispatchRaysDimensions().xy), 1.0f), 0U);
    image_0[at_0] = _S3;
}

[shader("miss")]
void sky(inout Payload_0 p_1)
{
    p_1.color_0 = float4(WorldRayDirection(), RayTMin());
}

[shader("closesthit")]
void shade(inout Payload_0 p_2, Hit_0 hit_0)
{
    float3 at_1 = WorldRayOrigin() + WorldRayDirection() * RayTCurrent();
    float3 normal_1 = mul(x24init_0(transpose(ObjectToWorld4x3())), hit_0.normal_0);
    Light_0 light_0 = { at_1, (float3)0.0f };
    CallShader(InstanceID(), light_0);
    p_2.color_0.xyz = light_0.color_1 * dot(normal_1, normalize(light_0.at_2 - at_1));
    if(p_2.depth_1 < 3U)
    {
        float4 _S4 = p_2.color_0;
        float4 _S5 = follow_0(at_1, reflect(WorldRayDirection(), normal_1), p_2.depth_1 + 1U);
        p_2.color_0 = _S4 + _S5;
    }
}

[shader("anyhit")]
void filter(inout Payload_0 p_3, BuiltInTriangleIntersectionAttributes_0 at_3)
{
    p_3.depth_1 = p_3.depth_1 + 1U;
    if(at_3.barycentrics_0.x < 0.10000000149011612f)
    {
        IgnoreHit();
    }
    if(HitKind() == 255U || (RayFlags() & 1U) != 0U)
    {
        AcceptHitAndEndSearch();
    }
    p_3.color_0.w = float(InstanceIndex() + GeometryIndex());
}

[shader("intersection")]
void intersect()
{
    uint _S6 = PrimitiveIndex();
    float3 away_0 = ObjectRayOrigin() - spheres_0[_S6].center_0;
    float b_0 = dot(away_0, ObjectRayDirection());
    float root_0 = b_0 * b_0 - dot(away_0, away_0) + spheres_0[_S6].radius_0 * record_0.radius_1;
    if(root_0 < 0.0f)
    {
        return;
    }
    float near_0 = -b_0 - sqrt(root_0);
    Hit_0 _S7 = { away_0 + near_0 * ObjectRayDirection() };
    bool _S8 = ReportHit(near_0, 1U, _S7);
    if(!_S8)
    {
        Hit_0 _S9 = { -away_0 * RayTCurrent() };
        ReportHit(near_0 + 2.0f * sqrt(root_0), 2U, _S9);
    }
}

[shader("callable")]
void lamp(inout Light_0 light_1)
{
    light_1.color_1 = record_0.center_1 / dot(light_1.at_2, light_1.at_2);
}
