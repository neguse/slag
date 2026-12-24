#include <metal_stdlib>
#include <metal_math>
#include <metal_texture>
using namespace metal;

struct SLANG_ParameterGroup_Params_0
{
    void device* first_0;
    uint device* second_0;
    void device* last_0;
    uint choice_0;
};

void device* pick_0(void device* a_0, void device* b_0, bool is_first_0)
{
    void device* _S1;
    if(is_first_0)
    {
        _S1 = a_0;
    }
    else
    {
        _S1 = b_0;
    }
    return _S1;
}

[[kernel]] void compute_main(SLANG_ParameterGroup_Params_0 constant* Params_0 [[buffer(0)]], float device* result_0 [[buffer(1)]])
{
    void device* all_0 = ((void device*)Params_0->second_0);
    result_0[int(0)] = *((float device*)pick_0(Params_0->first_0, all_0, Params_0->choice_0 == 0U));
    result_0[int(1)] = float4((*((array<packed_float4, int(4)> device*)all_0))[int(1)]).y;
    result_0[int(2)] = *(((float device*)Params_0->last_0) + Params_0->choice_0);
}
