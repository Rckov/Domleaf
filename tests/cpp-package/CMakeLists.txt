cmake_minimum_required(VERSION 3.24)

project(DomleafPackageTest LANGUAGES CXX)

enable_testing()
find_package(Domleaf CONFIG REQUIRED)

add_executable(domleaf_package_test main.cpp)
target_compile_features(domleaf_package_test PRIVATE cxx_std_20)
target_link_libraries(domleaf_package_test PRIVATE Domleaf::Cpp)

add_custom_command(TARGET domleaf_package_test POST_BUILD
    COMMAND "${CMAKE_COMMAND}" -E copy_if_different
        $<TARGET_RUNTIME_DLLS:domleaf_package_test>
        $<TARGET_FILE_DIR:domleaf_package_test>
    COMMAND_EXPAND_LISTS)

add_test(NAME domleaf_package_abi COMMAND domleaf_package_test)