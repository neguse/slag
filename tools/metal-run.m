// Runs MSL programs on the GPU with the resources that a plan describes, and prints what they leave behind and how long they take.
//
//     clang -O2 -fobjc-arc -framework Foundation -framework Metal tools/metal-run.m -o metal-run
//     metal-run <plan>
//     metal-run --name
//
// A plan is a text file. Each line is one command, and single spaces separate its words.
//
//     buffer <name> <bytes> [<data> [repeat]]
//     texture <name> <shape> <format> <width> <height> <depth> <layers> <levels> <samples> <use>
//     texels <name> <layer> <level> <data>
//     view <name> <buffer> <format>
//     sampler <name> <word>...
//     scene <name> <data>
//     address <buffer> <offset> <name> [<distance>]
//     program <name> <file> [safe]
//     compute <job> <program> <function> <groups x> <y> <z> <threads x> <y> <z>
//     draw <job> <program> <vertex function> <program> <fragment function or -> <vertices> <instances> <primitive>
//     mesh <job> <program> <mesh function> <program> <fragment function or -> <groups x> <y> <z> <threads x> <y> <z>
//     amplify <job> <program> <object function> <threads x> <y> <z>
//     attribute <job> <index> <vertex format> <buffer index> <offset> <stride>
//     target <job> <index or depth> <texture>
//     set <job> <c, v, f or a> <index> <name>
//     run <job>
//     time <rounds> <microseconds> <job>...
//     reset
//     show <name> [<file>]
//     bindings <job>
//
// - `<data>` is hexadecimal bytes without spaces, or `@` and the path of a file. What it leaves open is zero, or the same data again with `repeat`. Data that is too long loses its end.
// - `<shape>` is 1d, 2d, 3d or cube. A cube counts its faces as layers, `-` means that the texture is not an array, and a texture with several samples has the texels of all samples side by side.
// - `<format>` is the name of an `MTLPixelFormat` in small letters. `<use>` joins read, write, atomic and target with `+`.
// - `view` makes a texture buffer out of a buffer.
// - The words of a sampler are linear or point, repeat, clamp, mirror or zero, and the name of a comparison such as less.
// - The stage `v` of a `mesh` job is the mesh function.
// - `amplify` puts an object function before the mesh function of a job, which then starts groups of the first one. Its stage is `a`.
// - `scene` takes the corners of triangles as 32-bit floats. The triangles are opaque, and one instance shows them where they are.
// - `address` writes the GPU address of a buffer, or the resource ID of anything else, into 8 bytes of a buffer. With a distance it is the address of the byte this far behind the start.
// - `safe` keeps the compiler from rounding differently than the program says.
// - `time` runs the jobs in turns and prints the microseconds of GPU time that one run took in each round.
//   A job that is shorter than the given time runs several times in one round, all jobs equally often. All resources start each round with their first contents.
// - `reset` gives all resources their first contents.
// - `show` prints `<name> <hexadecimal bytes>`, or writes the bytes to a file. It gives the first level of a texture, layer by layer.
// - `bindings` prints what the functions of a job ask for, and where the members of structs in buffers lie. Of an array, it shows two elements.
//
// A job that asks for something that no line sets does not run.
// `--name` prints the name of the GPU.
// The exit code is 1 for a mistake in the plan, 2 on a machine without a Metal device, 3 when Metal does not take a program, when a job lacks something, and when the GPU reports an error or needs too much time, and 4 when the GPU has no ray tracing or no mesh shaders for a plan that needs them.
#import <Foundation/Foundation.h>
#import <Metal/Metal.h>

typedef NSArray<NSString *> Words;

static void fail(int code, NSString *format, ...) {
    va_list args;
    va_start(args, format);
    NSString *text = [[NSString alloc] initWithFormat:format arguments:args];
    va_end(args);
    fprintf(stderr, "%s\n", text.UTF8String);
    exit(code);
}

typedef struct { const char *name; MTLPixelFormat format; int bytes; } Format;
static const Format FORMATS[] = {
    {"r8unorm", MTLPixelFormatR8Unorm, 1}, {"r8snorm", MTLPixelFormatR8Snorm, 1}, {"r8uint", MTLPixelFormatR8Uint, 1}, {"r8sint", MTLPixelFormatR8Sint, 1},
    {"r16unorm", MTLPixelFormatR16Unorm, 2}, {"r16snorm", MTLPixelFormatR16Snorm, 2}, {"r16uint", MTLPixelFormatR16Uint, 2}, {"r16sint", MTLPixelFormatR16Sint, 2}, {"r16float", MTLPixelFormatR16Float, 2},
    {"rg8unorm", MTLPixelFormatRG8Unorm, 2}, {"rg8snorm", MTLPixelFormatRG8Snorm, 2}, {"rg8uint", MTLPixelFormatRG8Uint, 2}, {"rg8sint", MTLPixelFormatRG8Sint, 2},
    {"r32uint", MTLPixelFormatR32Uint, 4}, {"r32sint", MTLPixelFormatR32Sint, 4}, {"r32float", MTLPixelFormatR32Float, 4},
    {"rg16unorm", MTLPixelFormatRG16Unorm, 4}, {"rg16snorm", MTLPixelFormatRG16Snorm, 4}, {"rg16uint", MTLPixelFormatRG16Uint, 4}, {"rg16sint", MTLPixelFormatRG16Sint, 4}, {"rg16float", MTLPixelFormatRG16Float, 4},
    {"rgba8unorm", MTLPixelFormatRGBA8Unorm, 4}, {"rgba8unorm_srgb", MTLPixelFormatRGBA8Unorm_sRGB, 4}, {"rgba8snorm", MTLPixelFormatRGBA8Snorm, 4}, {"rgba8uint", MTLPixelFormatRGBA8Uint, 4}, {"rgba8sint", MTLPixelFormatRGBA8Sint, 4},
    {"bgra8unorm", MTLPixelFormatBGRA8Unorm, 4}, {"rgb10a2unorm", MTLPixelFormatRGB10A2Unorm, 4}, {"rgb10a2uint", MTLPixelFormatRGB10A2Uint, 4}, {"rg11b10float", MTLPixelFormatRG11B10Float, 4},
    {"rg32uint", MTLPixelFormatRG32Uint, 8}, {"rg32sint", MTLPixelFormatRG32Sint, 8}, {"rg32float", MTLPixelFormatRG32Float, 8},
    {"rgba16unorm", MTLPixelFormatRGBA16Unorm, 8}, {"rgba16snorm", MTLPixelFormatRGBA16Snorm, 8}, {"rgba16uint", MTLPixelFormatRGBA16Uint, 8}, {"rgba16sint", MTLPixelFormatRGBA16Sint, 8}, {"rgba16float", MTLPixelFormatRGBA16Float, 8},
    {"rgba32uint", MTLPixelFormatRGBA32Uint, 16}, {"rgba32sint", MTLPixelFormatRGBA32Sint, 16}, {"rgba32float", MTLPixelFormatRGBA32Float, 16},
    {"depth16unorm", MTLPixelFormatDepth16Unorm, 2}, {"depth32float", MTLPixelFormatDepth32Float, 4},
};

