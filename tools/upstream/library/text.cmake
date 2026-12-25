# Adds the program `library-text` to upstream's own build, which knows the flags and the headers that it generates.
# CMake reads this file at upstream's `project`, and the target can only be made when all others are there.

set(library_text_folder "${CMAKE_CURRENT_LIST_DIR}")

function(add_library_text)
    set(source "${slang_SOURCE_DIR}/source")
    add_executable(
        library-text
        "${library_text_folder}/main.cpp"
        "${source}/slang/slang-core-module.cpp"
        "${source}/slang/slang-core-module-textures.cpp"
        $<TARGET_OBJECTS:slang-embedded-core-module-source>
    )
    target_compile_features(library-text PRIVATE cxx_std_20)
    target_include_directories(
        library-text
        PRIVATE "${slang_SOURCE_DIR}/include" "${source}" "${source}/slang"
    )
    target_link_libraries(
        library-text
        PRIVATE
            core
            slang-capability-defs
            slang-fiddle-output
            SPIRV-Headers::SPIRV-Headers
    )
endfunction()

cmake_language(DEFER DIRECTORY "${CMAKE_SOURCE_DIR}" CALL add_library_text)
