// Compiles a shader inside of an application for macOS or iOS, and runs it on the GPU.
//
//     python3 tools/package.py --out out
//     swiftc -I out/slag.xcframework/macos-arm64/Headers examples/metal.swift out/slag.xcframework/macos-arm64/libslag.a -o metal
//     ./metal
import Metal
import slag

let source = """
    RWStructuredBuffer<float> values;

    [shader("compute")]
    [numthreads(4, 1, 1)]
    void scale(uint3 id : SV_DispatchThreadID)
    {
        values[id.x] = values[id.x] * 10 + 0.5;
    }
    """

struct Mistakes: Error, CustomStringConvertible {
    var description: String
}

/// Gives the shader in the language of Metal.
func compile(_ source: String) throws -> String {
    var session: OpaquePointer?
    slag_session_create(nil, &session)
    defer { slag_session_destroy(session) }
    // What Swift gives to C lives as long as the closure that gets it.
    return try "scale.slang".withCString { path in
        var file = slag_text(path)
        _ = source.withCString { text in
            slag_provide_source(session, file, slag_str(), slag_bytes(data: text, size: strlen(text)))
        }
        return try withUnsafePointer(to: &file) { files in
            var module = slag_module_desc()
            module.size = MemoryLayout.size(ofValue: module)
            module.files = files
            module.file_count = 1
            var target = slag_target_desc()
            target.size = MemoryLayout.size(ofValue: target)
            target.format = SLAG_METAL
            return try withUnsafePointer(to: &module) { modules in
                try withUnsafePointer(to: &target) { targets in
                    var request = slag_request()
                    request.size = MemoryLayout.size(ofValue: request)
                    request.modules = modules
                    request.module_count = 1
                    request.targets = targets
                    request.target_count = 1
                    // The shader needs no other file.
                    request.is_complete = SLAG_TRUE
                    return try code(session, &request)
                }
            }
        }
    }
}

func code(_ session: OpaquePointer?, _ request: UnsafePointer<slag_request>) throws -> String {
    var result: OpaquePointer?
    let status = slag_compile(session, request, &result)
    defer { slag_result_destroy(result) }
    guard status == SLAG_OK else {
        var mistakes = Mistakes(description: "")
        for i in 0... {
            guard let message = slag_result_message(result, i) else { break }
            mistakes.description += String(cString: message.pointee.page.data)
        }
        throw mistakes
    }
    let bytes = slag_result_code(result, 0, 0)
    return String(decoding: UnsafeRawBufferPointer(start: bytes.data, count: bytes.size), as: UTF8.self)
}

let device = MTLCreateSystemDefaultDevice()!
let library = try device.makeLibrary(source: compile(source), options: nil)
let pipeline = try device.makeComputePipelineState(function: library.makeFunction(name: "scale")!)
let values: [Float] = [1, 2, 3, 4]
let buffer = device.makeBuffer(bytes: values, length: 16)!
let commands = device.makeCommandQueue()!.makeCommandBuffer()!
let encoder = commands.makeComputeCommandEncoder()!
encoder.setComputePipelineState(pipeline)
encoder.setBuffer(buffer, offset: 0, index: 0)
encoder.dispatchThreadgroups(MTLSizeMake(1, 1, 1), threadsPerThreadgroup: MTLSizeMake(4, 1, 1))
encoder.endEncoding()
commands.commit()
commands.waitUntilCompleted()
let results = buffer.contents().bindMemory(to: Float.self, capacity: 4)
for i in 0..<4 { print(results[i]) }