static const char *VERTEX_FORMATS[] = {"float", "float2", "float3", "float4", "int", "int2", "int3", "int4", "uint", "uint2", "uint3", "uint4"};
static const char *COMPARISONS[] = {"never", "less", "equal", "lessequal", "greater", "notequal", "greaterequal", "always"};

static id<MTLDevice> device;
static id<MTLCommandQueue> queue;

/// The milliseconds that one command buffer may take, with the time that it waits for other users of the GPU.
/// A virtual machine gets the GPU of its host when nobody else wants it, and that can take long.
static int longest = 3000;
enum { LONGEST_IF_VIRTUAL = 120000 };

/// A command buffer that has ended, or the end of the program.
static id<MTLCommandBuffer> finish(id<MTLCommandBuffer> commands, NSString *what) {
    dispatch_semaphore_t ended = dispatch_semaphore_create(0);
    [commands addCompletedHandler:^(id<MTLCommandBuffer> _) { dispatch_semaphore_signal(ended); }];
    [commands commit];
    // A loop without an end would keep the GPU from everybody else on this machine. The end of the process stops it.
    if (dispatch_semaphore_wait(ended, dispatch_time(DISPATCH_TIME_NOW, longest * (int64_t)NSEC_PER_MSEC)))
        fail(3, @"%@: error: the GPU is not ready after %d milliseconds", what, longest);
    if (commands.status == MTLCommandBufferStatusError) fail(3, @"%@: %@", what, commands.error.localizedDescription);
    return commands;
}

static id<MTLLibrary> compile(NSString *source, NSString *what, BOOL isSafe) {
    MTLCompileOptions *options = [MTLCompileOptions new];
    options.languageVersion = MTLLanguageVersion3_2;
    if (isSafe) {
        options.mathMode = MTLMathModeSafe;
        options.mathFloatingPointFunctions = MTLMathFloatingPointFunctionsPrecise;
        source = [@"#pragma METAL fp contract(off)\n" stringByAppendingString:source];
    }
    NSError *error = nil;
    id<MTLLibrary> library = [device newLibraryWithSource:source options:options error:&error];
    if (!library) fail(3, @"%@: %@", what, error.localizedDescription);
    return library;
}

@interface Texels : NSObject
@property NSUInteger layer, level;
@property NSData *data;
@end
@implementation Texels
@end

/// A resource with the contents that it starts with.
@interface Resource : NSObject
@property NSString *name;
@property id<MTLBuffer> buffer;
@property NSMutableData *contents;
@property id<MTLTexture> texture;
@property int texelBytes;
@property NSMutableArray<Texels *> *texels;
@property id<MTLSamplerState> sampler;
@property id<MTLAccelerationStructure> scene;
@property id<MTLAccelerationStructure> model;
@end

@implementation Resource

- (NSUInteger)bytesOfLevel:(NSUInteger)level row:(NSUInteger *)row region:(MTLRegion *)region {
    id<MTLTexture> t = self.texture;
    NSUInteger w = MAX(t.width >> level, 1), h = MAX(t.height >> level, 1), d = MAX(t.depth >> level, 1);
    *region = MTLRegionMake3D(0, 0, 0, w, h, d);
    *row = w * t.sampleCount * self.texelBytes;
    return *row * h * d;
}

- (BOOL)isDepth {
    return self.texture.pixelFormat == MTLPixelFormatDepth32Float || self.texture.pixelFormat == MTLPixelFormatDepth16Unorm;
}

/// Gives the resource its first contents.
- (void)reset {
    if (self.buffer) memcpy(self.buffer.contents, self.contents.bytes, self.contents.length);
    // The rest of a program can only read these textures, so what they hold does not change.
    if (self.texture.sampleCount > 1 || self.isDepth) return;
    for (Texels *t in self.texels) [self put:t];
}

- (void)put:(Texels *)texels {
    NSUInteger row; MTLRegion region;
    NSUInteger bytes = [self bytesOfLevel:texels.level row:&row region:&region];
    if (texels.data.length < bytes) {
        NSMutableData *whole = [texels.data mutableCopy];
        whole.length = bytes;
        texels.data = whole;
    }
    if (self.texture.sampleCount > 1) { [self drawSamples:texels.data layer:texels.layer]; return; }
    if (self.texture.storageMode != MTLStorageModePrivate) {
        [self.texture replaceRegion:region mipmapLevel:texels.level slice:texels.layer withBytes:texels.data.bytes bytesPerRow:row bytesPerImage:row * region.size.height];
        return;
    }
    id<MTLBuffer> staging = [device newBufferWithBytes:texels.data.bytes length:bytes options:MTLResourceStorageModeShared];
    id<MTLCommandBuffer> commands = [queue commandBuffer];
    id<MTLBlitCommandEncoder> blit = [commands blitCommandEncoder];
    [blit copyFromBuffer:staging sourceOffset:0 sourceBytesPerRow:row sourceBytesPerImage:row * region.size.height sourceSize:region.size
               toTexture:self.texture destinationSlice:texels.layer destinationLevel:texels.level destinationOrigin:region.origin];
    [blit endEncoding];
    finish(commands, self.name);
}

