// Cooperative vectors that are moved from and to the memory that a group shares.

groupshared float list[12];
groupshared int whole[5];

void show<let N : int>(NativeString name, CoopVec<float, N> v)
{
    printf("%s:", name);
    for (int i = 0; i < N; i++)
        printf(" %g", v[i]);
    printf("\n");
}

void main()
{
    for (int i = 0; i < 12; i++)
        list[i] = i;
    show("from the start", CoopVec<float, 3>.load(list));
    show("from byte 16", CoopVec<float, 6>.load(list, 16));
    show("by a function", coopVecLoadGroupshared<4, float>(list, 32));

    let v = CoopVec<float, 4>(-1.0, -2.0, -3.0, -4.0);
    v.store(list);
    (v * 2.0).store(list, 32);
    show("the whole list", coopVecLoadGroupshared<12, float>(list));

    CoopVec<int, 4>(coopVecLoadGroupshared<4, float>(list, 16)).store(whole);
    printf("whole: %d %d %d %d\n", whole[0], whole[1], whole[2], whole[3]);
}
