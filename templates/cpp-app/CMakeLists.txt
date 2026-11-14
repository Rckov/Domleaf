cmake_minimum_required(VERSION 3.24)

project(DomleafApp LANGUAGES CXX RC)

if(NOT WIN32 OR NOT MSVC OR NOT CMAKE_SIZEOF_VOID_P EQUAL 8)
    message(FATAL_ERROR "DomleafApp requires a Windows x64 MSVC-compatible toolchain.")
endif()

find_package(Domleaf CONFIG REQUIRED)

add_executable(DomleafApp WIN32 DomleafApp.ico main.cpp views.rc)
target_compile_features(DomleafApp PRIVATE cxx_std_20)
target_compile_definitions(DomleafApp PRIVATE NOMINMAX UNICODE WIN32_LEAN_AND_MEAN _UNICODE)
target_compile_options(DomleafApp PRIVATE /W4 /permissive- /utf-8)
target_link_libraries(DomleafApp PRIVATE Domleaf::Cpp user32)

add_custom_command(TARGET DomleafApp POST_BUILD
    COMMAND "${CMAKE_COMMAND}" -E copy_if_different
        $<TARGET_RUNTIME_DLLS:DomleafApp>
        $<TARGET_FILE_DIR:DomleafApp>
    COMMAND_EXPAND_LISTS)