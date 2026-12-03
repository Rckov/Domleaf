#pragma once

#include <domleaf/diagnostics.hpp>
#include <domleaf/storage.hpp>

namespace domleaf {
class Connection;
/// Color scheme reported by the platform.
enum class PlatformTheme : std::uint32_t {
    /// The platform supplied no known theme.
    unspecified,

    /// The platform prefers a light color scheme.
    light,

    /// The platform prefers a dark color scheme.
    dark
};

/// Platform preferences observed together.
struct PlatformPreferencesSnapshot {
    /// Color scheme reported by the platform.
    PlatformTheme theme;

    /// True if reduced motion is requested, false if disabled, or an empty optional if unknown.
    std::optional<bool> reduced_motion;

    /// Tests the values for equality.
    /// @return True if the snapshots agree.
    bool operator==(const PlatformPreferencesSnapshot&) const = default;
};

/// Provides the current desktop preferences and change notifications.
class PlatformPreferences final {
public:
    /// Most recently observed platform preferences.
    /// @return A copy of the latest snapshot.
    DOMLEAF_HOST_API PlatformPreferencesSnapshot current() const;

    /// Subscribes to preference changes on the UI thread.
    /// The returned connection controls the subscription.
    /// @param handler Callback invoked for this subscription.
    /// @return A connection that controls this subscription.
    DOMLEAF_HOST_API Connection on_changed(std::function<void(const PlatformPreferencesSnapshot&)> handler) const;
private:
    friend class Application;
    explicit PlatformPreferences(Application& app) : app_(app) {}
    Application& app_;
};

/// Action accepted by the file manager.
enum class RevealResult : std::uint32_t {
    /// The file manager accepted a request to select the item.
    selection_requested = 1,

    /// The file manager opened the containing folder.
    container_opened
};

/// Desktop actions submitted on the application thread. A successful launch means the system accepted the target. Cancellation cannot undo an accepted external launch.
class DesktopIntegration final {
public:
    /// Asks the platform to open a URI with its registered handler. The URI must use HTTP, HTTPS or mailto.
    /// @param uri Absolute URI to pass to the platform.
    /// @param complete Runs when the platform accepts the launch request. Cancellation and failure are reported through the same callback.
    /// @throws Error If submission is rejected. Failures after acceptance reach the completion callback.
    /// @return A handle for canceling the accepted operation.
    DOMLEAF_HOST_API Operation open_uri(std::string uri, Completion<void> complete) const;

    /// Asks the platform to open the selected storage item.
    /// @param item Storage item to open or reveal.
    /// @param complete Runs when the platform accepts the request to open the item. Cancellation and failure are reported through the same callback.
    /// @throws Error If submission is rejected. Failures after acceptance reach the completion callback.
    /// @return A handle for canceling the accepted operation.
    DOMLEAF_HOST_API Operation open_item(StorageItem item, Completion<void> complete) const;

    /// Asks the file manager to show the selected storage item.
    /// @param item Storage item to open or reveal.
    /// @param complete Receives the action accepted by the file manager. Cancellation and failure are reported through the same callback.
    /// @throws Error If submission is rejected. Failures after acceptance reach the completion callback.
    /// @return A handle for canceling the accepted operation.
    DOMLEAF_HOST_API Operation reveal(StorageItem item, Completion<RevealResult> complete) const;
private:
    friend class Application;
    explicit DesktopIntegration(Application& app) : app_(app) {}
    Application& app_;
};

/// A service or preference that the application can query for availability.
enum class PlatformCapability : std::uint32_t {
    /// Choose a single file.
    open_file = 0,

    /// Choose multiple files.
    open_files = 1,

    /// Choose a single folder.
    open_folder = 2,

    /// Choose multiple folders.
    open_folders = 3,

    /// Choose a file destination.
    save_file = 4,

    /// Show a window-owned message.
    message_dialog = 5,

    /// Open a selected file for reading.
    read_storage = 6,

    /// Open a selected file for writing.
    write_storage = 7,

    /// Launch a URI in its registered handler.
    open_uri = 8,

    /// Open a selected item with its registered handler.
    open_item = 9,

    /// Show an item in its file manager.
    reveal_item = 10,

    /// Read or replace plain text on the clipboard.
    clipboard_text = 11,

    /// Read the platform color scheme.
    theme = 12,

    /// Read the platform preference for reduced motion.
    reduced_motion = 13,
};

/// Availability at query time. The platform can change before a subsequent operation.
class PlatformCapabilities final {
public:
    /// Checks the availability recorded in this snapshot.
    /// @param capability Service or preference to look up.
    /// @return True if the service was available when queried.
    /// @throws Error If the capability identifier is unknown.
    bool is_available(PlatformCapability capability) const {
        const auto index = static_cast<std::uint32_t>(capability);
        if (index > 13) throw Error(ErrorCode::invalid_argument, "Unknown platform capability.");
        return (available_ & (std::uint64_t{1} << index)) != 0;
    }

    /// Whether the save picker can omit its overwrite prompt.
    /// @return True if the platform honors that option.
    bool can_disable_overwrite_confirmation() const noexcept { return disable_overwrite_; }
private:
    friend class Application;
    PlatformCapabilities(std::uint64_t available, bool disable_overwrite)
        : available_(available), disable_overwrite_(disable_overwrite) {}
    std::uint64_t available_;
    bool disable_overwrite_;
};
}
