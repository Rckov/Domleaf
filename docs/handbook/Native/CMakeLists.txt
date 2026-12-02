cmake_minimum_required(VERSION 3.24)
project(HandbookExample LANGUAGES CXX RC)

add_subdirectory("../../../hosts/cpp" domleaf-cpp)

file(GLOB example_resources CONFIGURE_DEPENDS
    "${CMAKE_CURRENT_SOURCE_DIR}/../Examples/*/Demo.html"
    "${CMAKE_CURRENT_SOURCE_DIR}/../Examples/*/Demos.css")
set_property(SOURCE views.rc PROPERTY OBJECT_DEPENDS
    "${example_resources};${CMAKE_CURRENT_SOURCE_DIR}/../Views/Demos.css")

add_executable(HandbookExample main.cpp views.rc)
target_compile_options(HandbookExample PRIVATE "$<$<COMPILE_LANGUAGE:CXX>:/W4;/utf-8;/permissive->")
target_link_libraries(HandbookExample PRIVATE Domleaf::Cpp)

add_custom_command(TARGET HandbookExample POST_BUILD
    COMMAND "${CMAKE_COMMAND}" -E copy_if_different
        $<TARGET_RUNTIME_DLLS:HandbookExample> $<TARGET_FILE_DIR:HandbookExample>
    COMMAND_EXPAND_LISTS)
