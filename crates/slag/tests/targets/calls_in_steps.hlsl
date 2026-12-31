RWStructuredBuffer<int> numbers_0 : register(u0);

[shader("compute")]
[numthreads(1, 1, 1)]
void main()
{
    int i_0 = int(0);
    for(;;)
    {
        if(!(i_0 < 10L))
        {
            break;
        }
        numbers_0[5L] = int(uint(numbers_0[5L]) + uint(i_0));
        bool _S1 = i_0 == 3L;
        int _S2;
        for(;;)
        {
            if(_S1)
            {
                if(numbers_0[int(0)] == 5L)
                {
                    if(numbers_0[1L] == 6L)
                    {
                        _S2 = 1L;
                        break;
                    }
                    numbers_0[2L] = 1L;
                }
                else
                {
                    numbers_0[3L] = 2L;
                }
                numbers_0[4L] = i_0;
                _S2 = i_0;
                break;
            }
            else
            {
                _S2 = 4L;
                break;
            }
        }
        i_0 = i_0 + _S2;
    }
}
