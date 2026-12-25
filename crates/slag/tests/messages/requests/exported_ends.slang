// Direct3D knows only for a shader what it may do.

export void stops(float a)
{
    if (a < 0)
        discard;
}
