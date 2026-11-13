vcpkg_from_git(
    OUT_SOURCE_PATH SOURCE_PATH
    URL https://github.com/Rckov/Domleaf.git
    REF bd3a59e1732b23e142d7bec89e0ac8ef9b4e8f03
)

find_program(CARGO cargo HINTS "$ENV{CARGO_HOME}/bin" "$ENV{USERPROFILE}/.cargo/bin" REQUIRED)
get_filename_component(cargo_bin "${CARGO}" DIRECTORY)
vcpkg_add_to_path(PREPEND "${cargo_bin}")
vcpkg_find_acquire_program(PYTHON3)
set(ENV{PYTHON3} "${PYTHON3}")
set(native_dir "${CURRENT_BUILDTREES_DIR}/${TARGET_TRIPLET}-cargo/x86_64-pc-windows-msvc/release")
vcpkg_execute_required_process(
    COMMAND "${CARGO}" build --locked --release --package domleaf-native
        --target x86_64-pc-windows-msvc --target-dir "${CURRENT_BUILDTREES_DIR}/${TARGET_TRIPLET}-cargo"
    WORKING_DIRECTORY "${SOURCE_PATH}"
    LOGNAME cargo-${TARGET_TRIPLET}
)

set(license_tools "${CURRENT_BUILDTREES_DIR}/cargo-about")
vcpkg_execute_required_process(
    COMMAND "${CARGO}" install --locked --version 0.9.3 --features cli --root "${license_tools}" cargo-about
    WORKING_DIRECTORY "${SOURCE_PATH}"
    LOGNAME cargo-about-install-${TARGET_TRIPLET}
)
vcpkg_execute_required_process(
    COMMAND "${license_tools}/bin/cargo-about.exe" about generate --locked --fail
        --manifest-path native/Cargo.toml --config native/about.toml
        --output-file "${native_dir}/THIRD-PARTY-LICENSES.txt" native/licenses.hbs
    WORKING_DIRECTORY "${SOURCE_PATH}"
    LOGNAME cargo-about-generate-${TARGET_TRIPLET}
)

vcpkg_cmake_configure(
    SOURCE_PATH "${SOURCE_PATH}/hosts/cpp"
    OPTIONS "-DDOMLEAF_NATIVE_DIR=${native_dir}"
)
vcpkg_cmake_install()
vcpkg_cmake_config_fixup()
vcpkg_copy_pdbs()
file(REMOVE_RECURSE "${CURRENT_PACKAGES_DIR}/debug/include" "${CURRENT_PACKAGES_DIR}/debug/share")
vcpkg_install_copyright(FILE_LIST "${SOURCE_PATH}/LICENSE")