/// Only a draw can write the samples of a texture one by one.
- (void)drawSamples:(NSData *)data layer:(NSUInteger)layer {
    id<MTLTexture> t = self.texture;
    BOOL isDepth = self.isDepth;
    BOOL isHalf = t.pixelFormat == MTLPixelFormatR16Float || t.pixelFormat == MTLPixelFormatRG16Float || t.pixelFormat == MTLPixelFormatRGBA16Float;
    int parts = isDepth ? 1 : self.texelBytes / (isHalf ? 2 : 4);
    if (!isHalf && (self.texelBytes % 4 || t.pixelFormat == MTLPixelFormatRGBA8Unorm)) fail(1, @"%@: samples need 32-bit channels or half", self.name);
    BOOL isFloat = isDepth || t.pixelFormat == MTLPixelFormatR32Float || t.pixelFormat == MTLPixelFormatRG32Float || t.pixelFormat == MTLPixelFormatRGBA32Float;
    NSString *type = isHalf ? @"half" : isFloat ? @"float" : @"uint";
    NSString *source = [NSString stringWithFormat:
        @"#include <metal_stdlib>\nusing namespace metal;\n"
        @"vertex float4 corner(uint i [[vertex_id]]) { return float4(i == 1 ? 3 : -1, i == 2 ? 3 : -1, 0.5, 1); }\n"
        @"struct Depth { float v [[depth(any)]]; };\n"
        @"fragment %@ sample_of(float4 p [[position]], uint s [[sample_id]], device const %@ *data [[buffer(0)]], constant uint2 &size [[buffer(1)]]) {\n"
        @"  uint at = ((uint(p.y) * size.x + uint(p.x)) * size.y + s) * %d; return %@; }\n",
        isDepth ? @"Depth" : [type stringByAppendingString:@"4"], type, parts,
        isDepth ? @"Depth{data[at]}" : [NSString stringWithFormat:@"%@4(data[at], %@, %@)", type,
            parts > 1 ? @"data[at + 1]" : @"0", parts > 2 ? @"data[at + 2], data[at + 3]" : @"0, 0"]];
    id<MTLLibrary> library = compile(source, self.name, NO);
    MTLRenderPipelineDescriptor *d = [MTLRenderPipelineDescriptor new];
    d.vertexFunction = [library newFunctionWithName:@"corner"];
    d.fragmentFunction = [library newFunctionWithName:@"sample_of"];
    d.rasterSampleCount = t.sampleCount;
    MTLRenderPassDescriptor *pass = [MTLRenderPassDescriptor new];
    MTLRenderPassAttachmentDescriptor *into = isDepth ? (id)pass.depthAttachment : (id)pass.colorAttachments[0];
    into.texture = t; into.slice = layer; into.loadAction = MTLLoadActionClear; into.storeAction = MTLStoreActionStore;
    if (isDepth) d.depthAttachmentPixelFormat = t.pixelFormat; else d.colorAttachments[0].pixelFormat = t.pixelFormat;
    NSError *error = nil;
    id<MTLRenderPipelineState> state = [device newRenderPipelineStateWithDescriptor:d error:&error];
    if (!state) fail(1, @"%@: %@", self.name, error.localizedDescription);
    id<MTLBuffer> from = [device newBufferWithBytes:data.bytes length:data.length options:MTLResourceStorageModeShared];
    uint32_t size[2] = {(uint32_t)t.width, (uint32_t)t.sampleCount};
    id<MTLCommandBuffer> commands = [queue commandBuffer];
    id<MTLRenderCommandEncoder> encoder = [commands renderCommandEncoderWithDescriptor:pass];
    [encoder setRenderPipelineState:state];
    if (isDepth) {
        MTLDepthStencilDescriptor *always = [MTLDepthStencilDescriptor new];
        always.depthCompareFunction = MTLCompareFunctionAlways; always.depthWriteEnabled = YES;
        [encoder setDepthStencilState:[device newDepthStencilStateWithDescriptor:always]];
    }
    [encoder setFragmentBuffer:from offset:0 atIndex:0];
    [encoder setFragmentBytes:size length:sizeof size atIndex:1];
    [encoder drawPrimitives:MTLPrimitiveTypeTriangle vertexStart:0 vertexCount:3];
    [encoder endEncoding];
    finish(commands, self.name);
}

- (NSData *)read {
    if (self.buffer) return [NSData dataWithBytes:self.buffer.contents length:self.contents.length];
    id<MTLTexture> t = self.texture;
    if (!t || t.storageMode == MTLStorageModePrivate || t.sampleCount > 1) fail(1, @"%@ cannot be read", self.name);
    NSUInteger layers = t.arrayLength * (t.textureType == MTLTextureTypeCube || t.textureType == MTLTextureTypeCubeArray ? 6 : 1);
    NSUInteger row; MTLRegion region;
    NSUInteger bytes = [self bytesOfLevel:0 row:&row region:&region];
    NSMutableData *all = [NSMutableData dataWithLength:bytes * layers];
    for (NSUInteger layer = 0; layer < layers; layer++)
        [t getBytes:(char *)all.mutableBytes + layer * bytes bytesPerRow:row bytesPerImage:row * region.size.height fromRegion:region mipmapLevel:0 slice:layer];
    return all;
}

@end

typedef enum { COMPUTE, VERTEX, FRAGMENT, OBJECT, STAGES } Stage;
static const char STAGE_NAMES[] = "cvfa";

/// A pipeline with everything that is bound to it.
@interface Job : NSObject {
    @public NSMutableDictionary<NSNumber *, Resource *> *bound[STAGES][3];
}
@property NSString *name;
@property id<MTLFunction> kernel, vertex, object, mesh, fragment;
@property MTLSize groups, threads, objectThreads;
@property NSUInteger vertices, instances, times;
@property MTLPrimitiveType primitive;
@property MTLVertexDescriptor *attributes;
@property NSMutableDictionary<NSNumber *, Resource *> *targets;
@property Resource *depth;
@property id<MTLComputePipelineState> compute;
@property id<MTLRenderPipelineState> render;
@property NSMutableArray<NSArray *> *asked;
@end

/// Which of the three tables of a stage a kind of binding belongs to. Acceleration structures share the numbers of the buffers.
static int table(MTLBindingType type) {
    if (type == MTLBindingTypeTexture) return 1;
    if (type == MTLBindingTypeSampler) return 2;
    // Metal itself gives the payload of an object function a place.
    if (type == MTLBindingTypeThreadgroupMemory || type == MTLBindingTypeImageblock || type == MTLBindingTypeImageblockData || type == MTLBindingTypeObjectPayload) return -1;
    return 0;
}

@implementation Job

- (instancetype)init {
    self = [super init];
    for (int s = 0; s < STAGES; s++) for (int t = 0; t < 3; t++) bound[s][t] = [NSMutableDictionary new];
    self.targets = [NSMutableDictionary new];
    self.asked = [NSMutableArray new];
    self.times = 1;
    // Metal wants a size also when there is no object function.
    self.objectThreads = MTLSizeMake(1, 1, 1);
    return self;
}

- (void)ask:(NSArray<id<MTLBinding>> *)bindings stage:(Stage)stage {
    for (id<MTLBinding> b in bindings) [self.asked addObject:@[@(stage), b]];
}

