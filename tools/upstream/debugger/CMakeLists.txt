# Builds the debugger for SPIR-V that is part of upstream's sources, which `UPSTREAM` names, with a program that follows commands.
cmake_minimum_required(VERSION 3.20)
project(spirv-debug LANGUAGES CXX)
set(CMAKE_CXX_STANDARD 20)
set(CMAKE_CXX_STANDARD_REQUIRED ON)

# Nothing else here has the code that reads pictures.
set(SPVDB_PARENT_PROVIDES_STB_IMAGE FALSE)
add_subdirectory("${UPSTREAM}/tools/spvdb" spvdb EXCLUDE_FROM_ALL)

add_executable(spirv-debug main.cpp)
target_link_libraries(spirv-debug PRIVATE spvdb)
