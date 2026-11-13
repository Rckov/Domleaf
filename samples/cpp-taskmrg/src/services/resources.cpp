#include "resources.hpp"
#include "windows.hpp"

#include <shellapi.h>
#include <wincodec.h>
#include <winrt/Windows.Data.Json.h>
#include <winrt/Windows.Foundation.Collections.h>

#include <algorithm>
#include <format>
#include <fstream>
#include <iterator>

namespace taskmgr {
namespace {

using winrt::Windows::Data::Json::JsonObject;
using winrt::Windows::Data::Json::JsonValue;

std::optional<std::string> read_file(const std::filesystem::path& path) {
    std::ifstream file(path, std::ios::binary);
    if (!file) {
        if (!std::filesystem::exists(path)) {
            return std::nullopt;
        }
        throw std::runtime_error("Cannot open " + utf8(path.native()));
    }
    file.exceptions(std::ios::badbit);
    return std::string(std::istreambuf_iterator<char>(file), {});
}

std::optional<std::string> load_embedded(std::string_view name) {
    std::string key(name);
    for (char& character : key) {
        if (character == '/' || character == '.' || character == '-') {
            character = '_';
        }
    }
    const auto resource_name = folded(key);
    const HMODULE module = GetModuleHandleW(nullptr);
    const HRSRC resource = FindResourceW(module, resource_name.c_str(), RT_RCDATA);
    if (!resource) {
        const DWORD error = GetLastError();
        if (error == ERROR_RESOURCE_NAME_NOT_FOUND) {
            return std::nullopt;
        }
        check_system(error, "Find embedded Taskmgr resource");
    }
    const HGLOBAL loaded = LoadResource(module, resource);
    check(loaded != nullptr, "Load embedded Taskmgr resource");
    const auto* data = static_cast<const char*>(LockResource(loaded));
    const DWORD length = SizeofResource(module, resource);
    if (length == 0) {
        return std::string{};
    }
    if (!data) {
        throw std::runtime_error("Cannot read embedded Taskmgr resource: " + std::string(name));
    }
    return std::string(data, length);
}

JsonObject json(std::string_view input) {
    if (input.starts_with("\xef\xbb\xbf")) {
        input.remove_prefix(3);
    }
    return JsonObject::Parse(winrt::hstring(wide(input)));
}

std::optional<std::string> encode_icon(const wchar_t* path, bool generic) {
    SHFILEINFOW info{};
    UINT flags = SHGFI_ICON | SHGFI_SMALLICON;
    if (generic) {
        flags |= SHGFI_USEFILEATTRIBUTES;
    }
    if (!SHGetFileInfoW(path, generic ? FILE_ATTRIBUTE_NORMAL : 0, &info, sizeof(info), flags) || !info.hIcon) {
        return {};
    }
    const std::unique_ptr<std::remove_pointer_t<HICON>, decltype(&DestroyIcon)> icon(info.hIcon, DestroyIcon);
    winrt::com_ptr<IWICImagingFactory> factory;
    winrt::check_hresult(CoCreateInstance(CLSID_WICImagingFactory, nullptr, CLSCTX_INPROC_SERVER,
                                         IID_PPV_ARGS(factory.put())));
    winrt::com_ptr<IWICBitmap> bitmap;
    winrt::check_hresult(factory->CreateBitmapFromHICON(icon.get(), bitmap.put()));
    winrt::com_ptr<IStream> stream;
    winrt::check_hresult(CreateStreamOnHGlobal(nullptr, TRUE, stream.put()));
    winrt::com_ptr<IWICBitmapEncoder> encoder;
    winrt::check_hresult(factory->CreateEncoder(GUID_ContainerFormatPng, nullptr, encoder.put()));
    winrt::check_hresult(encoder->Initialize(stream.get(), WICBitmapEncoderNoCache));
    winrt::com_ptr<IWICBitmapFrameEncode> frame;
    winrt::check_hresult(encoder->CreateNewFrame(frame.put(), nullptr));
    winrt::check_hresult(frame->Initialize(nullptr));
    winrt::check_hresult(frame->WriteSource(bitmap.get(), nullptr));
    winrt::check_hresult(frame->Commit());
    winrt::check_hresult(encoder->Commit());
    STATSTG status{};
    winrt::check_hresult(stream->Stat(&status, STATFLAG_NONAME));
    std::string output(static_cast<std::size_t>(status.cbSize.QuadPart), '\0');
    winrt::check_hresult(stream->Seek({}, STREAM_SEEK_SET, nullptr));
    ULONG size = 0;
    winrt::check_hresult(stream->Read(output.data(), static_cast<ULONG>(output.size()), &size));
    if (size != output.size()) {
        throw std::runtime_error("The process icon was not fully encoded.");
    }
    return output;
}

}

Resources::Resources(std::filesystem::path directory) : directory_(std::move(directory)) {}

std::optional<std::string> Resources::load(std::string_view uri) const {
    if (const auto image = images_.find(uri); image != images_.end()) {
        return image->second;
    }
    constexpr std::string_view prefix = "memory:/";
    if (uri.starts_with(prefix)) {
        uri.remove_prefix(prefix.size());
        if (!uri.empty() && uri.find('\0') == std::string_view::npos) {
            return load_embedded(uri);
        }
    }
    return std::nullopt;
}

std::string Resources::process_icon(std::optional<std::string_view> path) {
    const auto key = path ? folded(*path) : std::wstring{};
    if (const auto icon = icons_.find(key); icon != icons_.end()) {
        return icon->second;
    }
    const auto target = path ? wide(*path) : std::wstring(L".exe");
    auto png = encode_icon(target.c_str(), !path);
    std::string uri;
    if (png) {
        uri = std::format("memory:/icons/{}.png", ++next_icon_);
        images_.emplace(uri, std::move(*png));
    } else if (path) {
        uri = process_icon(std::nullopt);
    }
    icons_.emplace(key, uri);
    return uri;
}

void Resources::forget_icons(const std::vector<std::wstring>& running) {
    const auto generic = icons_.find(std::wstring{});
    for (auto entry = icons_.begin(); entry != icons_.end();) {
        if (entry->first.empty() || std::ranges::binary_search(running, entry->first)) {
            ++entry;
        } else {
            if (generic == icons_.end() || entry->second != generic->second) {
                images_.erase(entry->second);
            }
            entry = icons_.erase(entry);
        }
    }
}

Preferences Resources::load_settings() const {
    auto bytes = read_file(directory_ / L"settings.json");
    if (!bytes) {
        return {};
    }
    const auto settings = json(*bytes);
    const double interval = settings.GetNamedNumber(L"interval");
    if (interval != 500 && interval != 1000 && interval != 2000 && interval != 5000) {
        throw std::runtime_error("Invalid refresh interval in settings.json.");
    }
    return {utf8(settings.GetNamedString(L"language")), utf8(settings.GetNamedString(L"theme")),
            static_cast<int>(interval), settings.GetNamedBoolean(L"bitRates")};
}

void Resources::save_settings(const Preferences& settings) const {
    JsonObject document;
    document.SetNamedValue(L"language", JsonValue::CreateStringValue(wide(settings.language)));
    document.SetNamedValue(L"theme", JsonValue::CreateStringValue(wide(settings.theme)));
    document.SetNamedValue(L"interval", JsonValue::CreateNumberValue(settings.interval));
    document.SetNamedValue(L"bitRates", JsonValue::CreateBooleanValue(settings.bit_rates));
    const auto contents = utf8(document.Stringify());
    std::ofstream file;
    file.exceptions(std::ios::failbit | std::ios::badbit);
    file.open(directory_ / L"settings.json", std::ios::binary | std::ios::trunc);
    file << contents;
    file.close();
}

Strings::Strings(const Resources& resources) : resources_(resources), english_(read("en")) {}

Strings::Dictionary Strings::read(std::string_view language) const {
    auto contents = resources_.load("memory:/Languages/" + std::string(language) + ".json");
    if (!contents) {
        throw std::runtime_error("Missing translation: " + std::string(language));
    }
    const auto translations = json(*contents);
    Dictionary words;
    for (const auto& item : translations) {
        words.emplace(utf8(item.Key()), utf8(item.Value().GetString()));
    }
    return words;
}

void Strings::load(std::string_view language) {
    Dictionary next;
    std::wstring locale;
    if (language == "en") {
        locale = L"en-US";
    } else if (language == "ru" || language == "zh-CN") {
        locale = language == "ru" ? L"ru-RU" : L"zh-CN";
        next = read(language);
        for (const auto& [key, value] : english_) {
            if (!next.contains(key)) {
                throw std::runtime_error("Missing translation key: " + key);
            }
        }
    } else {
        throw std::invalid_argument("Unsupported language: " + std::string(language));
    }
    translated_ = std::move(next);
    locale_ = std::move(locale);
}

Value Strings::get(std::string_view name) const { return lookup(name); }

const std::string& Strings::lookup(std::string_view name) const {
    const auto& words = translated_.empty() ? english_ : translated_;
    if (const auto value = words.find(name); value != words.end()) {
        return value->second;
    }
    throw std::invalid_argument("Unknown translation key: " + std::string(name));
}

std::string Strings::format(double value, unsigned decimals, bool group) const {
    wchar_t decimal[8]{}, thousands[8]{};
    check(GetLocaleInfoEx(locale_.c_str(), LOCALE_SDECIMAL, decimal, static_cast<int>(std::size(decimal))) != 0,
          "Get decimal separator");
    check(GetLocaleInfoEx(locale_.c_str(), LOCALE_STHOUSAND, thousands, static_cast<int>(std::size(thousands))) != 0,
          "Get group separator");
    NUMBERFMTW format{decimals, 1, group ? 3u : 0u, decimal, thousands, 1};
    const auto input = std::format(L"{:.6f}", value);
    const int length = GetNumberFormatEx(locale_.c_str(), 0, input.c_str(), &format, nullptr, 0);
    check(length != 0, "GetNumberFormatEx");
    std::wstring output(length, L'\0');
    check(GetNumberFormatEx(locale_.c_str(), 0, input.c_str(), &format, output.data(), length) != 0,
          "GetNumberFormatEx");
    output.pop_back();
    return utf8(output);
}

}