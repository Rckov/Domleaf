#pragma once

#include <domleaf/export.hpp>
#include <cstdint>
#include <optional>
#include <stdexcept>
#include <string>

namespace domleaf {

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
