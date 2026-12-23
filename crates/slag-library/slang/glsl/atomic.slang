// Atomic operations on memory, and the counters that older versions of GLSL had for it.

#define NEEDS [require(glsl_spirv, atomic_glsl)]

#define ATOMIC(T) \
    NEEDS [__op("atomic.add")] T atomicAdd(__ref T mem, T data); \
    NEEDS [__op("atomic.min")] T atomicMin(__ref T mem, T data); \
    NEEDS [__op("atomic.max")] T atomicMax(__ref T mem, T data); \
    NEEDS [__op("atomic.exchange")] T atomicExchange(__ref T mem, T data);
#define ATOMIC_BITS(T) \
    ATOMIC(T) \
    NEEDS [__op("atomic.and")] T atomicAnd(__ref T mem, T data); \
    NEEDS [__op("atomic.or")] T atomicOr(__ref T mem, T data); \
    NEEDS [__op("atomic.xor")] T atomicXor(__ref T mem, T data); \
    NEEDS [__op("atomic.compare_exchange")] T atomicCompSwap(__ref T mem, T compare, T data);

ATOMIC_BITS(uint)
ATOMIC_BITS(uint64_t)
ATOMIC_BITS(int)
ATOMIC_BITS(int64_t)
ATOMIC(float16_t)
ATOMIC(float)
ATOMIC(double)

// A variable of this type is an element of the buffer that the host binds at its place.
[__magic("counter")] struct atomic_uint { RWStructuredBuffer<uint> memory; uint index; }

#define COUNTER(NAME) \
    [ForceInline] NEEDS uint atomicCounter##NAME(atomic_uint c, uint data) { return atomic##NAME(c.memory[c.index], data); }

[ForceInline] NEEDS uint atomicCounterIncrement(atomic_uint c) { return atomicAdd(c.memory[c.index], 1); }
// This one alone gives the number that the counter has afterwards.
[ForceInline] NEEDS uint atomicCounterDecrement(atomic_uint c) { return atomicAdd(c.memory[c.index], ~0u) - 1; }
[ForceInline] NEEDS uint atomicCounter(atomic_uint c) { return c.memory[c.index]; }
[ForceInline] NEEDS uint atomicCounterSubtract(atomic_uint c, uint data) { return atomicAdd(c.memory[c.index], 0 - data); }
[ForceInline] NEEDS uint atomicCounterCompSwap(atomic_uint c, uint compare, uint data) { return atomicCompSwap(c.memory[c.index], compare, data); }
COUNTER(Add)
COUNTER(Min)
COUNTER(Max)
COUNTER(And)
COUNTER(Or)
COUNTER(Xor)
COUNTER(Exchange)
