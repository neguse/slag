struct Meshlet_0
{
    float4 color_0;
    uint first_0;
};

groupshared Meshlet_0 meshlet_0;

export
void starts(uint n_0, float4 color_1)
{
    meshlet_0.color_0 = color_1;
    meshlet_0.first_0 = n_0 * 3U;
    DispatchMesh(n_0, 1U, 1U, meshlet_0);
}

export
void starts_red(uint n_1)
{
    Meshlet_0 red_0 = { float4(1.0f, 0.0f, 0.0f, 1.0f), n_1 };
    meshlet_0 = red_0;
    DispatchMesh(n_1, 2U, 1U, meshlet_0);
}
