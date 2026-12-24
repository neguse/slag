// Registers of a class that a type does not use.

struct Light { float3 color; Texture2D shadow; }

Texture2D image : register(u0);
RWTexture2D<float4> canvas : register(t1);
SamplerState filter : register(t2);
ConstantBuffer<float4> tint : register(u3);
Texture2D images[4] : register(s4);
Sampler2D both : register(u5);
float scale : register(t6);
Texture2D second : register(space1);
Texture2D far : register(x7);

cbuffer Frame : register(t8) { float time; }
tbuffer Table : register(b9) { float value; }

void draw(Texture2D t : register(u10)) { }

// These fit.
Sampler2D split : register(t11) : register(s11);
Texture2D third : register(t12, space1);
