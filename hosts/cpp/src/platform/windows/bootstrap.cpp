#include "../bootstrap.hpp"
#include <domleaf/application.hpp>

#include <objbase.h>

#include <charconv>
#include <limits>
#include <system_error>

namespace domleaf {

detail::PlatformBootstrap::PlatformBootstrap() {
    const auto status = CoInitializeEx(nullptr, COINIT_APARTMENTTHREADED);
    if (FAILED(status)) {
        throw std::system_error(static_cast<int>(status), std::system_category(),
                                "Domleaf requires a single-threaded COM apartment");
    }
}

detail::PlatformBootstrap::~PlatformBootstrap() {
    CoUninitialize();
}

namespace {

std::optional<std::wstring> resource_name(std::string_view uri) {
    constexpr std::string_view prefix = "memory:/";
    if (!uri.starts_with(prefix) || uri.find('\0') != uri.npos) {
        return std::nullopt;
    }
    uri.remove_prefix(prefix.size());
    uri = uri.substr(0, uri.find_first_of("?#"));
    if (uri.empty() || uri.front() == '/' || uri.find('\\') != uri.npos) {
        return std::nullopt;
    }
    std::string path;
    for (std::size_t index = 0; index < uri.size(); ++index) {
        char character = uri[index];
        if (character == '%') {
            if (uri.size() - index < 3) {
                return std::nullopt;
            }
            unsigned decoded = 0;
            const auto start = uri.data() + index + 1;
            const auto result = std::from_chars(start, start + 2, decoded, 16);
            if (result.ec != std::errc{} || result.ptr != start + 2) {
                return std::nullopt;
            }
            character = static_cast<char>(decoded);
            index += 2;
        }
        if (character == '\0') {
            return std::nullopt;
        }
        path.push_back(character);
    }
    if (path.size() > static_cast<std::size_t>((std::numeric_limits<int>::max)())) {
        return std::nullopt;
    }
    const int length = static_cast<int>(path.size());
    const int size = MultiByteToWideChar(CP_UTF8, MB_ERR_INVALID_CHARS, path.data(), length, nullptr, 0);
    if (size == 0) {
        const DWORD error = GetLastError();
        if (error == ERROR_NO_UNICODE_TRANSLATION) {
            return std::nullopt;
        }
        throw std::system_error(static_cast<int>(error), std::system_category(), "Decode embedded resource URI");
    }
    std::wstring name(size, L'\0');
    if (MultiByteToWideChar(CP_UTF8, MB_ERR_INVALID_CHARS, path.data(), length, name.data(), size) == 0) {
        throw std::system_error(static_cast<int>(GetLastError()), std::system_category(), "Decode embedded resource URI");
    }
    return name;
}

}

std::optional<std::string> load_embedded_resource(std::string_view uri) {
    const auto name = resource_name(uri);
    if (!name) {
        return std::nullopt;
    }
    const HMODULE module = GetModuleHandleW(nullptr);
    if (!module) {
        throw std::system_error(static_cast<int>(GetLastError()), std::system_category(), "Find executable resources");
    }
    const HRSRC resource = FindResourceW(module, name->c_str(), reinterpret_cast<LPCWSTR>(RT_RCDATA));
    if (!resource) {
        const DWORD error = GetLastError();
        if (error == ERROR_RESOURCE_DATA_NOT_FOUND || error == ERROR_RESOURCE_TYPE_NOT_FOUND ||
            error == ERROR_RESOURCE_NAME_NOT_FOUND || error == ERROR_RESOURCE_LANG_NOT_FOUND) {
            return std::nullopt;
        }
        throw std::system_error(static_cast<int>(error), std::system_category(), "Find embedded resource");
    }
    SetLastError(ERROR_SUCCESS);
    const DWORD length = SizeofResource(module, resource);
    if (length == 0) {
        const DWORD error = GetLastError();
        if (error != ERROR_SUCCESS) {
            throw std::system_error(static_cast<int>(error), std::system_category(), "Read embedded resource size");
        }
        return std::string{};
    }
    const HGLOBAL loaded = LoadResource(module, resource);
    if (!loaded) {
        throw std::system_error(static_cast<int>(GetLastError()), std::system_category(), "Load embedded resource");
    }
    const auto* data = static_cast<const char*>(LockResource(loaded));
    if (!data) {
        throw std::system_error(ERROR_RESOURCE_DATA_NOT_FOUND, std::system_category(), "Read embedded resource");
    }
    return std::string(data, length);
}

}
