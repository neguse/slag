# Builds the validator for SPIR-V and the compiler for GLSL that are part of upstream's sources, which `UPSTREAM` names.
cmake_minimum_required(VERSION 3.22)
project(validators LANGUAGES C CXX)

set(SPIRV-Headers_SOURCE_DIR "${UPSTREAM}/external/spirv-headers")
set(SPIRV_SKIP_TESTS ON)
set(SPIRV_WERROR OFF)
add_subdirectory("${UPSTREAM}/external/spirv-tools" spirv-tools EXCLUDE_FROM_ALL)

# Only the front end is of interest, not how small its SPIR-V becomes.
set(ENABLE_OPT OFF)
set(ENABLE_HLSL OFF)
set(GLSLANG_TESTS OFF)
add_subdirectory("${UPSTREAM}/external/glslang" glslang EXCLUDE_FROM_ALL)

add_custom_target(validators DEPENDS spirv-val spirv-dis glslang-standalone)
