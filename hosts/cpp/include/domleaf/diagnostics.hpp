#pragma once

#include <domleaf/export.hpp>
#include <cstdint>
#include <stdexcept>
#include <string>

namespace domleaf {

class Error : public std::runtime_error {
public:
    DOMLEAF_HOST_API Error(std::uint32_t status, const std::string& message);
    DOMLEAF_HOST_API std::uint32_t status() const noexcept;

private:
    std::uint32_t status_;
};

}
