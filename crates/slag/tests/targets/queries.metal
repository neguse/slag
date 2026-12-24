#include <metal_stdlib>
#include <metal_math>
#include <metal_texture>
using namespace metal;

struct RayDesc_0
{
    float3 Origin_0;
    float TMin_0;
    float3 Direction_0;
    float TMax_0;
};

struct Scene_0
{
    raytracing::instance_acceleration_structure geometry_0;
    float reach_1;
};

raytracing::intersection_params rayParameters_0(uint flags)
{
    raytracing::intersection_params p;
    if((flags & 1U) != 0U)
        p.force_opacity(raytracing::forced_opacity::opaque);
    if((flags & 2U) != 0U)
        p.force_opacity(raytracing::forced_opacity::non_opaque);
    if((flags & 4U) != 0U)
        p.accept_any_intersection(true);
    if((flags & 16U) != 0U)
        p.set_triangle_cull_mode(raytracing::triangle_cull_mode::back);
    if((flags & 32U) != 0U)
        p.set_triangle_cull_mode(raytracing::triangle_cull_mode::front);
    if((flags & 64U) != 0U)
        p.set_opacity_cull_mode(raytracing::opacity_cull_mode::opaque);
    if((flags & 128U) != 0U)
        p.set_opacity_cull_mode(raytracing::opacity_cull_mode::non_opaque);
    if((flags & 256U) != 0U)
        p.set_geometry_cull_mode(raytracing::geometry_cull_mode::triangle);
    if((flags & 512U) != 0U)
        p.set_geometry_cull_mode(raytracing::geometry_cull_mode::bounding_box);
    return p;
}

uint rayFlags_0(raytracing::intersection_params p)
{
    uint flags = 0U;
    if(p.get_forced_opacity() == raytracing::forced_opacity::opaque)
        flags |= 1U;
    if(p.get_forced_opacity() == raytracing::forced_opacity::non_opaque)
        flags |= 2U;
    if(p.should_accept_any_intersection())
        flags |= 4U;
    if(p.get_triangle_cull_mode() == raytracing::triangle_cull_mode::back)
        flags |= 16U;
    if(p.get_triangle_cull_mode() == raytracing::triangle_cull_mode::front)
        flags |= 32U;
    if(p.get_opacity_cull_mode() == raytracing::opacity_cull_mode::opaque)
        flags |= 64U;
    if(p.get_opacity_cull_mode() == raytracing::opacity_cull_mode::non_opaque)
        flags |= 128U;
    if(p.get_geometry_cull_mode() == raytracing::geometry_cull_mode::triangle)
        flags |= 256U;
    if(p.get_geometry_cull_mode() == raytracing::geometry_cull_mode::bounding_box)
        flags |= 512U;
    return flags;
}

template<int N> using queries_1 = raytracing::intersection_query<raytracing::triangle_data, raytracing::instancing>[N];

struct pixelInput_0
{
    float3 place_2 [[user(PLACE)]];
};

struct pixelOutput_0
{
    float4 output_0 [[color(0)]];
};

RayDesc_0 ray_to_0(float3 place_0, float reach_0)
{
    return RayDesc_0{ float3(0.0f), 0.0099999997764825821f, normalize(place_0), reach_0 };
}

bool is_hidden_0(float3 place_1, Scene_0 constant* far_0)
{
    raytracing::intersection_query<raytracing::triangle_data, raytracing::instancing> search_0;
    RayDesc_0 ray_0 = ray_to_0(place_1, far_0->reach_1);
    search_0.reset(raytracing::ray(ray_0.Origin_0, ray_0.Direction_0, ray_0.TMin_0, ray_0.TMax_0), far_0->geometry_0, 15U, rayParameters_0(516U));
    uint search_1 = 0U;
    for(;;)
    {
        bool _S1 = search_0.next();
        if(!_S1)
        {
            break;
        }
        search_1 = search_1 + 1U;
    }
    return (uint(search_0.get_committed_intersection_type()) != 0U) && (search_1 < 10U);
}

