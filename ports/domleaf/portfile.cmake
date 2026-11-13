vcpkg_find_acquire_program(NUGET)
set(nuget_packages "${CURRENT_BUILDTREES_DIR}/nuget-${TARGET_TRIPLET}")
vcpkg_execute_required_process(
    COMMAND "${NUGET}" install Domleaf -Version "${VERSION}"
        -Source https://api.nuget.org/v3/index.json -OutputDirectory "${nuget_packages}"
        -DependencyVersion Ignore -DirectDownload -NoHttpCache -NonInteractive
    WORKING_DIRECTORY "${CURRENT_BUILDTREES_DIR}"
    LOGNAME nuget-${TARGET_TRIPLET}
)

set(package "${nuget_packages}/Domleaf.${VERSION}")
set(sdk "${package}/sdk/win-x64")
set(runtime "${package}/runtimes/win-x64/native/domleafnative.dll")
file(INSTALL "${sdk}/include" "${sdk}/lib" "${sdk}/share" DESTINATION "${CURRENT_PACKAGES_DIR}")
file(INSTALL "${runtime}" DESTINATION "${CURRENT_PACKAGES_DIR}/bin")
if(NOT VCPKG_BUILD_TYPE)
    file(INSTALL "${sdk}/debug/lib/domleaf_cppd.lib" "${sdk}/lib/domleafnative.dll.lib"
        DESTINATION "${CURRENT_PACKAGES_DIR}/debug/lib")
    file(INSTALL "${runtime}" DESTINATION "${CURRENT_PACKAGES_DIR}/debug/bin")
else()
    file(REMOVE "${CURRENT_PACKAGES_DIR}/share/domleaf/DomleafTargets-debug.cmake")
endif()
file(INSTALL "${package}/NOTICE" "${package}/THIRD-PARTY-LICENSES.txt"
    DESTINATION "${CURRENT_PACKAGES_DIR}/share/domleaf")
vcpkg_install_copyright(FILE_LIST "${package}/LICENSE")
