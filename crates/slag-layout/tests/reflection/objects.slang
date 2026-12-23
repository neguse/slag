// Values of interfaces. The host can choose their types, but not those in structured buffers.
interface IShape { float area(); }
[anyValueSize(32)] interface IBig { int get(); }

struct Scene
{
    float4 light;
    IShape shape;
    IBig big;
    IShape more[2];
    Texture2D image;
}

struct Own { float4 light; IShape shape; }

uniform Scene scene;
ConstantBuffer<IShape> one;
ConstantBuffer<Scene> all;
ParameterBlock<Scene> block;
StructuredBuffer<IBig> list;

[shader("compute")]
[numthreads(4, 2, 1)]
void main(uniform Own own, uniform IShape last) {}
