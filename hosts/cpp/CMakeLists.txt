cmake_minimum_required(VERSION 3.24)

if(EXISTS "${CMAKE_CURRENT_SOURCE_DIR}/../domleaf-native.json")
    get_filename_component(DOMLEAF_ROOT ".." ABSOLUTE BASE_DIR "${CMAKE_CURRENT_SOURCE_DIR}")
    file(READ "${DOMLEAF_ROOT}/domleaf-native.json" domleaf_metadata)
    string(JSON DOMLEAF_VERSION GET "${domleaf_metadata}" version)
    set(DOMLEAF_NATIVE_DIR "${DOMLEAF_ROOT}/bin")
    set(domleaf_import_library "${DOMLEAF_ROOT}/lib/Domleaf.dll.lib")
    set(domleaf_native_include "${DOMLEAF_ROOT}/include")
    set(domleaf_licenses "${DOMLEAF_ROOT}/licenses/THIRD-PARTY-LICENSES.txt")
else()
    get_filename_component(DOMLEAF_ROOT "../.." ABSOLUTE BASE_DIR "${CMAKE_CURRENT_SOURCE_DIR}")
    set_property(DIRECTORY APPEND PROPERTY CMAKE_CONFIGURE_DEPENDS "${DOMLEAF_ROOT}/Cargo.toml")
    file(READ "${DOMLEAF_ROOT}/Cargo.toml" domleaf_manifest)
    if(NOT domleaf_manifest MATCHES "\\[workspace\\.package\\][^[]*\n[ \t]*version[ \t]*=[ \t]*\"([^\"]+)\"")
        message(FATAL_ERROR "Missing [workspace.package] version in Cargo.toml")
    endif()
    set(DOMLEAF_VERSION "${CMAKE_MATCH_1}")
    set(DOMLEAF_NATIVE_DIR "${DOMLEAF_ROOT}/target/release" CACHE PATH "Directory containing the Domleaf DLL and import library")
    set(domleaf_import_library "${DOMLEAF_NATIVE_DIR}/Domleaf.dll.lib")
    set(domleaf_native_include "${DOMLEAF_ROOT}/native/include")
    set(domleaf_licenses "${DOMLEAF_NATIVE_DIR}/THIRD-PARTY-LICENSES.txt")
endif()
project(DomleafCpp VERSION "${DOMLEAF_VERSION}" LANGUAGES CXX)

if(NOT CMAKE_SYSTEM_NAME STREQUAL "Windows" OR NOT MSVC OR NOT CMAKE_SIZEOF_VOID_P EQUAL 8 OR NOT MSVC_CXX_ARCHITECTURE_ID STREQUAL "x64")
    message(FATAL_ERROR "The Domleaf C++ host requires an MSVC-compatible Windows x64 toolchain.")
endif()

if(DEFINED CMAKE_MSVC_RUNTIME_LIBRARY AND NOT CMAKE_MSVC_RUNTIME_LIBRARY MATCHES "DLL$")
    message(FATAL_ERROR "The Domleaf C++ host requires the dynamic MSVC CRT.")
endif()

include(GNUInstallDirs)
include(CMakePackageConfigHelpers)

if(NOT EXISTS "${DOMLEAF_NATIVE_DIR}/Domleaf.dll" OR NOT EXISTS "${domleaf_import_library}")
    message(FATAL_ERROR "Build domleaf-native or set DOMLEAF_NATIVE_DIR to its Windows x64 artifacts.")
endif()

add_library(domleaf_native SHARED IMPORTED GLOBAL)
set_target_properties(domleaf_native PROPERTIES
    IMPORTED_LOCATION "${DOMLEAF_NATIVE_DIR}/Domleaf.dll"
    IMPORTED_IMPLIB "${domleaf_import_library}")

add_library(domleaf_cpp SHARED src/application.cpp src/dom.cpp src/model.cpp src/observable_model.cpp)
add_library(Domleaf::Cpp ALIAS domleaf_cpp)
target_compile_features(domleaf_cpp PUBLIC cxx_std_20)
target_compile_definitions(domleaf_cpp PRIVATE DOMLEAF_HOST_EXPORTS NOMINMAX WIN32_LEAN_AND_MEAN)
target_compile_options(domleaf_cpp PRIVATE /W4 /permissive- /utf-8)
target_include_directories(domleaf_cpp
    PUBLIC
        "$<BUILD_INTERFACE:${CMAKE_CURRENT_SOURCE_DIR}/include>"
        "$<INSTALL_INTERFACE:${CMAKE_INSTALL_INCLUDEDIR}>"
    PRIVATE "${domleaf_native_include}")
target_link_libraries(domleaf_cpp
    PUBLIC "$<BUILD_INTERFACE:domleaf_native>" "$<INSTALL_INTERFACE:Domleaf::Native>")
if(WIN32)
    target_sources(domleaf_cpp PRIVATE src/platform/windows/bootstrap.cpp)
    target_link_libraries(domleaf_cpp PRIVATE ole32 delayimp)
    target_link_options(domleaf_cpp PRIVATE /DELAYLOAD:Domleaf.dll)
endif()
set_target_properties(domleaf_cpp PROPERTIES EXPORT_NAME Cpp OUTPUT_NAME Domleaf.Host)

option(DOMLEAF_BUILD_TESTS "Build the Windows host and ABI integration tests" OFF)
if(DOMLEAF_BUILD_TESTS)
    enable_language(C)
    enable_testing()
    add_subdirectory(tests)
endif()

set(domleaf_package_dir "${CMAKE_INSTALL_DATAROOTDIR}/domleaf")
configure_package_config_file(DomleafConfig.cmake.in "${CMAKE_CURRENT_BINARY_DIR}/DomleafConfig.cmake"
    INSTALL_DESTINATION "${domleaf_package_dir}"
    PATH_VARS CMAKE_INSTALL_BINDIR CMAKE_INSTALL_LIBDIR)
write_basic_package_version_file("${CMAKE_CURRENT_BINARY_DIR}/DomleafConfigVersion.cmake"
    COMPATIBILITY ExactVersion)

install(TARGETS domleaf_cpp EXPORT DomleafTargets
    RUNTIME DESTINATION "${CMAKE_INSTALL_BINDIR}$<$<CONFIG:Debug>:/debug>"
    ARCHIVE DESTINATION "${CMAKE_INSTALL_LIBDIR}$<$<CONFIG:Debug>:/debug>")
install(DIRECTORY include/ DESTINATION "${CMAKE_INSTALL_INCLUDEDIR}")
install(FILES "${domleaf_native_include}/domleaf.h" DESTINATION "${CMAKE_INSTALL_INCLUDEDIR}")
install(IMPORTED_RUNTIME_ARTIFACTS domleaf_native RUNTIME DESTINATION "${CMAKE_INSTALL_BINDIR}")
install(FILES "${domleaf_import_library}" DESTINATION "${CMAKE_INSTALL_LIBDIR}")
install(FILES "${DOMLEAF_ROOT}/LICENSE" "${DOMLEAF_ROOT}/NOTICE"
    "${domleaf_licenses}" DESTINATION "${domleaf_package_dir}")
install(EXPORT DomleafTargets NAMESPACE Domleaf:: DESTINATION "${domleaf_package_dir}")
install(FILES "${CMAKE_CURRENT_BINARY_DIR}/DomleafConfig.cmake"
    "${CMAKE_CURRENT_BINARY_DIR}/DomleafConfigVersion.cmake" DESTINATION "${domleaf_package_dir}")
