@binding(0) @group(0) var<storage, read_write> numbers_0 : array<i32>;

@compute
@workgroup_size(1, 1, 1)
fn main(@builtin(global_invocation_id) SV_DispatchThreadID_0 : vec3<u32>)
{
    var _S2 : u32 = SV_DispatchThreadID_0.x;
    var never_0 : bool = ((_S2 * (_S2 + u32(1))) & u32(1)) != u32(0);
    var i_0 : i32 = i32(0);
    for(;;)
    {
        if(never_0 || !(i_0 < i32(10)))
        {
            break;
        }
        numbers_0[i32(5)] = numbers_0[i32(5)] + i_0;
        var _S3 : bool = i_0 == i32(3);
        var _S4 : i32;
        for(;;)
        {
            if(_S3)
            {
                if(numbers_0[i32(0)] == i32(5))
                {
                    if(numbers_0[i32(1)] == i32(6))
                    {
                        _S4 = i32(1);
                        break;
                    }
                    numbers_0[i32(2)] = i32(1);
                }
                else
                {
                    numbers_0[i32(3)] = i32(2);
                }
                numbers_0[i32(4)] = i_0;
                _S4 = i_0;
                break;
            }
            else
            {
                _S4 = i32(4);
                break;
            }
        }
        i_0 = i_0 + _S4;
    }
}
