#pragma once

#include <domleaf/application.hpp>

#include <algorithm>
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

inline bool ascii_equal(std::string_view text, std::string_view lowercase) {
    if (text.size() != lowercase.size()) return false;
    for (size_t i = 0; i < text.size(); ++i) {
        const auto c = text[i];
        if ((c >= 'A' && c <= 'Z' ? c + ('a' - 'A') : c) != lowercase[i]) return false;
    }
    return true;
}

// from_chars reports the same error for overflow and rounding to zero.
// Compare the decimal exponent to the position of the first significant digit.
inline bool magnitude_below_one(std::string_view token) {
    if (token.starts_with('-')) token.remove_prefix(1);
    const auto e = token.find_first_of("eE");
    const auto mantissa = token.substr(0, e);
    const auto point = mantissa.substr(0, mantissa.find('.')).size();
    const auto first = mantissa.find_first_of("123456789");
    if (first == mantissa.npos) return true;
    std::ptrdiff_t exponent{};
    if (e != token.npos) {
        auto power = token.substr(e + 1);
        if (power.starts_with('+')) power.remove_prefix(1);
        const auto parsed = std::from_chars(power.data(), power.data() + power.size(), exponent);
        if (parsed.ec == std::errc::result_out_of_range) return power.starts_with('-');
    }
    const auto digit = static_cast<std::ptrdiff_t>(first > point ? first - 1 : first);
    return exponent <= digit - static_cast<std::ptrdiff_t>(point);
}

template<class T>
requires Integer<T> || Real<T>
std::optional<T> parse_number(std::string_view text) {
    text = trim(text);
    if constexpr (Real<T>) {
        if (ascii_equal(text, "nan")) return std::numeric_limits<T>::quiet_NaN();
        if (ascii_equal(text, "infinity") || ascii_equal(text, "+infinity")) return std::numeric_limits<T>::infinity();
        if (ascii_equal(text, "-infinity")) return -std::numeric_limits<T>::infinity();
    }
    if (text.starts_with('+')) {
        text.remove_prefix(1);
        if (text.starts_with('-')) {
            return std::nullopt;
        }
    }
    if (text.empty() || text.find_first_not_of("0123456789.-+eE") != text.npos) {
        return std::nullopt;
    }
    std::conditional_t<Integer<T>, std::int64_t, T> number{};
    const auto end = text.data() + text.size();
    const auto result = std::from_chars(text.data(), end, number);
    if (result.ptr != end) {
        return std::nullopt;
    }
    if constexpr (Real<T>) {
        if (result.ec == std::errc::result_out_of_range && magnitude_below_one(text)) {
            return text.starts_with('-') ? -T{0} : T{0};
        }
    } else if (!std::in_range<T>(number)) {
        return std::nullopt;
    }
    if (result.ec != std::errc{}) return std::nullopt;
    return static_cast<T>(number);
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
        if constexpr (Integer<T>) {
            // A power of two is exact in double even when the largest integer is not.
            constexpr int digits = (std::min)(std::numeric_limits<T>::digits, std::numeric_limits<std::int64_t>::digits);
            const double upper = std::ldexp(1.0, digits);
            const double lower = std::is_signed_v<T> ? -upper : 0;
            if (!std::isfinite(*real) || *real < lower || *real >= upper || std::trunc(*real) != *real) {
                return std::nullopt;
            }
            return static_cast<T>(*real);
        } else {
            const auto converted = static_cast<T>(*real);
            if (std::isfinite(*real) && !std::isfinite(converted)) return std::nullopt;
            return converted;
        }
    }
    return std::nullopt;
}

inline std::optional<std::string> property_text(const Value& value) {
    if (const auto* text = std::get_if<std::string>(&value)) return *text;
    if (const auto* flag = std::get_if<bool>(&value)) return *flag ? "true" : "false";
    if (const auto* integer = std::get_if<std::int64_t>(&value)) return std::to_string(*integer);
    const auto* real = std::get_if<double>(&value);
    if (!real) return std::nullopt;
    if (std::isnan(*real)) return "NaN";
    if (std::isinf(*real)) return *real < 0 ? "-Infinity" : "Infinity";

    char buffer[64];
    const auto result = std::to_chars(buffer, buffer + sizeof(buffer), *real,
                                      std::chars_format::general, std::numeric_limits<double>::max_digits10);
    std::string formatted(buffer, result.ptr);
    const auto exponent = formatted.find('e');
    if (exponent != formatted.npos) {
        auto first = exponent + 1;
        if (formatted[first] == '+') formatted.erase(first, 1);
        if (formatted[first] == '-') ++first;
        while (formatted[first] == '0' && first + 1 < formatted.size()) formatted.erase(first, 1);
    }
    return formatted;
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
            if (ascii_equal(flag, "true")) {
                return true;
            }
            if (ascii_equal(flag, "false")) {
                return false;
            }
        }
        return std::nullopt;
    } else if constexpr (std::same_as<T, std::string>) {
        return property_text(value);
    } else if constexpr (Integer<T> || Real<T>) {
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
        if (!std::in_range<std::int64_t>(value)) {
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