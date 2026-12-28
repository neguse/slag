// Compiles shaders with upstream's library and with slag's, and writes what each of them takes.
//
//     cost <target> <list> <rounds>
//
// `tools/cost.py` builds it and reads what it says.
// A line of the list has the path of a shader, its stage, its entry point and its options, with tabs between them.
// The first line that comes out is about the start: creating what upstream needs once, and a session of slag. Each further one is about the next shader.
// A line has the milliseconds that upstream and slag take, and the bytes that they take at most beyond what they have before.
// It is empty for a shader that one of the two does not compile.
// The milliseconds are the fewest of all rounds. The bytes are 0 unless `tools/heap.c` was loaded before this program, and then the milliseconds mean nothing.
// When one of the two ends the process, the last line on the standard error says with which shader, counted from 0.
#include <algorithm>
#include <array>
#include <chrono>
#include <cstdio>
#include <cstdlib>
#include <cstring>
#include <dlfcn.h>
#include <fstream>
#include <map>
#include <optional>
#include <slang-com-ptr.h>
#include <slang.h>
#include <sstream>
#include <string>
#include <vector>

extern "C" {
#include <slag.h>
}

struct Shader {
    std::string path, entry;
    int stage = 0;
    std::vector<std::string> folders;
    std::vector<std::pair<std::string, std::string>> defines;
    bool has_rows = false, evaluates_both = false;
};

struct Format {
    const char *name;
    SlangCompileTarget upstream;
    slag_format slag;
};
static const Format FORMATS[] = {
    {"spirv", SLANG_SPIRV, SLAG_SPIRV}, {"metal", SLANG_METAL, SLAG_METAL}, {"wgsl", SLANG_WGSL, SLAG_WGSL},
    {"hlsl", SLANG_HLSL, SLAG_HLSL},    {"glsl", SLANG_GLSL, SLAG_GLSL},
};

struct Stage {
    const char *name;
    SlangStage upstream;
    slag_stage slag;
};
static const Stage STAGES[] = {
    {"vertex", SLANG_STAGE_VERTEX, SLAG_STAGE_VERTEX},
    {"hull", SLANG_STAGE_HULL, SLAG_STAGE_HULL},
    {"domain", SLANG_STAGE_DOMAIN, SLAG_STAGE_DOMAIN},
    {"geometry", SLANG_STAGE_GEOMETRY, SLAG_STAGE_GEOMETRY},
    {"fragment", SLANG_STAGE_FRAGMENT, SLAG_STAGE_FRAGMENT},
    {"pixel", SLANG_STAGE_FRAGMENT, SLAG_STAGE_FRAGMENT},
    {"compute", SLANG_STAGE_COMPUTE, SLAG_STAGE_COMPUTE},
    {"raygeneration", SLANG_STAGE_RAY_GENERATION, SLAG_STAGE_RAY_GENERATION},
    {"intersection", SLANG_STAGE_INTERSECTION, SLAG_STAGE_INTERSECTION},
    {"anyhit", SLANG_STAGE_ANY_HIT, SLAG_STAGE_ANY_HIT},
    {"closesthit", SLANG_STAGE_CLOSEST_HIT, SLAG_STAGE_CLOSEST_HIT},
    {"miss", SLANG_STAGE_MISS, SLAG_STAGE_MISS},
    {"callable", SLANG_STAGE_CALLABLE, SLAG_STAGE_CALLABLE},
    {"mesh", SLANG_STAGE_MESH, SLAG_STAGE_MESH},
    {"amplification", SLANG_STAGE_AMPLIFICATION, SLAG_STAGE_AMPLIFICATION},
};

[[noreturn]] static void fail(const std::string &what) {
    fprintf(stderr, "%s\n", what.c_str());
    exit(1);
}

/// One of a table by its name.
template <typename T, size_t N> static size_t find(const T (&all)[N], const std::string &name) {
    for (size_t i = 0; i < N; i++) {
        if (name == all[i].name) return i;
    }
    fail("there is no '" + name + "'");
}

