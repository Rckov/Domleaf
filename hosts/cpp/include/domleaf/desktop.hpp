#pragma once

#include <domleaf/diagnostics.hpp>

namespace domleaf {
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