- (void)prepare {
    if (self.compute || self.render) return;
    NSError *error = nil;
    MTLPipelineOption wanted = MTLPipelineOptionBindingInfo | MTLPipelineOptionBufferTypeInfo;
    if (self.kernel) {
        MTLComputePipelineReflection *r = nil;
        self.compute = [device newComputePipelineStateWithFunction:self.kernel options:wanted reflection:&r error:&error];
        if (!self.compute) fail(3, @"%@: %@", self.name, error.localizedDescription);
        [self ask:r.bindings stage:COMPUTE];
        return;
    }
    // Both kinds of pipeline have the parts that are set here, but no common type that says so.
    MTLRenderPipelineDescriptor *d = self.mesh ? (id)[MTLMeshRenderPipelineDescriptor new] : [MTLRenderPipelineDescriptor new];
    d.fragmentFunction = self.fragment;
    for (NSNumber *i in self.targets) {
        d.colorAttachments[i.intValue].pixelFormat = self.targets[i].texture.pixelFormat;
        d.rasterSampleCount = self.targets[i].texture.sampleCount;
    }
    if (self.depth) d.depthAttachmentPixelFormat = self.depth.texture.pixelFormat;
    d.rasterizationEnabled = self.fragment != nil;
    MTLRenderPipelineReflection *r = nil;
    if (self.mesh) {
        ((MTLMeshRenderPipelineDescriptor *)(id)d).objectFunction = self.object;
        ((MTLMeshRenderPipelineDescriptor *)(id)d).meshFunction = self.mesh;
        self.render = [device newRenderPipelineStateWithMeshDescriptor:(id)d options:wanted reflection:&r error:&error];
    } else {
        d.vertexFunction = self.vertex;
        d.vertexDescriptor = self.attributes;
        self.render = [device newRenderPipelineStateWithDescriptor:d options:wanted reflection:&r error:&error];
    }
    if (!self.render) fail(3, @"%@: %@", self.name, error.localizedDescription);
    if (self.object) [self ask:r.objectBindings stage:OBJECT];
    [self ask:self.mesh ? r.meshBindings : r.vertexBindings stage:VERTEX];
    [self ask:r.fragmentBindings stage:FRAGMENT];
}

/// Prints the places of everything in a type that is no struct and no array.
- (void)printMember:(NSString *)path at:(NSUInteger)at structure:(MTLStructType *)structure array:(MTLArrayType *)array {
    for (MTLStructMember *m in structure.members)
        [self printMember:[path stringByAppendingFormat:@".%@", m.name] at:at + m.offset structure:m.structType array:m.arrayType];
    for (NSUInteger i = 0; i < MIN(array.arrayLength, 2); i++)
        [self printMember:[path stringByAppendingFormat:@"[%lu]", (unsigned long)i] at:at + i * array.stride structure:array.elementStructType
                    array:array.elementArrayType];
    if (!structure && !array) printf("member %s %s %lu\n", self.name.UTF8String, path.UTF8String, (unsigned long)at);
}

- (void)print {
    [self prepare];
    for (NSArray *one in self.asked) {
        id<MTLBinding> b = one[1];
        const char *kinds[] = {"buffer", "texture", "sampler"};
        int kind = table(b.type);
        printf("binding %s %c %s %lu %s %s", self.name.UTF8String, STAGE_NAMES[[one[0] intValue]], kind < 0 ? "other" : kinds[kind],
            (unsigned long)b.index, b.name.UTF8String, b.used ? "used" : "unused");
        if (b.type == MTLBindingTypeBuffer) printf(" %lu bytes", (unsigned long)((id<MTLBufferBinding>)b).bufferDataSize);
        if (b.type == MTLBindingTypeTexture) printf(" %lu textures", (unsigned long)((id<MTLTextureBinding>)b).arrayLength);
        printf("\n");
        if (b.type == MTLBindingTypeBuffer) {
            MTLStructType *structure = ((id<MTLBufferBinding>)b).bufferStructType;
            if (structure) [self printMember:b.name at:0 structure:structure array:nil];
        }
    }
}

/// Stops when a function reads something that nobody gave it, because Metal itself says nothing about it.
- (void)check {
    for (NSArray *one in self.asked) {
        id<MTLBinding> b = one[1];
        int stage = [one[0] intValue], kind = table(b.type);
        if (!b.used || kind < 0) continue;
        NSUInteger count = b.type == MTLBindingTypeTexture ? MAX(((id<MTLTextureBinding>)b).arrayLength, 1) : 1;
        for (NSUInteger i = 0; i < count; i++) {
            Resource *r = bound[stage][kind][@(b.index + i)];
            // The buffers of vertex attributes carry a name of their own.
            if (!r) fail(3, @"%@: nothing is set for '%@' (%s %lu)", self.name, b.name, kind == 0 ? "buffer" : kind == 1 ? "texture" : "sampler", (unsigned long)(b.index + i));
            if (kind == 1 && ((id<MTLTextureBinding>)b).textureType != r.texture.textureType)
                fail(3, @"%@: '%@' is a texture of type %lu, and %@ has type %lu", self.name, b.name,
                    (unsigned long)((id<MTLTextureBinding>)b).textureType, r.name, (unsigned long)r.texture.textureType);
            if (b.type == MTLBindingTypeBuffer && r.buffer && ((id<MTLBufferBinding>)b).bufferDataSize > r.buffer.length)
                fail(3, @"%@: '%@' needs %lu bytes, and %@ has %lu", self.name, b.name,
                    (unsigned long)((id<MTLBufferBinding>)b).bufferDataSize, r.name, (unsigned long)r.buffer.length);
        }
    }
}

