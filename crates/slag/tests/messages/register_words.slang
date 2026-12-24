// How registers are written, which is wrong for every target alike.
Texture2D a : register(t);
Texture2D b : register(t1, s1);
Texture2D c : register(t2, space);
Texture2D d : register(t3x);
Texture2D e : register(t99999999999);
Texture2D f : register(t4, space99999999999);
struct Scene { Texture2D t; float4 color; }
ParameterBlock<Scene> scene : register(space1, space2);
float4 tint : register(c3);

// The host sets no variable of a function, and nothing has to say where a field of a struct is.
struct Light { float4 color : register(c0); }
float4 shade(Light light)
{
    float4 sum : register(c1) = light.color;
    int count : COUNT = 1;
    static float4 last : packoffset(c0);
    return sum * count;
}

[allow("overlapping-bindings")] Texture2D g : register(t5);
[allow("parameterBindingsOverlap")] Texture2D h : register(t5);
[allow("unused-variable")] Texture2D i : register(t6);
[allow(39001)] Texture2D j : register(t7);
