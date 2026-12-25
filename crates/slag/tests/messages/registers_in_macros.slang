// Registers that a macro writes. The place is the one of the word that is wrong.
#define REGISTER(r) : register(r)
#define IN_SPACE(r, s) : register(r, s)
#define JOINED(a, b) a##b
#define SLOT(n) : register(JOINED(t, n))
#define OFFSET(c) : packoffset(c)
#define WRONG : register(q1)

Texture2D a REGISTER(t0);
Texture2D b IN_SPACE(t1, space2);
Texture2D c SLOT(2);
cbuffer Frame REGISTER(b0)
{
    float4 time OFFSET(c1);
    float4 scale OFFSET(c);
}

Texture2D d REGISTER(u3);
Texture2D e REGISTER(t);
Texture2D f IN_SPACE(t4, spice1);
Texture2D g IN_SPACE(t5, space);
Texture2D h WRONG;
Texture2D i REGISTER(t99999999999);