/// Runs the job and returns the microseconds that the GPU took. `reachable` holds what buffers point at.
- (double)run:(NSArray<Resource *> *)reachable {
    [self prepare];
    [self check];
    id<MTLCommandBuffer> commands = [queue commandBuffer];
    if (self.compute) {
        id<MTLComputeCommandEncoder> e = [commands computeCommandEncoder];
        [e setComputePipelineState:self.compute];
        [bound[COMPUTE][0] enumerateKeysAndObjectsUsingBlock:^(NSNumber *i, Resource *r, BOOL *stop) {
            if (r.scene) [e setAccelerationStructure:r.scene atBufferIndex:i.intValue];
            else [e setBuffer:r.buffer offset:0 atIndex:i.intValue];
        }];
        [bound[COMPUTE][1] enumerateKeysAndObjectsUsingBlock:^(NSNumber *i, Resource *r, BOOL *stop) { [e setTexture:r.texture atIndex:i.intValue]; }];
        [bound[COMPUTE][2] enumerateKeysAndObjectsUsingBlock:^(NSNumber *i, Resource *r, BOOL *stop) { [e setSamplerState:r.sampler atIndex:i.intValue]; }];
        for (Resource *r in reachable) {
            if (r.buffer) [e useResource:r.buffer usage:MTLResourceUsageRead | MTLResourceUsageWrite];
            if (r.texture) [e useResource:r.texture usage:MTLResourceUsageRead | (r.texture.usage & MTLTextureUsageShaderWrite ? MTLResourceUsageWrite : 0)];
        }
        for (Resource *r in self.scenes) { [e useResource:r.scene usage:MTLResourceUsageRead]; [e useResource:r.model usage:MTLResourceUsageRead]; }
        // Shared memory that is an argument of the kernel has only the size that the host gives it, and Metal wants steps of 16 bytes.
        for (NSArray *one in self.asked) {
            id<MTLBinding> b = one[1];
            if (b.type == MTLBindingTypeThreadgroupMemory)
                [e setThreadgroupMemoryLength:(((id<MTLThreadgroupBinding>)b).threadgroupMemoryDataSize + 15) / 16 * 16 atIndex:b.index];
        }
        for (NSUInteger i = 0; i < self.times; i++) [e dispatchThreadgroups:self.groups threadsPerThreadgroup:self.threads];
        [e endEncoding];
    } else for (NSUInteger i = 0; i < self.times; i++) {
        MTLRenderPassDescriptor *pass = [MTLRenderPassDescriptor new];
        for (NSNumber *n in self.targets) {
            pass.colorAttachments[n.intValue].texture = self.targets[n].texture;
            pass.colorAttachments[n.intValue].loadAction = MTLLoadActionClear;
            pass.colorAttachments[n.intValue].storeAction = MTLStoreActionStore;
        }
        if (self.depth) {
            pass.depthAttachment.texture = self.depth.texture;
            pass.depthAttachment.loadAction = MTLLoadActionClear;
            pass.depthAttachment.storeAction = MTLStoreActionStore;
        }
        id<MTLRenderCommandEncoder> e = [commands renderCommandEncoderWithDescriptor:pass];
        [e setRenderPipelineState:self.render];
        if (self.depth) {
            MTLDepthStencilDescriptor *always = [MTLDepthStencilDescriptor new];
            always.depthCompareFunction = MTLCompareFunctionAlways; always.depthWriteEnabled = YES;
            [e setDepthStencilState:[device newDepthStencilStateWithDescriptor:always]];
        }
        BOOL isMesh = self.mesh != nil;
        [bound[VERTEX][0] enumerateKeysAndObjectsUsingBlock:^(NSNumber *n, Resource *r, BOOL *stop) {
            if (isMesh) [e setMeshBuffer:r.buffer offset:0 atIndex:n.intValue];
            else if (r.scene) [e setVertexAccelerationStructure:r.scene atBufferIndex:n.intValue];
            else [e setVertexBuffer:r.buffer offset:0 atIndex:n.intValue];
        }];
        [bound[VERTEX][1] enumerateKeysAndObjectsUsingBlock:^(NSNumber *n, Resource *r, BOOL *stop) {
            if (isMesh) [e setMeshTexture:r.texture atIndex:n.intValue];
            else [e setVertexTexture:r.texture atIndex:n.intValue];
        }];
        [bound[VERTEX][2] enumerateKeysAndObjectsUsingBlock:^(NSNumber *n, Resource *r, BOOL *stop) {
            if (isMesh) [e setMeshSamplerState:r.sampler atIndex:n.intValue];
            else [e setVertexSamplerState:r.sampler atIndex:n.intValue];
        }];
        [bound[OBJECT][0] enumerateKeysAndObjectsUsingBlock:^(NSNumber *n, Resource *r, BOOL *stop) { [e setObjectBuffer:r.buffer offset:0 atIndex:n.intValue]; }];
        [bound[OBJECT][1] enumerateKeysAndObjectsUsingBlock:^(NSNumber *n, Resource *r, BOOL *stop) { [e setObjectTexture:r.texture atIndex:n.intValue]; }];
        [bound[OBJECT][2] enumerateKeysAndObjectsUsingBlock:^(NSNumber *n, Resource *r, BOOL *stop) { [e setObjectSamplerState:r.sampler atIndex:n.intValue]; }];
        [bound[FRAGMENT][0] enumerateKeysAndObjectsUsingBlock:^(NSNumber *n, Resource *r, BOOL *stop) {
            if (r.scene) [e setFragmentAccelerationStructure:r.scene atBufferIndex:n.intValue];
            else [e setFragmentBuffer:r.buffer offset:0 atIndex:n.intValue];
        }];
        [bound[FRAGMENT][1] enumerateKeysAndObjectsUsingBlock:^(NSNumber *n, Resource *r, BOOL *stop) { [e setFragmentTexture:r.texture atIndex:n.intValue]; }];
        [bound[FRAGMENT][2] enumerateKeysAndObjectsUsingBlock:^(NSNumber *n, Resource *r, BOOL *stop) { [e setFragmentSamplerState:r.sampler atIndex:n.intValue]; }];
        MTLRenderStages all = (isMesh ? MTLRenderStageMesh | MTLRenderStageObject : MTLRenderStageVertex) | MTLRenderStageFragment;
        for (Resource *r in reachable) {
            if (r.buffer) [e useResource:r.buffer usage:MTLResourceUsageRead | MTLResourceUsageWrite stages:all];
            if (r.texture) [e useResource:r.texture usage:MTLResourceUsageRead | (r.texture.usage & MTLTextureUsageShaderWrite ? MTLResourceUsageWrite : 0) stages:all];
        }
        for (Resource *r in self.scenes) { [e useResource:r.scene usage:MTLResourceUsageRead stages:all]; [e useResource:r.model usage:MTLResourceUsageRead stages:all]; }
        if (isMesh) [e drawMeshThreadgroups:self.groups threadsPerObjectThreadgroup:self.objectThreads threadsPerMeshThreadgroup:self.threads];
        else [e drawPrimitives:self.primitive vertexStart:0 vertexCount:self.vertices instanceCount:self.instances];
        [e endEncoding];
    }
    finish(commands, self.name);
    return (commands.GPUEndTime - commands.GPUStartTime) * 1e6;
}

static NSMutableArray<Resource *> *allScenes;
- (NSArray<Resource *> *)scenes { return allScenes; }

@end

static NSUInteger number(NSString *word) {
    NSScanner *scanner = [NSScanner scannerWithString:word];
    unsigned long long value;
    if (![scanner scanUnsignedLongLong:&value] || !scanner.isAtEnd) fail(1, @"'%@' is not a number", word);
    return value;
}

static int position(NSString *word, const char *const *names, int count) {
    for (int i = 0; i < count; i++) if (!strcmp(names[i], word.UTF8String)) return i;
    return -1;
}

