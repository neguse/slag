// What a generic function needs counts at its first use only if it is declared before. For the rest upstream says nothing, so it is a warning here.
module capabilities_in_order;

[require(spirv)]
public bool first(bool b) { return anywhere<int>(b); }
[require(spirv)]
public bool second(bool b) { return anywhere<int>(b); }
[require(spirv)]
public bool twice(bool b) { return Box<int>.anywhere(b) || Box<int>.anywhere(!b); }

public int choose()
{
    __target_switch
    {
    case hlsl:
        return onlySpirv<int>();
    default:
        return 1;
    }
}

[require(spirv)]
public bool plain(bool b) { return after(b); }

internal bool anywhere<T>(bool b) { return WaveActiveAllTrue(b); }
internal struct Box<T>
{
    internal static bool anywhere(bool b) { return WaveActiveAllTrue(b); }
}
[require(spirv)]
internal int onlySpirv<T>() { return 2; }
internal bool after(bool b) { return WaveActiveAllTrue(b); }
