struct List_0
{
    int numbers_0[5000L];
    int count_0;
};

static List_0 changed_0 = { (int[5000L])0, 7L };

static const List_0 lists_0[2L] = { { (int[5000L])0, 8L }, { (int[5000L])0, 9L } };

RWStructuredBuffer<int> result_0 : register(u0);

[shader("compute")]
[numthreads(1, 1, 1)]
void main(uint3 id_0 : SV_DispatchThreadID)
{
    changed_0.numbers_0[id_0.x] = 1L;
    result_0[int(0)] = int(uint(changed_0.numbers_0[id_0.y]) + uint(changed_0.count_0));
    uint _S1 = id_0.x;
    int list_0[5000L] = lists_0[_S1].numbers_0;
    int list_1 = lists_0[_S1].count_0;
    list_0[id_0.x] = 1L;
    result_0[1L] = int(uint(list_0[id_0.y]) + uint(list_1));
    int list_2[5000L] = (int[5000L])0;
    list_2[id_0.x] = 1L;
    result_0[2L] = int(uint(list_2[id_0.y]) + 10U);
}
