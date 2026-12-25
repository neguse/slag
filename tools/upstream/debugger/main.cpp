// Runs SPIR-V in the debugger that is part of upstream's sources, and follows a list of commands.
//
//     spirv-debug MODULE.spv COMMANDS
//
// The commands and what they print are those of upstream's test lines `SPVDB_DEBUGGER`, because the rules of these tests are about that text.
// A command that does not work ends the program with the exit code 1.

#include "api/spvdb.h"
#include "api/spvdb_session.h"

#include <cstring>
#include <fstream>
#include <iostream>
#include <iterator>
#include <map>
#include <sstream>
#include <stdexcept>

#include <spirv/unified1/spirv.h>

using spvdb::StopReason;
using spvdb::Value;

namespace
{

template<typename T>
T need(spvdb::Result<T> result)
{
    if (!result)
        throw std::runtime_error(result.error().message);
    return std::move(*result);
}

void need(spvdb::Result<void> result)
{
    if (!result)
        throw std::runtime_error(result.error().message);
}

std::ostream& operator<<(std::ostream& out, const Value& value)
{
    switch (value.kind)
    {
    case Value::Kind::Bool: return out << (value.scalar.b ? "true" : "false");
    case Value::Kind::Int32: return out << value.scalar.i32;
    case Value::Kind::UInt32: return out << value.scalar.u32;
    case Value::Kind::Int64: return out << value.scalar.i64;
    case Value::Kind::UInt64: return out << value.scalar.u64;
    case Value::Kind::Float32: return out << value.scalar.f32;
    case Value::Kind::Float64: return out << value.scalar.f64;
    case Value::Kind::Pointer: return out << "<complex>";
    case Value::Kind::Composite: break;
    }
    const auto& names = value.member_names;
    const bool is_struct = !names.empty() && names.size() == value.elements.size();
    out << (is_struct ? "{" : "(");
    for (size_t i = 0; i < value.elements.size(); ++i)
    {
        out << (i ? ", " : "");
        if (is_struct && !names[i].empty())
            out << names[i] << "=";
        out << value.elements[i];
    }
    return out << (is_struct ? "}" : ")");
}

const char* name_of(StopReason reason)
{
    switch (reason)
    {
    case StopReason::Breakpoint: return "Breakpoint";
    case StopReason::Step: return "Step";
    case StopReason::EntryReached: return "EntryReached";
    case StopReason::EntryFinished: return "EntryFinished";
    case StopReason::Panic: return "Panic";
    }
    return "Unknown";
}

// The rest of a line, without the spaces in front of it.
std::string rest_of(std::istream& words)
{
    std::string rest;
    std::getline(words >> std::ws, rest);
    return rest;
}

template<typename T>
T read(std::istream& words, const char* what)
{
    T value;
    if (!(words >> value))
        throw std::runtime_error(std::string("missing ") + what);
    return value;
}

// One number, or a vector of numbers that are all of the same type.
Value read_numbers(std::istream& words)
{
    const auto rest = rest_of(words);
    const bool has_fractions = rest.find('.') != std::string::npos;
    std::istringstream all(rest);
    std::vector<Value> parts;
    for (std::string word; all >> word;)
    {
        parts.push_back(
            has_fractions ? Value::make_f32(std::stof(word))
                          : Value::make_u32(static_cast<uint32_t>(std::stoul(word))));
    }
    if (parts.empty())
        throw std::runtime_error("missing value");
    return parts.size() == 1 ? parts[0] : Value::make_composite(std::move(parts));
}

class Debugger
{
public:
    explicit Debugger(const std::string& path)
        : m_module(need(spvdb::load_module_from_file(path)))
    {
    }

