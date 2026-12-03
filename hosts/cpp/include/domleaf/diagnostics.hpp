#pragma once

#include <domleaf/export.hpp>
#include <cstdint>
#include <optional>
#include <stdexcept>
#include <string>

namespace domleaf {
/// Category assigned to a diagnostic.
enum class DiagnosticCode : std::uint32_t {
    /// The document contains invalid markup.
    invalid_markup = 1,

    /// A binding names a property that the model does not expose.
    missing_property = 2,

    /// Reading a bound value failed.
    binding_read_failed = 3,

    /// Writing a bound value failed.
    binding_write_failed = 4,

    /// Converting a bound value failed.
    conversion_failed = 5,

    /// The requested resource was absent.
    resource_missing = 6,

    /// The resource provider reported an error.
    resource_failed = 7,

    /// A command failed during evaluation or execution.
    command_failed = 8,

    /// The requested platform service is unavailable.
    platform_unavailable = 9,

    /// The platform service reported a failure.
    platform_failed = 10,

    /// The operation is invalid in the current context.
    invalid_operation = 11,

    /// The caller used a thread-affine operation from another thread.
    wrong_thread = 12,

    /// The engine encountered an internal error.
    internal_failure = 13,
};

/// Importance assigned to a diagnostic.
enum class DiagnosticSeverity : std::uint32_t {
    /// An informational message.
    information = 1,

    /// A condition that may require attention.
    warning = 2,

    /// An operation failed.
    error = 3
};

/// An owned diagnostic snapshot.
struct Diagnostic {
    /// Category of the reported condition.
    DiagnosticCode code;

    /// Importance of the diagnostic.
    DiagnosticSeverity severity;

    /// Human-readable description.
    std::string message;

    std::optional<std::uint64_t> window_id, ///< Associated window identifier, if known.
                                 operation_id; ///< Associated operation identifier, if known.

    std::optional<std::string> resource_uri, ///< Address of the resource being processed, if known.
                               component_uri, ///< Address of the component definition, if known.
                               binding_expression, ///< Markup expression associated with the diagnostic, if known.
                               property_path; ///< Model property involved, if known.

    /// Platform error number, if supplied.
    std::optional<std::int64_t> native_error_code;
};

/// Identifies an SDK failure independently of the platform's native error number.
enum class ErrorCode : std::uint32_t {
    /// An argument is outside the operation's contract.
    invalid_argument = 1,

    /// The caller used a thread-affine operation from another thread.
    wrong_thread = 2,

    /// The operation is unavailable in the current state.
    invalid_state = 3,

    /// The resource has been released.
    disposed = 4,

    /// The requested operation is unavailable.
    unsupported = 5,

    /// The platform cannot honor a requested option.
    unsupported_option = 6,

    /// The provider denied access.
    access_denied = 7,

    /// The requested resource does not exist.
    not_found = 8,

    /// The operation required a new item, but an item already exists.
    already_exists = 9,

    /// A stream or storage operation failed.
    io_failure = 10,

    /// A platform call failed.
    platform_failure = 11,

    /// The loaded native library implements an incompatible ABI.
    abi_mismatch = 12,

    /// The engine encountered an internal error.
    internal_failure = 13,
};

/// The engine refused or failed a call.
class Error : public std::runtime_error {
public:
    /// Constructs an error with its message and available platform context.
    /// @param native_code Platform error number, if available.
    /// @param code SDK error category.
    /// @param message Human-readable description.
    DOMLEAF_HOST_API Error(ErrorCode code, const std::string& message,
                           std::optional<std::int64_t> native_code = {});

    /// SDK category for the failure.
    /// @return The category shared with the native status code.
    DOMLEAF_HOST_API ErrorCode code() const noexcept;

    /// The backend's original error number, when supplied by the platform.
    /// @return An empty optional if the platform supplied no code.
    std::optional<std::int64_t> native_error_code() const noexcept { return native_code_; }

private:
    ErrorCode code_;
    std::optional<std::int64_t> native_code_;
};

}
