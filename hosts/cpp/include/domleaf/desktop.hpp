#pragma once

#include <domleaf/diagnostics.hpp>
#include <domleaf/storage.hpp>

namespace domleaf {
class Connection;
enum class PlatformTheme : std::uint32_t { unspecified, light, dark };
struct PlatformPreferencesSnapshot {
    PlatformTheme theme;
    std::optional<bool> reduced_motion;
    bool operator==(const PlatformPreferencesSnapshot&) const = default;
};
class PlatformPreferences final {
public:
    DOMLEAF_HOST_API PlatformPreferencesSnapshot current() const;
    // The connection controls this subscription. Notifications run on the UI thread.
    DOMLEAF_HOST_API Connection on_changed(std::function<void(const PlatformPreferencesSnapshot&)> handler) const;
private:
    friend class Application;
    explicit PlatformPreferences(Application& app) : app_(app) {}
    Application& app_;
};
enum class RevealResult : std::uint32_t { selection_requested = 1, container_opened };
class DesktopIntegration final {
public:
    // Submit on the application thread. Success means that the OS accepted the request.
    DOMLEAF_HOST_API Operation open_uri(std::string uri, Completion<void> complete) const;
    DOMLEAF_HOST_API Operation open_item(StorageItem item, Completion<void> complete) const;
    DOMLEAF_HOST_API Operation reveal(StorageItem item, Completion<RevealResult> complete) const;
private:
    friend class Application;
    explicit DesktopIntegration(Application& app) : app_(app) {}
    Application& app_;
};
enum class PlatformCapability : std::uint32_t {
    open_file = 0, open_files = 1, open_folder = 2, open_folders = 3, save_file = 4,
    message_dialog = 5, read_storage = 6, write_storage = 7, open_uri = 8, open_item = 9,
    reveal_item = 10, clipboard_text = 11, theme = 12, reduced_motion = 13,
};

// A snapshot of this engine's available operations at the time of the query.
class PlatformCapabilities final {
public:
    bool is_available(PlatformCapability capability) const {
        const auto index = static_cast<std::uint32_t>(capability);
        if (index > 13) throw Error(ErrorCode::invalid_argument, "Unknown platform capability.");
        return (available_ & (std::uint64_t{1} << index)) != 0;
    }
    bool can_disable_overwrite_confirmation() const noexcept { return disable_overwrite_; }
private:
    friend class Application;
    PlatformCapabilities(std::uint64_t available, bool disable_overwrite)
        : available_(available), disable_overwrite_(disable_overwrite) {}
    std::uint64_t available_;
    bool disable_overwrite_;
};
}
