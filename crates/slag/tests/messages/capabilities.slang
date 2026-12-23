// What a declaration needs from the target against what it says.
[require(hlsl)]
int onlyHlsl() { return 1; }
[require(spirv)]
int onlySpirv() { return 2; }
int between() { return onlyHlsl(); }

int both() { return between() + onlySpirv(); }

[require(hlsl, sm_6_0)]
[require(spirv, spirv_1_3)]
public int forTwo() { return between(); }

[require(sm_6_6)]
int late() { return 3; }
[require(sm_6_0)]
public int early() { return late(); }

int choose()
{
    __target_switch
    {
    case spirv:
        return onlyHlsl();
    case hlsl:
        return late();
    }
}

void stop() { discard; }
[require(compute)]
public void compute() { stop(); }

interface IShape
{
    [require(hlsl)]
    int area();
}
struct Square : IShape
{
    [require(hlsl, sm_6_6)]
    int area() { return 1; }
}
struct Circle : IShape
{
    [require(spirv)]
    int area() { return 1; }
}

[require(hlsl)]
struct OfHlsl { int x; }
[require(spirv)]
extension OfHlsl
{
    int more() { return x; }
}

[require(spirv, nothing)]
void unknownName() {}
[require("hlsl")]
void text() {}
[require(_sm_6_0)]
void internalName() {}
[require()]
void empty() {}
[require(hlsl, spirv)]
void impossible() {}
[shader("raytracing")]
void manyStages() {}

[require(hlsl)]
interface IOnlyHlsl {}
[require(hlsl, sm_6_6)]
struct NeedsMore : IOnlyHlsl {}
[require(spirv)]
struct Elsewhere : IOnlyHlsl {}
[require(hlsl)]
[require(spirv)]
struct InMorePlaces : IOnlyHlsl {}

[require(spvGroupNonUniform)]
int group() { return 1; }
[require(spvRayQueryKHR)]
int query() { return 2; }
int mixed(bool b)
{
    __target_switch
    {
    case hlsl:
        return b ? onlyHlsl() : onlySpirv();
    case spirv:
        return group();
    case spirv_1_3:
        return query();
    }
}
[require(hlsl)]
int narrow()
{
    __target_switch
    {
    case hlsl: return 1;
    case spirv: return 2;
    }
}
[require(hlsl)]
[require(fragment)]
public void sampleAnywhere() { stop(); }
