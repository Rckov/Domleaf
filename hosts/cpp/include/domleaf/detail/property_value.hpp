#pragma once

#include <domleaf/application.hpp>

#include <charconv>
#include <cmath>
#include <concepts>
#include <limits>
#include <system_error>
#include <type_traits>
#include <utility>

namespace domleaf::detail {

template<class T>
concept Integer = std::same_as<T, signed char> || std::same_as<T, unsigned char> ||
                  std::same_as<T, short> || std::same_as<T, unsigned short> ||
                  std::same_as<T, int> || std::same_as<T, unsigned int> ||
                  std::same_as<T, long> || std::same_as<T, unsigned long> ||
                  std::same_as<T, long long> || std::same_as<T, unsigned long long>;

template<class T>
concept Real = std::same_as<T, float> || std::same_as<T, double>;

template<class T>
struct PropertyType {
    static constexpr bool supported = Integer<T> || Real<T> || std::same_as<T, bool> ||
                                      std::same_as<T, std::string> || std::same_as<T, Value>;
};

template<class T>
struct PropertyType<std::optional<T>> {
    using OptionalValue = T;
    static constexpr bool supported = Integer<T> || Real<T> ||
                                      std::same_as<T, bool> || std::same_as<T, std::string>;
};

template<class T>
struct PropertyType<std::shared_ptr<T>> {
    using ModelType = T;
    static constexpr bool supported = std::derived_from<T, Model>;
};

template<class T>
concept PropertyValue = PropertyType<T>::supported;

inline bool is_null(const Value& value) {
    const auto* model = std::get_if<ModelPtr>(&value);
    return std::holds_alternative<std::monostate>(value) || (model && !*model);
}

inline std::string_view trim(std::string_view text) {
    constexpr std::string_view whitespace = " \t\n\r\f\v";
    const auto first = text.find_first_not_of(whitespace);
    if (first == text.npos) {
        return {};
    }
    return text.substr(first, text.find_last_not_of(whitespace) - first + 1);
}

template<class T>
requires Integer<T> || Real<T>
std::optional<T> parse_number(std::string_view text) {
    text = trim(text);
    if (text.starts_with('+')) {
        text.remove_prefix(1);
        if (text.starts_with('-')) {
            return std::nullopt;
        }
    }
    if (text.empty()) {
        return std::nullopt;
    }
    T number{};
    const auto end = text.data() + text.size();
    const auto result = std::from_chars(text.data(), end, number);
    if (result.ec != std::errc{} || result.ptr != end) {
        return std::nullopt;
    }
    if constexpr (Real<T>) {
        if (!std::isfinite(number)) {
            return std::nullopt;
        }
    }
    return number;
}

template<class T>
requires Integer<T> || Real<T>
std::optional<T> read_number(const Value& value) {
    if (const auto* text = std::get_if<std::string>(&value)) {
        return parse_number<T>(*text);
    }
    if (const auto* integer = std::get_if<std::int64_t>(&value)) {
        if constexpr (Integer<T>) {
            if (!std::in_range<T>(*integer)) {
                return std::nullopt;
            }
        }
        return static_cast<T>(*integer);
    }
    if (const auto* real = std::get_if<double>(&value)) {
        if (!std::isfinite(*real)) {
            return std::nullopt;
        }
        if constexpr (Integer<T>) {
            // A power of two is exact in double even when the largest integer is not.
            const double upper = std::ldexp(1.0, std::numeric_limits<T>::digits);
            const double lower = std::is_signed_v<T> ? -upper : 0;
            if (*real < lower || *real >= upper || std::trunc(*real) != *real) {
                return std::nullopt;
            }
        } else if (std::abs(*real) > (std::numeric_limits<T>::max)()) {
            return std::nullopt;
        }
        return static_cast<T>(*real);
    }
    return std::nullopt;
}

template<Integer T>
bool fits_domleaf_integer(T number) noexcept {
    return std::in_range<std::int64_t>(number);
}

template<PropertyValue T>
std::optional<T> read_property_value(const Value& value) {
    if constexpr (std::same_as<T, Value>) {
        return value;
    } else if constexpr (std::same_as<T, bool>) {
        if (const auto* flag = std::get_if<bool>(&value)) {
            return *flag;
        }
        if (const auto* text = std::get_if<std::string>(&value)) {
            const auto flag = trim(*text);
            if (flag == "true") {
                return true;
            }
            if (flag == "false") {
                return false;
            }
        }
        return std::nullopt;
    } else if constexpr (std::same_as<T, std::string>) {
        if (const auto* text = std::get_if<std::string>(&value)) {
            return *text;
        }
        return std::nullopt;
    } else if constexpr (Integer<T>) {
        if (auto number = read_number<T>(value); number && fits_domleaf_integer(*number)) {
            return number;
        }
        return std::nullopt;
    } else if constexpr (Real<T>) {
        return read_number<T>(value);
    } else if constexpr (requires { typename PropertyType<T>::OptionalValue; }) {
        if (is_null(value)) {
            return std::optional<T>(std::in_place);
        }
        if (auto item = read_property_value<typename PropertyType<T>::OptionalValue>(value)) {
            return std::optional<T>(std::in_place, std::move(*item));
        }
        return std::nullopt;
    } else {
        if (is_null(value)) {
            return T{};
        }
        if (const auto* model = std::get_if<ModelPtr>(&value)) {
            if (auto item = std::dynamic_pointer_cast<typename PropertyType<T>::ModelType>(*model)) {
                return item;
            }
        }
        return std::nullopt;
    }
}

template<class T>
requires PropertyValue<std::remove_cvref_t<T>>
Value write_property_value(T&& value) {
    using Type = std::remove_cvref_t<T>;
    if constexpr (Integer<Type>) {
        if (!fits_domleaf_integer(value)) {
            throw std::out_of_range("The property value does not fit a Domleaf integer.");
        }
        return static_cast<std::int64_t>(value);
    } else if constexpr (Real<Type>) {
        return static_cast<double>(value);
    } else if constexpr (requires { typename PropertyType<Type>::OptionalValue; }) {
        return value ? write_property_value(*std::forward<T>(value)) : Value{};
    } else if constexpr (requires { typename PropertyType<Type>::ModelType; }) {
        return value ? Value(ModelPtr(std::forward<T>(value))) : Value{};
    } else {
        return std::forward<T>(value);
    }
}

}