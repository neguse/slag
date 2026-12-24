// Words with which the core library of upstream gives a type a meaning for the compiler.

__intrinsic_type(5) struct Handle {}
__magic_type(HandleType) struct Resource {}
__builtin_type(3) struct Number {}

struct Maker : IDefaultInitializable
{
    __builtin_requirement(2) __init() {}
}

// Upstream's module for ray tracing says with some of these words what its types are, so every module may, if they fit what they stand before.
__magic_type(MissShaderType) interface IMissed {}
__magic_type(TraceProgramDescriptorType) struct Programs {}
__intrinsic_type(RaytracingAccelerationStructure) struct Scene {}
__magic_type(MissShaderType) struct Missed {}
__magic_type(TraceProgramDescriptorType) interface IPrograms {}

// The declarations that the compiler looks for have names of their own.
[KnownBuiltin("IDifferentiable")] interface ISmooth {}
[KnownBuiltin("GeometryStreamAppen")] void append() {}
[KnownBuiltin("COUNT")] void count() {}
[KnownBuiltin(3)] void third() {}
[KnownBuiltin(1 + 2)] void computed() {}
[KnownBuiltin(17 + 1)] struct TooLate {}
[KnownBuiltin(missing)] void unknown() {}
