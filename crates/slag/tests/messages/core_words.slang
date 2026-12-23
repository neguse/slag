// Words with which the core library of upstream gives a type a meaning for the compiler.

__intrinsic_type(5) struct Handle {}
__magic_type(HandleType) struct Resource {}
__builtin_type(3) struct Number {}

struct Maker : IDefaultInitializable
{
    __builtin_requirement(2) __init() {}
}
