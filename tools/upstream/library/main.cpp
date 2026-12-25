// Writes the text of upstream's core library into a folder.
//
// Upstream's library is a function in C++ that prints Slang.
// Everything else of the compiler is left out, because to build all of it takes many minutes.

#include "slang-compiler.h"
#include "slang/ir/slang-ir-util.h"

#include <cstdio>
#include <string>

namespace Slang
{
// The only thing that the function needs from the rest of the compiler.
IROp getTypeStyle(BaseType type)
{
    switch (type)
    {
    case BaseType::Void:
        return kIROp_VoidType;
    case BaseType::Bool:
        return kIROp_BoolType;
    case BaseType::Half:
    case BaseType::Float:
    case BaseType::Double:
        return kIROp_FloatType;
    default:
        return kIROp_IntType;
    }
}
} // namespace Slang

static bool write(std::string const& path, ISlangBlob* text)
{
    FILE* file = text ? fopen(path.c_str(), "wb") : nullptr;
    if (!file)
        return false;
    size_t size = text->getBufferSize();
    bool isWritten = fwrite(text->getBufferPointer(), 1, size, file) == size;
    return fclose(file) == 0 && isWritten;
}

int main(int count, char** words)
{
    if (count != 2)
    {
        fprintf(stderr, "usage: library-text FOLDER\n");
        return 2;
    }
    // To create a session takes the whole compiler.
    // These functions only keep their text in it, and empty memory is enough for that.
    alignas(Slang::Session) static char memory[sizeof(Slang::Session)] = {};
    auto session = reinterpret_cast<Slang::Session*>(memory);
    std::string folder = words[1];
    bool isWritten = write(folder + "/core.slang", session->getCoreLibraryCode()) &&
                     write(folder + "/hlsl.slang", session->getHLSLLibraryCode()) &&
                     write(folder + "/diff.slang", session->getAutodiffLibraryCode()) &&
                     write(folder + "/glsl.slang", session->getGLSLLibraryCode());
    if (!isWritten)
        fprintf(stderr, "cannot write to %s\n", folder.c_str());
    return isWritten ? 0 : 1;
}