static std::vector<Shader> read_list(const char *path) {
    std::ifstream list(path);
    if (!list) fail(std::string("cannot read ") + path);
    std::vector<Shader> all;
    for (std::string line; std::getline(list, line);) {
        std::stringstream words(line);
        std::string stage, options;
        Shader s;
        std::getline(words, s.path, '\t');
        std::getline(words, stage, '\t');
        std::getline(words, s.entry, '\t');
        s.stage = int(find(STAGES, stage));
        for (std::string option; std::getline(words, option, '\t');) {
            const std::string kind = option.substr(0, 2), rest = option.substr(std::min<size_t>(2, option.size()));
            if (kind == "-I") {
                s.folders.push_back(rest);
            } else if (kind == "-D") {
                const size_t at = rest.find('=');
                s.defines.push_back({rest.substr(0, at), at == std::string::npos ? "1" : rest.substr(at + 1)});
            } else if (option == "-matrix-layout-row-major") {
                s.has_rows = true;
            } else if (option == "-disable-short-circuit") {
                s.evaluates_both = true;
            } else if (option != "-fvk-use-entrypoint-name") {
                // That one only chooses a name, which costs nothing.
                fail("cost.cpp does not know the option '" + option + "'");
            }
        }
        all.push_back(s);
    }
    return all;
}

/// The text of a file, if there is one.
static std::optional<std::string> read_file(const std::string &path) {
    std::ifstream file(path, std::ios::binary);
    if (!file) return {};
    std::stringstream text;
    text << file.rdbuf();
    return text.str();
}

/// Both do what a host does that compiles a single shader, and give the size of the code or 0.
struct Upstream {
    Slang::ComPtr<slang::IGlobalSession> global;
    const Format *format;

    explicit Upstream(const Format *format) : format(format) { slang::createGlobalSession(global.writeRef()); }

    size_t compile(const Shader &s) {
        slang::TargetDesc target = {};
        target.format = format->upstream;
        const std::string folder = s.path.substr(0, s.path.rfind('/'));
        std::vector<const char *> folders = {folder.c_str()};
        for (const auto &f : s.folders) folders.push_back(f.c_str());
        std::vector<slang::PreprocessorMacroDesc> defines;
        for (const auto &[name, value] : s.defines) defines.push_back({name.c_str(), value.c_str()});
        slang::CompilerOptionEntry both = {slang::CompilerOptionName::DisableShortCircuit};
        both.value.intValue0 = 1;
        slang::SessionDesc desc = {};
        desc.targets = &target;
        desc.targetCount = 1;
        desc.searchPaths = folders.data();
        desc.searchPathCount = SlangInt(folders.size());
        desc.preprocessorMacros = defines.data();
        desc.preprocessorMacroCount = SlangInt(defines.size());
        desc.defaultMatrixLayoutMode = s.has_rows ? SLANG_MATRIX_LAYOUT_ROW_MAJOR : SLANG_MATRIX_LAYOUT_COLUMN_MAJOR;
        desc.compilerOptionEntries = &both;
        desc.compilerOptionEntryCount = s.evaluates_both;
        Slang::ComPtr<slang::ISession> session;
        global->createSession(desc, session.writeRef());
        const std::string text = read_file(s.path).value_or("");
        Slang::ComPtr<slang::IBlob> messages, code;
        auto *module = session->loadModuleFromSourceString("shader", s.path.c_str(), text.c_str(), messages.writeRef());
        if (!module) return 0;
        Slang::ComPtr<slang::IEntryPoint> entry;
        module->findAndCheckEntryPoint(s.entry.c_str(), STAGES[s.stage].upstream, entry.writeRef(), messages.writeRef());
        if (!entry) return 0;
        slang::IComponentType *parts[] = {module, entry};
        Slang::ComPtr<slang::IComponentType> program, linked;
        session->createCompositeComponentType(parts, 2, program.writeRef(), messages.writeRef());
        if (program) program->link(linked.writeRef(), messages.writeRef());
        if (linked) linked->getEntryPointCode(0, 0, code.writeRef(), messages.writeRef());
        return code ? code->getBufferSize() : 0;
    }
};

static slag_str str(const std::string &s) { return {s.data(), s.size()}; }

struct Slag {
    const Format *format;

    static void start() {
        slag_session *session;
        slag_session_create(nullptr, &session);
        slag_session_destroy(session);
    }

    static void provide(slag_session *session, const std::string &path, const std::string &text) {
        const slag_bytes content = {text.data(), text.size()};
        slag_provide_source(session, str(path), str(""), content);
    }

