// Compiles MSL files with the compiler of the operating system, for machines without the Metal toolchain.
//
//     clang -fobjc-arc -framework Foundation -framework Metal tools/metal-check.m -o metal-check
//     metal-check [-pipelines] <file.metal> ...
//
// With `-pipelines` every compute function also becomes a pipeline state, which runs the back end of the driver.
// The exit code is 1 when a file is rejected, and 2 on a machine without a Metal device.
#import <Foundation/Foundation.h>
#import <Metal/Metal.h>

int main(int argc, char **argv) {
    @autoreleasepool {
        id<MTLDevice> device = MTLCreateSystemDefaultDevice();
        if (!device) { fprintf(stderr, "no Metal device\n"); return 2; }
        BOOL pipelines = NO; int bad = 0, n = 0;
        for (int i = 1; i < argc; i++) {
            if (!strcmp(argv[i], "-pipelines")) { pipelines = YES; continue; }
            n++;
            NSError *error = nil;
            NSString *source = [NSString stringWithContentsOfFile:@(argv[i]) encoding:NSUTF8StringEncoding error:&error];
            if (!source) { printf("%s: cannot be read\n", argv[i]); bad++; continue; }
            MTLCompileOptions *options = [MTLCompileOptions new];
            options.languageVersion = MTLLanguageVersion3_2;
            id<MTLLibrary> library = [device newLibraryWithSource:source options:options error:&error];
            if (!library) {
                printf("%s: %s\n", argv[i], error.localizedDescription.UTF8String); bad++; continue;
            }
            if (pipelines) for (NSString *name in library.functionNames) {
                id<MTLFunction> f = [library newFunctionWithName:name];
                if (!f || f.functionType != MTLFunctionTypeKernel) continue;
                NSError *e = nil;
                if (![device newComputePipelineStateWithFunction:f error:&e]) {
                    printf("%s: %s: %s\n", argv[i], name.UTF8String, e.localizedDescription.UTF8String); bad++;
                }
            }
            if (error) printf("%s: warnings: %s\n", argv[i], error.localizedDescription.UTF8String);
        }
        printf("%d of %d files compile\n", n - bad < 0 ? 0 : n - bad, n);
        return bad ? 1 : 0;
    }
}
