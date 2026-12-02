cmake_minimum_required(VERSION 3.24)
project(FirstWindow LANGUAGES CXX RC)

add_subdirectory(sdk/cpp)
add_executable(FirstWindow main.cpp views.rc)
set_property(SOURCE views.rc PROPERTY OBJECT_DEPENDS
    "${CMAKE_CURRENT_SOURCE_DIR}/Views/MainView.html;${CMAKE_CURRENT_SOURCE_DIR}/Views/MainView.css")
target_compile_options(FirstWindow PRIVATE "$<$<COMPILE_LANGUAGE:CXX>:/utf-8>")
target_link_libraries(FirstWindow PRIVATE Domleaf::Cpp)
add_custom_command(TARGET FirstWindow POST_BUILD
    COMMAND "${CMAKE_COMMAND}" -E copy_if_different
        $<TARGET_RUNTIME_DLLS:FirstWindow> $<TARGET_FILE_DIR:FirstWindow>
    COMMAND_EXPAND_LISTS)