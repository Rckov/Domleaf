set(abi_tests "${DOMLEAF_ROOT}/native/tests/windows")

add_executable(abi_operations "${abi_tests}/operations.c")
target_compile_features(abi_operations PRIVATE c_std_11)
target_include_directories(abi_operations PRIVATE "${domleaf_native_include}")
target_link_libraries(abi_operations PRIVATE domleaf_native ole32)
add_test(NAME abi.c.complete COMMAND abi_operations)
add_test(NAME abi.c.deferred COMMAND abi_operations deferred)
add_test(NAME abi.c.dispose COMMAND abi_operations dispose)

add_executable(cpp_window window.cpp)
target_link_libraries(cpp_window PRIVATE Domleaf::Cpp user32)
add_test(NAME cpp.window COMMAND cpp_window)
add_test(NAME cpp.window.before_run COMMAND cpp_window before-run)

foreach(mode IN ITEMS defer-veto defer-commit defer-stop defer-direct defer-fail posted-failure closed-failure)
    add_test(NAME cpp.window.${mode} COMMAND cpp_window ${mode})
    set_tests_properties(cpp.window.${mode} PROPERTIES TIMEOUT 90 ENVIRONMENT_MODIFICATION
        "PATH=path_list_prepend:$<TARGET_FILE_DIR:domleaf_native>;PATH=path_list_prepend:$<TARGET_FILE_DIR:domleaf_cpp>")
endforeach()

add_executable(cpp_storage windows_storage.cpp)
target_link_libraries(cpp_storage PRIVATE Domleaf::Cpp)
file(WRITE "${CMAKE_CURRENT_BINARY_DIR}/fixture.txt" "Domleaf storage fixture\n")
add_test(NAME cpp.storage COMMAND cpp_storage "${CMAKE_CURRENT_BINARY_DIR}/fixture.txt")
add_test(NAME cpp.clipboard COMMAND cpp_storage clipboard-private)

set_tests_properties(abi.c.complete abi.c.deferred abi.c.dispose cpp.window cpp.window.before_run cpp.storage cpp.clipboard
    PROPERTIES TIMEOUT 90 ENVIRONMENT_MODIFICATION
    "PATH=path_list_prepend:$<TARGET_FILE_DIR:domleaf_native>;PATH=path_list_prepend:$<TARGET_FILE_DIR:domleaf_cpp>")

find_package(Python3 COMPONENTS Interpreter)
if(Python3_Interpreter_FOUND)
    add_test(NAME abi.python COMMAND "${Python3_EXECUTABLE}" -O "${abi_tests}/operations.py" "$<TARGET_FILE:domleaf_native>")
endif()

find_package(Java 22 COMPONENTS Development)
if(Java_FOUND)
    add_test(NAME abi.java COMMAND "${Java_JAVA_EXECUTABLE}" --enable-native-access=ALL-UNNAMED
        "${abi_tests}/Operations.java" "$<TARGET_FILE:domleaf_native>")
endif()