static NSData *data(NSString *word) {
    if ([word hasPrefix:@"@"]) {
        NSData *file = [NSData dataWithContentsOfFile:[word substringFromIndex:1]];
        if (!file) fail(1, @"%@ cannot be read", word);
        return file;
    }
    NSMutableData *bytes = [NSMutableData dataWithLength:word.length / 2];
    const char *text = word.UTF8String;
    for (NSUInteger i = 0; i < bytes.length; i++) {
        unsigned value;
        if (sscanf(text + 2 * i, "%2x", &value) != 1) fail(1, @"bad data");
        ((uint8_t *)bytes.mutableBytes)[i] = value;
    }
    return bytes;
}

static const Format *formatOf(NSString *name) {
    for (size_t i = 0; i < sizeof FORMATS / sizeof *FORMATS; i++) if (!strcmp(FORMATS[i].name, name.UTF8String)) return &FORMATS[i];
    fail(1, @"no format '%@'", name);
    return NULL;
}

/// The memory belongs to the buffer, which also shows and resets it.
static Resource *newView(Resource *from, const Format *f) {
    NSUInteger unit = [device minimumTextureBufferAlignmentForPixelFormat:f->format];
    NSUInteger row = from.buffer.length / unit * unit;
    MTLTextureUsage usage = MTLTextureUsageShaderRead | MTLTextureUsageShaderWrite;
    if (f->format == MTLPixelFormatR32Uint || f->format == MTLPixelFormatR32Sint || f->format == MTLPixelFormatRG32Uint) usage |= MTLTextureUsageShaderAtomic;
    MTLTextureDescriptor *d = [MTLTextureDescriptor textureBufferDescriptorWithPixelFormat:f->format width:MAX(from.contents.length / f->bytes, 1)
        resourceOptions:MTLResourceStorageModeShared usage:usage];
    Resource *r = [Resource new];
    r.texture = [from.buffer newTextureWithDescriptor:d offset:0 bytesPerRow:row];
    if (!r.texture) fail(1, @"%@ cannot be read as texels", from.name);
    return r;
}

static Resource *newTexture(Words *w) {
    Resource *r = [Resource new];
    const Format *f = formatOf(w[3]);
    r.texelBytes = f->bytes;
    r.texels = [NSMutableArray new];
    MTLTextureDescriptor *d = [MTLTextureDescriptor new];
    d.pixelFormat = f->format;
    d.width = number(w[4]); d.height = number(w[5]); d.depth = number(w[6]);
    BOOL isArray = ![w[7] isEqual:@"-"];
    NSUInteger layers = isArray ? number(w[7]) : 1;
    d.mipmapLevelCount = number(w[8]);
    d.sampleCount = number(w[9]);
    NSArray<NSString *> *uses = [w[10] componentsSeparatedByString:@"+"];
    MTLTextureUsage usage = 0;
    if ([uses containsObject:@"read"]) usage |= MTLTextureUsageShaderRead;
    if ([uses containsObject:@"write"]) usage |= MTLTextureUsageShaderWrite;
    if ([uses containsObject:@"atomic"]) usage |= MTLTextureUsageShaderAtomic;
    if ([uses containsObject:@"target"] || d.sampleCount > 1) usage |= MTLTextureUsageRenderTarget;
    d.usage = usage;
    NSString *shape = w[2];
    BOOL isMany = d.sampleCount > 1;
    if ([shape isEqual:@"1d"]) d.textureType = isArray ? MTLTextureType1DArray : MTLTextureType1D;
    else if ([shape isEqual:@"2d"]) d.textureType = isMany ? (isArray ? MTLTextureType2DMultisampleArray : MTLTextureType2DMultisample) : isArray ? MTLTextureType2DArray : MTLTextureType2D;
    else if ([shape isEqual:@"3d"]) d.textureType = MTLTextureType3D;
    else if ([shape isEqual:@"cube"]) d.textureType = isArray ? MTLTextureTypeCubeArray : MTLTextureTypeCube;
    else fail(1, @"no shape '%@'", shape);
    if (isArray) d.arrayLength = [shape isEqual:@"cube"] ? layers / 6 : layers;
    BOOL isDepth = f->format == MTLPixelFormatDepth32Float || f->format == MTLPixelFormatDepth16Unorm;
    d.storageMode = isDepth || isMany ? MTLStorageModePrivate : MTLStorageModeShared;
    r.texture = [device newTextureWithDescriptor:d];
    if (!r.texture) fail(1, @"the texture %@ cannot be made", w[1]);
    return r;
}

static Resource *newSampler(Words *w) {
    MTLSamplerDescriptor *d = [MTLSamplerDescriptor new];
    d.supportArgumentBuffers = YES;
    for (NSString *word in [w subarrayWithRange:NSMakeRange(2, w.count - 2)]) {
        static const char *WRAPS[] = {"clamp", "mirror_clamp", "repeat", "mirror", "zero", "border"};
        int wrap = position(word, WRAPS, 6), comparison = position(word, COMPARISONS, 8);
        if ([word isEqual:@"linear"] || [word isEqual:@"point"]) {
            BOOL isLinear = [word isEqual:@"linear"];
            d.minFilter = d.magFilter = isLinear ? MTLSamplerMinMagFilterLinear : MTLSamplerMinMagFilterNearest;
            d.mipFilter = isLinear ? MTLSamplerMipFilterLinear : MTLSamplerMipFilterNearest;
        } else if (wrap >= 0) d.sAddressMode = d.tAddressMode = d.rAddressMode = (MTLSamplerAddressMode)wrap;
        else if (comparison >= 0) d.compareFunction = (MTLCompareFunction)comparison;
        else fail(1, @"no sampler word '%@'", word);
    }
    Resource *r = [Resource new];
    r.sampler = [device newSamplerStateWithDescriptor:d];
    return r;
}

static id<MTLAccelerationStructure> build(MTLAccelerationStructureDescriptor *d) {
    MTLAccelerationStructureSizes sizes = [device accelerationStructureSizesWithDescriptor:d];
    id<MTLAccelerationStructure> made = [device newAccelerationStructureWithSize:sizes.accelerationStructureSize];
    id<MTLBuffer> scratch = [device newBufferWithLength:MAX(sizes.buildScratchBufferSize, 16) options:MTLResourceStorageModePrivate];
    id<MTLCommandBuffer> commands = [queue commandBuffer];
    id<MTLAccelerationStructureCommandEncoder> e = [commands accelerationStructureCommandEncoder];
    [e buildAccelerationStructure:made descriptor:d scratchBuffer:scratch scratchBufferOffset:0];
    [e endEncoding];
    finish(commands, @"scene");
    return made;
}

