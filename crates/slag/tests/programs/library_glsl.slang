// The module with the names of GLSL: types, functions of numbers and packing.
import glsl;

void show(NativeString what, vec4 v)
{
    printf("%s: %.4f %.4f %.4f %.4f\n", what, v.x, v.y, v.z, v.w);
}

void show(NativeString what, ivec4 v)
{
    printf("%s: %d %d %d %d\n", what, v.x, v.y, v.z, v.w);
}

void show(NativeString what, uvec4 v)
{
    printf("%s: %u %u %u %u\n", what, v.x, v.y, v.z, v.w);
}

void main()
{
    vec4 a = vec4(1.5, -2.25, 3.0, -0.5);
    vec4 b = vec4(2.0, 1.5, -2.0, 0.75);

    // The remainder has the sign of the second operand.
    show("mod", mod(a, b));
    show("mod by one number", mod(a, 2.0));
    show("mix", mix(a, b, 0.25));
    show("mix by choice", mix(a, b, lessThan(a, b)));
    show("clamp", clamp(a, -1.0, 1.0));
    show("min and max", vec4(min(a.xy, 0.0), max(a.xy, 0.0)));
    show("atan", atan(a, b));
    show("inversesqrt", inversesqrt(vec4(1.0, 4.0, 16.0, 0.25)));
    printf("faceforward: %.2f\n", faceforward(2.0, 1.0, 3.0));

    // A longer vector makes a shorter one.
    vec2 cut = vec2(a);
    vec3 less = vec3(b);
    show("cut", vec4(cut, less.z, 0.0));

    // Comparisons for each component.
    bvec4 greater = greaterThanEqual(a, b);
    printf("greater: %d %d %d %d\n", int(greater.x), int(greater.y), int(greater.z), int(greater.w));
    bvec4 lesser = not(greater);
    printf("lesser: %d %d %d %d\n", int(lesser.x), int(lesser.y), int(lesser.z), int(lesser.w));

    // Each element is a row in Slang and a column in GLSL.
    mat2x3 m = outerProduct(vec3(1.0, 2.0, 3.0), vec2(10.0, 100.0));
    show("outer product, 0", vec4(m[0], 0.0));
    show("outer product, 1", vec4(m[1], 0.0));
    m = matrixCompMult(m, m);
    show("squares", vec4(m[1], 0.0));

    // The bits of numbers.
    show("bits as integers", floatBitsToInt(a));
    show("integers as bits", uintBitsToFloat(uvec4(0x3F800000, 0x40000000, 0xBF000000, 0)));
    show("reversed", bitfieldReverse(uvec4(1, 2, 0xF0, 0x80000000)));
    show("count", bitCount(ivec4(-1, 0, 7, 0x100)));
    show("lowest", findLSB(uvec4(8, 1, 0, 0x80000000)));
    show("highest", findMSB(ivec4(8, -1, 0, -9)));

    uvec2 borrow;
    uvec2 difference = usubBorrow(uvec2(1, 5), uvec2(2, 3), borrow);
    show("difference and borrow", uvec4(difference, borrow));
    uint high, low;
    umulExtended(0xFFFFFFFF, 0x10, high, low);
    int upper, lower;
    imulExtended(-2, 3, upper, lower);
    printf("products: %u %u %d %d\n", high, low, upper, lower);

    show("unorm4x8", unpackUnorm4x8(0x00FF8033));
    show("snorm4x8", unpackSnorm4x8(0x7F81C000));
    show("half and unorm2x16", vec4(unpackHalf2x16(0x3C00C000), unpackUnorm2x16(0xFFFF0000)));
    uvec2 parts = unpackDouble2x32(packDouble2x32(uvec2(5, 7)));
    printf("double: %u %u\n", parts.x, parts.y);

    float list[3];
    printf("length: %d\n", list.length());
}
