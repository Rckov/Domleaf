vcpkg_check_linkage(ONLY_DYNAMIC_CRT)
if(NOT VCPKG_TARGET_IS_WINDOWS OR VCPKG_TARGET_IS_MINGW OR
   NOT VCPKG_TARGET_ARCHITECTURE STREQUAL "x64")
    message(FATAL_ERROR "Domleaf requires Windows x64 with MSVC and the dynamic CRT.")
endif()

file(READ "${CMAKE_CURRENT_LIST_DIR}/native-release.json" release)
string(JSON archive GET "${release}" archive)
string(JSON sha512 GET "${release}" sha512)
string(JSON version GET "${release}" version)
if(NOT version STREQUAL VERSION)
    message(FATAL_ERROR "Domleaf port and native archive versions differ.")
endif()
vcpkg_download_distfile(ARCHIVE
    URLS "https://github.com/Rckov/Domleaf/releases/download/v${VERSION}/${archive}"
    FILENAME "${archive}"
    SHA512 "${sha512}"
)
vcpkg_extract_source_archive(SOURCE_PATH ARCHIVE "${ARCHIVE}")
file(READ "${SOURCE_PATH}/domleaf-native.json" metadata)
string(JSON sdk_version GET "${metadata}" version)
string(JSON abi GET "${metadata}" abiVersion)
string(JSON target GET "${metadata}" rustTarget)
string(JSON configuration GET "${metadata}" configuration)
if(NOT sdk_version STREQUAL VERSION OR NOT abi EQUAL 6 OR
   NOT target STREQUAL "x86_64-pc-windows-msvc" OR NOT configuration STREQUAL "Release")
    message(FATAL_ERROR "The Domleaf native SDK does not match Windows x64 Release ABI 6.")
endif()
vcpkg_cmake_configure(SOURCE_PATH "${SOURCE_PATH}/cpp")
vcpkg_cmake_install()
vcpkg_cmake_config_fixup()
file(REMOVE_RECURSE "${CURRENT_PACKAGES_DIR}/debug/include" "${CURRENT_PACKAGES_DIR}/debug/share")
vcpkg_install_copyright(FILE_LIST "${SOURCE_PATH}/LICENSE")