static Resource *newScene(Words *w) {
    if (!device.supportsRaytracing) fail(4, @"the device cannot trace rays");
    NSData *corners = data(w[2]);
    MTLAccelerationStructureTriangleGeometryDescriptor *g = [MTLAccelerationStructureTriangleGeometryDescriptor descriptor];
    g.vertexBuffer = [device newBufferWithBytes:corners.bytes length:corners.length options:MTLResourceStorageModeShared];
    g.vertexStride = 12;
    g.triangleCount = corners.length / 36;
    g.opaque = YES;
    MTLPrimitiveAccelerationStructureDescriptor *p = [MTLPrimitiveAccelerationStructureDescriptor descriptor];
    p.geometryDescriptors = @[g];
    Resource *r = [Resource new];
    r.model = build(p);
    MTLAccelerationStructureUserIDInstanceDescriptor one = {0};
    for (int i = 0; i < 3; i++) one.transformationMatrix.columns[i].elements[i] = 1;
    one.options = MTLAccelerationStructureInstanceOptionDisableTriangleCulling | MTLAccelerationStructureInstanceOptionOpaque;
    one.mask = 0xff;
    MTLInstanceAccelerationStructureDescriptor *i = [MTLInstanceAccelerationStructureDescriptor descriptor];
    i.instancedAccelerationStructures = @[r.model];
    i.instanceCount = 1;
    i.instanceDescriptorType = MTLAccelerationStructureInstanceDescriptorTypeUserID;
    i.instanceDescriptorStride = sizeof one;
    i.instanceDescriptorBuffer = [device newBufferWithBytes:&one length:sizeof one options:MTLResourceStorageModeShared];
    r.scene = build(i);
    return r;
}

static id<MTLFunction> function(id<MTLLibrary> library, NSString *name, NSString *job) {
    if (![library.functionNames containsObject:name]) fail(3, @"%@: no function '%@' among %@", job, name, [library.functionNames componentsJoinedByString:@", "]);
    // The constants that a host could set keep the values that the program gives them.
    NSError *error = nil;
    id<MTLFunction> f = [library newFunctionWithName:name constantValues:[MTLFunctionConstantValues new] error:&error];
    if (!f) fail(3, @"%@: %@", job, error.localizedDescription);
    return f;
}

