#pragma once

#include "model.hpp"

#include <filesystem>

namespace taskmgr {

struct Preferences {
    std::string language = "en";
    std::string theme = "light";
    int interval = 1000;
    bool bit_rates = false;
};

class Resources {
public:
    explicit Resources(std::filesystem::path directory);
    std::optional<std::string> load(std::string_view uri) const;
    std::string process_icon(std::optional<std::string_view> path);
    void forget_icons(const std::vector<std::wstring>& running);
    Preferences load_settings() const;
    void save_settings(const Preferences& settings) const;

private:
    std::filesystem::path directory_;
    std::map<std::wstring, std::string, std::less<>> icons_;
    std::map<std::string, std::string, std::less<>> images_;
    std::uint64_t next_icon_ = 0;
};

class Strings final : public domleaf::Model {
public:
    explicit Strings(const Resources& resources);
    void load(std::string_view language);
    Value get(std::string_view name) const override;
    const std::string& lookup(std::string_view name) const;
    std::string format(double number, unsigned decimals, bool group = false) const;

private:
    using Dictionary = std::map<std::string, std::string, std::less<>>;
    Dictionary read(std::string_view language) const;
    const Resources& resources_;
    Dictionary english_;
    Dictionary translated_;
    std::wstring locale_ = L"en-US";
};

void add_converters(domleaf::Application& app, Resources& resources, const Strings& strings, const Preferences& settings);

}