    size_t compile(const Shader &s) {
        const slag_str file = str(s.path);
        slag_module_desc module = {sizeof module};
        module.files = &file;
        module.file_count = 1;
        slag_target_desc target = {sizeof target};
        target.format = format->slag;
        slag_entry_desc entry = {sizeof entry};
        entry.name = str(s.entry);
        entry.stage = STAGES[s.stage].slag;
        std::vector<slag_str> folders;
        for (const auto &f : s.folders) folders.push_back(str(f));
        std::vector<slag_define> defines;
        for (const auto &[name, value] : s.defines) defines.push_back({str(name), str(value)});
        slag_request request = {sizeof request};
        request.modules = &module;
        request.module_count = 1;
        request.targets = &target;
        request.target_count = 1;
        request.entries = &entry;
        request.entry_count = 1;
        request.search_paths = folders.data();
        request.search_path_count = folders.size();
        request.defines = defines.data();
        request.define_count = defines.size();
        request.matrix_order = s.has_rows ? SLAG_ROW_MAJOR : SLAG_COLUMN_MAJOR;
        request.evaluates_both_operands = s.evaluates_both;

        slag_session *session;
        slag_session_create(nullptr, &session);
        provide(session, s.path, read_file(s.path).value_or(""));
        slag_result *result;
        slag_status status;
        while ((status = slag_compile(session, &request, &result)) == SLAG_NEED_SOURCE) {
            const slag_missing *missing;
            for (size_t i = 0; (missing = slag_result_missing(result, i)); i++) {
                for (size_t k = 0; k < missing->candidate_count; k++) {
                    const std::string path = missing->candidates[k].data;
                    if (const auto text = read_file(path)) {
                        provide(session, path, *text);
                        break;
                    }
                    slag_provide_absent(session, str(path));
                }
            }
            slag_result_destroy(result);
        }
        const size_t size = status == SLAG_OK ? slag_result_code(result, 0, 0).size : 0;
        slag_result_destroy(result);
        slag_session_destroy(session);
        return size;
    }
};

/// What something takes.
struct Cost {
    double time = 1e30;
    long bytes = 0;
    bool is_known = true;

    template <typename F> void measure(F work) {
        static const auto mark = reinterpret_cast<long (*)()>(dlsym(RTLD_DEFAULT, "heap_mark"));
        static const auto peak = reinterpret_cast<long (*)()>(dlsym(RTLD_DEFAULT, "heap_peak"));
        const long before = mark ? mark() : 0;
        const auto start = std::chrono::steady_clock::now();
        is_known &= work();
        const std::chrono::duration<double, std::milli> took = std::chrono::steady_clock::now() - start;
        time = std::min(time, took.count());
        bytes = std::max(bytes, mark ? peak() - before : 0);
    }
};

static void tell(const Cost &upstream, const Cost &slag) {
    if (upstream.is_known && slag.is_known) printf("%f %f %ld %ld", upstream.time, slag.time, upstream.bytes, slag.bytes);
    printf("\n");
}

int main(int count, char **words) {
    if (count != 4) fail("usage: cost <target> <list> <rounds>");
    const Format *format = &FORMATS[find(FORMATS, words[1])];
    const std::vector<Shader> all = read_list(words[2]);
    const int rounds = atoi(words[3]);

    Cost starts[2];
    std::optional<Upstream> upstream;
    starts[0].measure([&] { return upstream.emplace(format).global != nullptr; });
    Slag slag = {format};
    // A host can make many of them, and each has to be as light as the first one.
    for (int i = 0; i < 10; i++) starts[1].measure([] { return Slag::start(), true; });
    tell(starts[0], starts[1]);

    std::vector<std::array<Cost, 2>> costs(all.size());
    for (int round = 0; round < rounds; round++) {
        for (size_t i = 0; i < all.size(); i++) {
            // They take turns, so that whatever else the machine does slows down both.
            if (round == 0) fprintf(stderr, "upstream %zu\n", i);
            costs[i][0].measure([&] { return upstream->compile(all[i]) != 0; });
            if (round == 0) fprintf(stderr, "slag %zu\n", i);
            costs[i][1].measure([&] { return slag.compile(all[i]) != 0; });
        }
    }
    for (const auto &[theirs, ours] : costs) tell(theirs, ours);
}