    void follow(const std::string& line)
    {
        std::istringstream words(line);
        std::string command;
        if (!(words >> command))
            return;
        if (command == "entry")
        {
            m_entry = read<std::string>(words, "name");
            m_session.reset();
            return;
        }
        auto& session = open();
        if (command == "descriptor")
        {
            const auto set = read<uint32_t>(words, "set");
            const auto binding = read<uint32_t>(words, "binding");
            need(spvdb::set_descriptor_json(session, set, binding, rest_of(words)));
        }
        else if (command == "inputloc")
        {
            const auto location = read<uint32_t>(words, "location");
            need(spvdb::set_input_location_json(session, location, rest_of(words)));
        }
        else if (command == "builtin")
            set_builtin(session, words);
        else if (command == "break")
        {
            const auto file = read<std::string>(words, "file");
            need(spvdb::set_breakpoint(session, file, read<uint32_t>(words, "line")));
        }
        else if (command == "run" || command == "continue")
            stopped(session, spvdb::run(session));
        else if (command == "step")
            stopped(session, spvdb::step(session));
        else if (command == "stepi")
            stopped(session, spvdb::step_instruction(session));
        else if (command == "next")
            stopped(session, spvdb::step_over(session));
        else if (command == "finish")
            stopped(session, spvdb::step_out(session));
        else if (command == "print")
        {
            const auto found = need(spvdb::evaluate_variable(session, read<std::string>(words, "name")));
            std::cout << "print: " << found.name << " = " << found.value << "\n";
        }
        else if (command == "location")
        {
            const auto at = spvdb::current_location(session);
            std::cout << "location: " << at.file << ":" << at.line << "\n";
        }
        else if (command == "locals")
            variables("local", spvdb::local_variables(session));
        else if (command == "outputs")
            variables("output", spvdb::output_variables(session));
        else if (command == "backtrace")
            backtrace(session);
        else if (command == "read")
        {
            const auto set = read<uint32_t>(words, "set");
            read_buffer(session, set, read<uint32_t>(words, "binding"));
        }
        else
            throw std::runtime_error("unknown command");
    }

private:
    spvdb::Session& open()
    {
        if (!m_session)
            m_session = need(spvdb::create_session(m_module, m_entry));
        return *m_session;
    }

    static void set_builtin(spvdb::Session& session, std::istream& words)
    {
        static const std::map<std::string, uint32_t> known = {
            {"GlobalInvocationID", SpvBuiltInGlobalInvocationId},
            {"LocalInvocationID", SpvBuiltInLocalInvocationId},
            {"LocalInvocationIndex", SpvBuiltInLocalInvocationIndex},
            {"WorkgroupID", SpvBuiltInWorkgroupId},
            {"NumWorkgroups", SpvBuiltInNumWorkgroups},
            {"VertexIndex", SpvBuiltInVertexIndex},
            {"InstanceIndex", SpvBuiltInInstanceIndex},
            {"FragCoord", SpvBuiltInFragCoord},
            {"FrontFacing", SpvBuiltInFrontFacing},
        };
        const auto found = known.find(read<std::string>(words, "name"));
        if (found == known.end())
            throw std::runtime_error("unknown built-in value");
        need(spvdb::set_builtin(session, found->second, read_numbers(words)));
    }

    static void stopped(spvdb::Session& session, StopReason reason)
    {
        std::cout << "stopped: " << name_of(reason);
        if (reason == StopReason::Panic)
            std::cout << ": " << spvdb::panic_message(session);
        std::cout << "\n";
    }

    static void variables(const char* kind, const std::vector<spvdb::LocalVar>& all)
    {
        for (const auto& variable : all)
            std::cout << kind << ": " << variable.name << " = " << variable.value << "\n";
        if (all.empty())
            std::cout << kind << "s: (none)\n";
    }

    static void backtrace(spvdb::Session& session)
    {
        const auto frames = spvdb::backtrace(session);
        for (size_t i = 0; i < frames.size(); ++i)
        {
            const auto& [name, at] = frames[i];
            std::cout << "frame[" << i << "]: " << name << " at " << at.file << ":" << at.line << "\n";
        }
        if (frames.empty())
            std::cout << "backtrace: (empty)\n";
    }

    static void read_buffer(spvdb::Session& session, uint32_t set, uint32_t binding)
    {
        const auto bytes = need(spvdb::read_descriptor(session, set, binding));
        std::cout << "read[" << set << "][" << binding << "]: [";
        for (size_t at = 0; at + sizeof(uint32_t) <= bytes.size(); at += sizeof(uint32_t))
        {
            uint32_t word;
            std::memcpy(&word, bytes.data() + at, sizeof(word));
            std::cout << (at ? ", " : "") << word;
        }
        std::cout << "]\n";
    }

    std::shared_ptr<spvdb::Module> m_module;
    std::unique_ptr<spvdb::Session> m_session;
    std::string m_entry = "main";
};

} // namespace

int main(int count, char** words)
{
    if (count != 3)
    {
        std::cerr << "usage: spirv-debug MODULE.spv COMMANDS\n";
        return 2;
    }
    std::string line = "load";
    try
    {
        Debugger debugger(words[1]);
        std::ifstream commands(words[2]);
        if (!commands)
            throw std::runtime_error("cannot read the commands");
        while (std::getline(commands, line))
            debugger.follow(line);
    }
    catch (const std::exception& error)
    {
        std::cout.flush();
        std::cerr << line << ": " << error.what() << "\n";
        return 1;
    }
    return 0;
}