int main(int argc, char **argv) {
    @autoreleasepool {
        if (argc != 2) fail(1, @"usage: metal-run <plan>\n       metal-run --name");
        device = MTLCreateSystemDefaultDevice();
        if (!device) fail(2, @"no Metal device");
        if ([device.name containsString:@"Paravirtual"]) longest = LONGEST_IF_VIRTUAL;
        if (!strcmp(argv[1], "--name")) {
            printf("%s\n", device.name.UTF8String);
            return 0;
        }
        queue = [device newCommandQueue];
        NSString *plan = [NSString stringWithContentsOfFile:@(argv[1]) encoding:NSUTF8StringEncoding error:nil];
        if (!plan) fail(1, @"%s cannot be read", argv[1]);
        NSMutableDictionary<NSString *, Resource *> *resources = [NSMutableDictionary new];
        NSMutableArray<Resource *> *reachable = [NSMutableArray new];
        NSMutableDictionary<NSString *, id<MTLLibrary>> *programs = [NSMutableDictionary new];
        NSMutableDictionary<NSString *, Job *> *jobs = [NSMutableDictionary new];
        allScenes = [NSMutableArray new];
        for (NSString *line in [plan componentsSeparatedByString:@"\n"]) @autoreleasepool {
            if (!line.length) continue;
            Words *w = [line componentsSeparatedByString:@" "];
            NSString *kind = w[0];
            NSDictionary<NSString *, NSNumber *> *least = @{@"buffer": @3, @"texture": @11, @"texels": @5, @"view": @4, @"sampler": @2, @"scene": @3, @"address": @4,
                @"program": @3, @"compute": @10, @"draw": @9, @"mesh": @12, @"amplify": @7, @"attribute": @7, @"target": @4, @"set": @5, @"run": @2, @"time": @4,
                @"reset": @1, @"show": @2, @"bindings": @2};
            if (!least[kind]) fail(1, @"no command '%@'", kind);
            if (w.count < least[kind].unsignedIntegerValue) fail(1, @"'%@' is too short", line);
            Resource *(^resource)(NSString *) = ^(NSString *name) {
                if (!resources[name]) fail(1, @"no resource '%@'", name);
                return resources[name];
            };
            Job *(^job)(NSString *) = ^(NSString *name) {
                if (!jobs[name]) fail(1, @"no job '%@'", name);
                return jobs[name];
            };
            id<MTLLibrary> (^program)(NSString *) = ^(NSString *name) {
                if (!programs[name]) fail(1, @"no program '%@'", name);
                return programs[name];
            };
            Resource *made = nil;
            if ([kind isEqual:@"buffer"]) {
                made = [Resource new];
                made.contents = w.count > 3 ? [data(w[3]) mutableCopy] : [NSMutableData new];
                NSUInteger given = made.contents.length, wanted = number(w[2]);
                made.contents.length = wanted;
                if (w.count > 4 && [w[4] isEqual:@"repeat"] && given) {
                    char *bytes = made.contents.mutableBytes;
                    for (NSUInteger at = given; at < wanted; at += given) memcpy(bytes + at, bytes, MIN(given, wanted - at));
                }
                // A view needs whole rows of texels.
                made.buffer = [device newBufferWithLength:MAX((made.contents.length + 255) / 256, 1) * 256 options:MTLResourceStorageModeShared];
                [made reset];
            } else if ([kind isEqual:@"texture"]) made = newTexture(w);
            else if ([kind isEqual:@"view"]) made = newView(resource(w[2]), formatOf(w[3]));
            else if ([kind isEqual:@"sampler"]) made = newSampler(w);
            else if ([kind isEqual:@"scene"]) { made = newScene(w); [allScenes addObject:made]; }
            else if ([kind isEqual:@"texels"]) {
                Resource *r = resource(w[1]);
                if (!r.texture) fail(1, @"%@ is not a texture", w[1]);
                Texels *t = [Texels new];
                t.layer = number(w[2]); t.level = number(w[3]); t.data = data(w[4]);
                if (t.level >= r.texture.mipmapLevelCount) fail(1, @"%@ has no level %@", w[1], w[3]);
                [r.texels addObject:t];
                [r put:t];
            } else if ([kind isEqual:@"address"]) {
                Resource *r = resource(w[1]), *to = resource(w[3]);
                NSUInteger at = number(w[2]), distance = w.count > 4 ? number(w[4]) : 0;
                if (!r.buffer || at + 8 > r.contents.length) fail(1, @"'%@' has no place for an address at %@", w[1], w[2]);
                if (distance && distance >= to.contents.length) fail(1, @"'%@' has no byte %@", w[3], w[4]);
                uint64_t value = to.scene ? to.scene.gpuResourceID._impl : to.sampler ? to.sampler.gpuResourceID._impl
                    : to.texture ? to.texture.gpuResourceID._impl : to.buffer.gpuAddress + distance;
                memcpy((char *)r.contents.mutableBytes + at, &value, 8);
                [r reset];
                if (![reachable containsObject:to]) [reachable addObject:to];
            } else if ([kind isEqual:@"program"]) {
                NSString *source = [NSString stringWithContentsOfFile:w[2] encoding:NSUTF8StringEncoding error:nil];
                if (!source) fail(1, @"%@ cannot be read", w[2]);
                programs[w[1]] = compile(source, w[2], w.count > 3 && [w[3] isEqual:@"safe"]);
            } else if ([kind isEqual:@"compute"]) {
                Job *j = [Job new];
                j.name = w[1];
                j.kernel = function(program(w[2]), w[3], w[1]);
                j.groups = MTLSizeMake(number(w[4]), number(w[5]), number(w[6]));
                j.threads = MTLSizeMake(number(w[7]), number(w[8]), number(w[9]));
                jobs[w[1]] = j;
            } else if ([kind isEqual:@"draw"]) {
                static const char *PRIMITIVES[] = {"point", "line", "linestrip", "triangle", "trianglestrip"};
                Job *j = [Job new];
                j.name = w[1];
                j.vertex = function(program(w[2]), w[3], w[1]);
                if (![w[5] isEqual:@"-"]) j.fragment = function(program(w[4]), w[5], w[1]);
                j.vertices = number(w[6]);
                j.instances = number(w[7]);
                int primitive = position(w[8], PRIMITIVES, 5);
                if (primitive < 0) fail(1, @"no primitive '%@'", w[8]);
                j.primitive = (MTLPrimitiveType)primitive;
                jobs[w[1]] = j;
            } else if ([kind isEqual:@"mesh"]) {
                if (![device supportsFamily:MTLGPUFamilyMetal3]) fail(4, @"the device has no mesh shaders");
                Job *j = [Job new];
                j.name = w[1];
                j.mesh = function(program(w[2]), w[3], w[1]);
                if (![w[5] isEqual:@"-"]) j.fragment = function(program(w[4]), w[5], w[1]);
                j.groups = MTLSizeMake(number(w[6]), number(w[7]), number(w[8]));
                j.threads = MTLSizeMake(number(w[9]), number(w[10]), number(w[11]));
                jobs[w[1]] = j;
            } else if ([kind isEqual:@"amplify"]) {
                Job *j = job(w[1]);
                if (!j.mesh) fail(1, @"'%@' has no mesh function", w[1]);
                j.object = function(program(w[2]), w[3], w[1]);
                j.objectThreads = MTLSizeMake(number(w[4]), number(w[5]), number(w[6]));
            } else if ([kind isEqual:@"attribute"]) {
                static const MTLVertexFormat KNOWN[] = {MTLVertexFormatFloat, MTLVertexFormatFloat2, MTLVertexFormatFloat3, MTLVertexFormatFloat4,
                    MTLVertexFormatInt, MTLVertexFormatInt2, MTLVertexFormatInt3, MTLVertexFormatInt4,
                    MTLVertexFormatUInt, MTLVertexFormatUInt2, MTLVertexFormatUInt3, MTLVertexFormatUInt4};
                Job *j = job(w[1]);
                if (!j.attributes) j.attributes = [MTLVertexDescriptor new];
                int format = position(w[3], VERTEX_FORMATS, 12);
                if (format < 0) fail(1, @"no vertex format '%@'", w[3]);
                NSUInteger from = number(w[4]);
                j.attributes.attributes[number(w[2])].format = KNOWN[format];
                j.attributes.attributes[number(w[2])].bufferIndex = from;
                j.attributes.attributes[number(w[2])].offset = number(w[5]);
                j.attributes.layouts[from].stride = number(w[6]);
            } else if ([kind isEqual:@"target"]) {
                if ([w[2] isEqual:@"depth"]) job(w[1]).depth = resource(w[3]);
                else job(w[1]).targets[@(number(w[2]))] = resource(w[3]);
            } else if ([kind isEqual:@"set"]) {
                const char *stage = strchr(STAGE_NAMES, w[2].UTF8String[0]);
                if (!stage || !*stage) fail(1, @"no stage '%@'", w[2]);
                Resource *r = resource(w[4]);
                int which = r.texture ? 1 : r.sampler ? 2 : 0;
                job(w[1])->bound[stage - STAGE_NAMES][which][@(number(w[3]))] = r;
            } else if ([kind isEqual:@"run"]) [job(w[1]) run:reachable];
            else if ([kind isEqual:@"reset"]) for (Resource *r in resources.allValues) [r reset];
            else if ([kind isEqual:@"bindings"]) [job(w[1]) print];
            else if ([kind isEqual:@"time"]) {
                Words *names = [w subarrayWithRange:NSMakeRange(3, w.count - 3)];
                NSMutableDictionary<NSString *, NSMutableString *> *times = [NSMutableDictionary new];
                double (^take)(NSString *, NSUInteger) = ^(NSString *name, NSUInteger repetitions) {
                    @autoreleasepool {
                        for (Resource *r in resources.allValues) [r reset];
                        job(name).times = repetitions;
                        return [job(name) run:reachable] / repetitions;
                    }
                };
                double shortest = INFINITY;
                // The first run wakes the GPU up, and the second one says how long the job is.
                for (NSString *name in names) take(name, 1);
                for (NSString *name in names) shortest = MIN(shortest, take(name, 1));
                NSUInteger repetitions = MIN(MAX(ceil(number(w[2]) / MAX(shortest, 0.1)), 1), 1000);
                for (NSUInteger round = 0; round < number(w[1]); round++) for (NSUInteger i = 0; i < names.count; i++) {
                    // Every job goes first equally often, so that the state in which one leaves the GPU favors none.
                    NSString *name = names[(i + round) % names.count];
                    if (!times[name]) times[name] = [NSMutableString new];
                    [times[name] appendFormat:@" %.3f", take(name, repetitions)];
                }
                for (NSString *name in names) printf("time %s%s\n", name.UTF8String, times[name].UTF8String);
            } else {
                NSData *bytes = [resource(w[1]) read];
                if (w.count > 2) {
                    if (![bytes writeToFile:w[2] atomically:NO]) fail(1, @"%@ cannot be written", w[2]);
                } else {
                    printf("%s ", w[1].UTF8String);
                    for (NSUInteger i = 0; i < bytes.length; i++) printf("%02x", ((const uint8_t *)bytes.bytes)[i]);
                    printf("\n");
                }
            }
            if (made) { made.name = w[1]; resources[w[1]] = made; }
        }
    }
    return 0;
}
