set(abi_tests "${DOMLEAF_ROOT}/native/tests/windows")

add_executable(abi_operations "${abi_tests}/operations.c")
target_compile_features(abi_operations PRIVATE c_std_11)
target_include_directories(abi_operations PRIVATE "${domleaf_native_include}")
target_link_libraries(abi_operations PRIVATE domleaf_native ole32)
add_test(NAME abi.c.complete COMMAND abi_operations)
add_test(NAME abi.c.dispose COMMAND abi_operations dispose)

add_executable(cpp_model model.cpp)
target_link_libraries(cpp_model PRIVATE Domleaf::Cpp)
add_test(NAME cpp.model COMMAND cpp_model)

add_executable(cpp_window window.cpp)
target_link_libraries(cpp_window PRIVATE Domleaf::Cpp user32)
add_test(NAME cpp.window.close_during_binding COMMAND cpp_window binding)
add_test(NAME cpp.window.restore COMMAND cpp_window resize)
add_test(NAME cpp.window.cancel_picker COMMAND cpp_window picker)

get_property(native_tests DIRECTORY PROPERTY TESTS)
set_tests_properties(${native_tests}
    PROPERTIES TIMEOUT 90 ENVIRONMENT_MODIFICATION
    "PATH=path_list_prepend:$<TARGET_FILE_DIR:domleaf_native>;PATH=path_list_prepend:$<TARGET_FILE_DIR:domleaf_cpp>")
