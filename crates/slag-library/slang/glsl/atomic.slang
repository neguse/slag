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

struct atomic_uint {}

#define COUNTER(NAME) \
    NEEDS uint atomicCounter##NAME(atomic_uint c, uint data);

NEEDS uint atomicCounterIncrement(atomic_uint c);
NEEDS uint atomicCounterDecrement(atomic_uint c);
NEEDS uint atomicCounter(atomic_uint c);
COUNTER(Add)
COUNTER(Subtract)
COUNTER(Min)
COUNTER(Max)
COUNTER(And)
COUNTER(Or)
COUNTER(Xor)
COUNTER(Exchange)
NEEDS uint atomicCounterCompSwap(atomic_uint c, uint compare, uint data);
