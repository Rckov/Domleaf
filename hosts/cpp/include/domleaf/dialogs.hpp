#pragma once

#include <domleaf/operation.hpp>
#include <domleaf/storage.hpp>
#include <optional>
#include <string>

namespace domleaf {
// Extensions omit the leading dot. Filters guide selection and do not validate returned items.
struct FileTypeFilter {
    std::string display_name;
    std::vector<std::string> extensions, mime_types;
};
// Start folders must belong to this application. The picker may choose a different location.
struct FileOpenOptions {
    std::string title;
    bool allow_multiple = false;
    std::optional<StorageFolder> suggested_start_folder;
    std::vector<FileTypeFilter> file_type_filters;
};
struct FolderOpenOptions {
    std::string title;
    bool allow_multiple = false;
    std::optional<StorageFolder> suggested_start_folder;
};
// Selecting a name grants access. Creation, truncation and append occur only at open_write.
struct FileSaveOptions {
    std::string title;
    std::optional<StorageFolder> suggested_start_folder;
    std::string suggested_file_name;
    std::vector<FileTypeFilter> file_type_choices;
    std::string default_extension;
    bool confirm_overwrite = true;
};
enum class MessageButtons : std::uint32_t { ok = 1, ok_cancel, yes_no, yes_no_cancel };
enum class MessageResult : std::uint32_t { ok = 1, cancel, yes, no };
struct MessageOptions {
    std::string title, text;
    MessageButtons buttons = MessageButtons::ok;
    std::optional<MessageResult> default_button;
};
}
