#pragma once

#include <domleaf/export.hpp>
#include <cstdint>
#include <optional>
#include <stdexcept>
#include <string>

namespace domleaf {

enum class DiagnosticCode : std::uint32_t {
    invalid_markup = 1,
    missing_property = 2,
    binding_read_failed = 3,
    binding_write_failed = 4,
    conversion_failed = 5,
    resource_missing = 6,
    resource_failed = 7,
    command_failed = 8,
    platform_unavailable = 9,
    platform_failed = 10,
    invalid_operation = 11,
    wrong_thread = 12,
    internal_failure = 13,
};
enum class DiagnosticSeverity : std::uint32_t { information = 1, warning = 2, error = 3 };
struct Diagnostic {
    DiagnosticCode code;
    DiagnosticSeverity severity;
    std::string message;
    std::optional<std::uint64_t> window_id, operation_id;
    std::optional<std::string> resource_uri, component_uri, binding_expression, property_path;
    std::optional<std::int64_t> native_error_code;
};

enum class ErrorCode : std::uint32_t {
    invalid_argument = 1,
    wrong_thread = 2,
    invalid_state = 3,
    disposed = 4,
    unsupported = 5,
    unsupported_option = 6,
    access_denied = 7,
    not_found = 8,
    already_exists = 9,
    io_failure = 10,
    platform_failure = 11,
    abi_mismatch = 12,
    internal_failure = 13,
};

class Error : public std::runtime_error {
public:
    DOMLEAF_HOST_API Error(ErrorCode code, const std::string& message,
                           std::optional<std::int64_t> native_code = {});
    DOMLEAF_HOST_API ErrorCode code() const noexcept;
    // The backend's original error number, when the failing operation supplied one.
    std::optional<std::int64_t> native_error_code() const noexcept { return native_code_; }

private:
    ErrorCode code_;
    std::optional<std::int64_t> native_code_;
};

}