[[kernel]] void nearest(uint3 id_0 [[thread_position_in_grid]], raytracing::instance_acceleration_structure scene_0 [[buffer(0)]], packed_float4 device* results_0 [[buffer(2)]])
{
    raytracing::intersection_query<raytracing::triangle_data, raytracing::instancing> query_0;
    RayDesc_0 ray_1 = ray_to_0(float3(id_0), 100.0f);
    query_0.reset(raytracing::ray(ray_1.Origin_0, ray_1.Direction_0, ray_1.TMin_0, ray_1.TMax_0), scene_0, 255U, rayParameters_0(16U));
    for(;;)
    {
        bool _S3 = query_0.next();
        if(!_S3)
        {
            break;
        }
        if((uint(query_0.get_candidate_intersection_type()) - 1U) == 0U)
        {
            if((query_0.get_candidate_triangle_distance() > 1.0f) && (query_0.get_candidate_triangle_barycentric_coord().x < 0.5f))
            {
                query_0.commit_triangle_intersection();
            }
        }
        else
        {
            if(query_0.get_candidate_ray_direction().y > 0.0f)
            {
                query_0.commit_bounding_box_intersection(length(query_0.get_candidate_ray_origin()));
            }
            else
            {
                if(query_0.get_candidate_primitive_id() == 7U)
                {
                    query_0.abort();
                }
            }
        }
    }
    uint _S4 = id_0.x;
    float4 _S5;
    if(uint(query_0.get_committed_intersection_type()) == 1U)
    {
        float _S6 = float(rayFlags_0(query_0.get_intersection_params()));
        float3 _S7 = float4(query_0.get_committed_distance(), query_0.get_committed_triangle_barycentric_coord(), _S6).xyz + query_0.get_committed_object_to_world_transform() * float4(query_0.get_committed_ray_origin(), 1.0f) + float4(query_0.get_world_space_ray_direction(), query_0.get_ray_min_distance()) * transpose(query_0.get_committed_world_to_object_transform());
        float4 text_0 = float4(_S7, _S6 + float(query_0.get_committed_instance_id() + query_0.get_committed_user_instance_id() * 2U) + float(query_0.get_committed_primitive_id() + query_0.get_committed_geometry_id() * 2U));
        float4 _S8;
        if(query_0.is_committed_triangle_front_facing())
        {
            _S8 = text_0;
        }
        else
        {
            _S8 = -text_0;
        }
        _S5 = _S8;
    }
    else
    {
        _S5 = float4(0.0f);
    }
    results_0[_S4] = _S5;
}

[[kernel]] void several(uint3 id_1 [[thread_position_in_grid]], raytracing::instance_acceleration_structure scene_0 [[buffer(0)]], packed_float4 device* results_0 [[buffer(2)]])
{
    raytracing::intersection_query<raytracing::triangle_data, raytracing::instancing> shared_0;
    queries_1<3> queries_0;
    int i_0 = int(0);
    for(;;)
    {
        if(!(i_0 < int(3)))
        {
            break;
        }
        RayDesc_0 ray_2 = ray_to_0(float3(id_1 + uint3(uint(i_0))), 10.0f);
        queries_0[i_0].reset(raytracing::ray(ray_2.Origin_0, ray_2.Direction_0, ray_2.TMin_0, ray_2.TMax_0), scene_0, 255U, rayParameters_0(1U));
        queries_0[i_0].next();
        i_0 = i_0 + int(1);
    }
    RayDesc_0 ray_3 = ray_to_0(float3(id_1), 10.0f);
    shared_0.reset(raytracing::ray(ray_3.Origin_0, ray_3.Direction_0, ray_3.TMin_0, ray_3.TMax_0), scene_0, 255U, rayParameters_0(0U));
    shared_0.next();
    uint _S10 = id_1.x;
    uint _S11 = id_1.x % 3U;
    float _S12 = float(rayFlags_0(queries_0[_S11].get_intersection_params()));
    float3 _S13 = float4(queries_0[_S11].get_committed_distance(), queries_0[_S11].get_committed_triangle_barycentric_coord(), _S12).xyz + queries_0[_S11].get_committed_object_to_world_transform() * float4(queries_0[_S11].get_committed_ray_origin(), 1.0f) + float4(queries_0[_S11].get_world_space_ray_direction(), queries_0[_S11].get_ray_min_distance()) * transpose(queries_0[_S11].get_committed_world_to_object_transform());
    float4 text_1 = float4(_S13, _S12 + float(queries_0[_S11].get_committed_instance_id() + queries_0[_S11].get_committed_user_instance_id() * 2U) + float(queries_0[_S11].get_committed_primitive_id() + queries_0[_S11].get_committed_geometry_id() * 2U));
    float4 _S14;
    if(queries_0[_S11].is_committed_triangle_front_facing())
    {
        _S14 = text_1;
    }
    else
    {
        _S14 = -text_1;
    }
    float _S15 = float(rayFlags_0(shared_0.get_intersection_params()));
    float3 _S16 = float4(shared_0.get_committed_distance(), shared_0.get_committed_triangle_barycentric_coord(), _S15).xyz + shared_0.get_committed_object_to_world_transform() * float4(shared_0.get_committed_ray_origin(), 1.0f) + float4(shared_0.get_world_space_ray_direction(), shared_0.get_ray_min_distance()) * transpose(shared_0.get_committed_world_to_object_transform());
    float4 text_2 = float4(_S16, _S15 + float(shared_0.get_committed_instance_id() + shared_0.get_committed_user_instance_id() * 2U) + float(shared_0.get_committed_primitive_id() + shared_0.get_committed_geometry_id() * 2U));
    float4 _S17;
    if(shared_0.is_committed_triangle_front_facing())
    {
        _S17 = text_2;
    }
    else
    {
        _S17 = -text_2;
    }
    results_0[_S10] = _S14 + _S17;
}

[[fragment]] pixelOutput_0 shade(pixelInput_0 _S18 [[stage_in]], Scene_0 constant* far_0 [[buffer(1)]])
{
    bool _S19 = is_hidden_0(_S18.place_2, far_0);
    return pixelOutput_0{ float4(_S19 ? 0.20000000298023224f : 1.0f) };
}
