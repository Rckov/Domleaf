cmake_minimum_required(VERSION 3.24)

get_filename_component(DOMLEAF_ROOT "../.." ABSOLUTE BASE_DIR "${CMAKE_CURRENT_SOURCE_DIR}")
file(STRINGS "${DOMLEAF_ROOT}/Cargo.toml" domleaf_version REGEX "^version = \"[0-9]+[.][0-9]+[.][0-9]+\"$")
string(REGEX MATCH "[0-9]+[.][0-9]+[.][0-9]+" DOMLEAF_VERSION "${domleaf_version}")
project(DomleafCpp VERSION "${DOMLEAF_VERSION}" LANGUAGES CXX)

if(NOT WIN32 OR NOT MSVC OR NOT CMAKE_SIZEOF_VOID_P EQUAL 8 OR NOT MSVC_CXX_ARCHITECTURE_ID STREQUAL "x64")
    message(FATAL_ERROR "The Domleaf C++ host requires an MSVC-compatible Windows x64 toolchain.")
endif()

include(GNUInstallDirs)
include(CMakePackageConfigHelpers)

set(DOMLEAF_NATIVE_DIR "${DOMLEAF_ROOT}/target/release" CACHE PATH "Directory containing the Domleaf DLL and import library")
if(NOT EXISTS "${DOMLEAF_NATIVE_DIR}/domleafnative.dll" OR NOT EXISTS "${DOMLEAF_NATIVE_DIR}/domleafnative.dll.lib")
    message(FATAL_ERROR "Build domleaf-native or set DOMLEAF_NATIVE_DIR to its Windows x64 artifacts.")
endif()

add_library(domleaf_native SHARED IMPORTED GLOBAL)
set_target_properties(domleaf_native PROPERTIES
    IMPORTED_LOCATION "${DOMLEAF_NATIVE_DIR}/domleafnative.dll"
    IMPORTED_IMPLIB "${DOMLEAF_NATIVE_DIR}/domleafnative.dll.lib")

add_library(domleaf_cpp STATIC src/application.cpp src/model.cpp src/property_model.cpp)
add_library(Domleaf::Cpp ALIAS domleaf_cpp)
target_compile_features(domleaf_cpp PUBLIC cxx_std_20)
target_compile_definitions(domleaf_cpp PRIVATE NOMINMAX WIN32_LEAN_AND_MEAN)
target_compile_options(domleaf_cpp PRIVATE /W4 /permissive- /utf-8)
target_include_directories(domleaf_cpp
    PUBLIC
        "$<BUILD_INTERFACE:${CMAKE_CURRENT_SOURCE_DIR}/include>"
        "$<INSTALL_INTERFACE:${CMAKE_INSTALL_INCLUDEDIR}>"
    PRIVATE "${DOMLEAF_ROOT}/native/include")
target_link_libraries(domleaf_cpp PRIVATE
    "$<BUILD_INTERFACE:domleaf_native>"
    "$<INSTALL_INTERFACE:Domleaf::Native>"
    ole32)
set_target_properties(domleaf_cpp PROPERTIES EXPORT_NAME Cpp DEBUG_POSTFIX d)

set(domleaf_package_dir "${CMAKE_INSTALL_DATAROOTDIR}/domleaf")
configure_package_config_file(DomleafConfig.cmake.in "${CMAKE_CURRENT_BINARY_DIR}/DomleafConfig.cmake"
    INSTALL_DESTINATION "${domleaf_package_dir}"
    PATH_VARS CMAKE_INSTALL_BINDIR CMAKE_INSTALL_LIBDIR)
write_basic_package_version_file("${CMAKE_CURRENT_BINARY_DIR}/DomleafConfigVersion.cmake"
    COMPATIBILITY ExactVersion)

install(TARGETS domleaf_cpp EXPORT DomleafTargets ARCHIVE DESTINATION "${CMAKE_INSTALL_LIBDIR}")
install(DIRECTORY include/ DESTINATION "${CMAKE_INSTALL_INCLUDEDIR}")
install(FILES "${DOMLEAF_ROOT}/native/include/domleaf.h" DESTINATION "${CMAKE_INSTALL_INCLUDEDIR}")
install(IMPORTED_RUNTIME_ARTIFACTS domleaf_native RUNTIME DESTINATION "${CMAKE_INSTALL_BINDIR}")
install(FILES "${DOMLEAF_NATIVE_DIR}/domleafnative.dll.lib" DESTINATION "${CMAKE_INSTALL_LIBDIR}")
install(FILES "${DOMLEAF_ROOT}/LICENSE" "${DOMLEAF_ROOT}/NOTICE"
    "${DOMLEAF_NATIVE_DIR}/THIRD-PARTY-LICENSES.txt" DESTINATION "${domleaf_package_dir}")
install(EXPORT DomleafTargets NAMESPACE Domleaf:: DESTINATION "${domleaf_package_dir}")
install(FILES "${CMAKE_CURRENT_BINARY_DIR}/DomleafConfig.cmake"
    "${CMAKE_CURRENT_BINARY_DIR}/DomleafConfigVersion.cmake" DESTINATION "${domleaf_package_dir}")