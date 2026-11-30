#pragma once

#include <domleaf/operation.hpp>
#include <domleaf/storage.hpp>
#include <optional>
#include <string>

namespace domleaf {
/// A named set of filename extensions or media types.
/// Extensions omit the leading dot. Filters guide selection and do not validate returned items.
struct FileTypeFilter {
    /// Label shown in the picker.
    std::string display_name;

    /// Filename extensions without leading dots and MIME types the picker can offer.
    std::vector<std::string> extensions, mime_types;
};

/// Options for choosing one or more files.
/// Start folders must belong to this application. The picker may choose a different location.
struct FileOpenOptions {
    /// Caption displayed by the picker.
    std::string title;

    /// Whether the user may choose several files.
    bool allow_multiple = false;

    /// Preferred starting folder, if available.
    std::optional<StorageFolder> suggested_start_folder;

    /// Filters offered to the user.
    std::vector<FileTypeFilter> file_type_filters;
};

/// Options for choosing one or more folders.
struct FolderOpenOptions {
    /// Caption displayed by the picker.
    std::string title;

    /// Whether the user may choose several folders.
    bool allow_multiple = false;

    /// Preferred starting folder from this application. The platform can choose another.
    std::optional<StorageFolder> suggested_start_folder;
};

/// Options for choosing a save destination.
/// Selecting a name grants access. Creation, truncation and append occur only at open_write.
struct FileSaveOptions {
    /// Caption displayed by the picker.
    std::string title;

    /// Preferred starting folder from this application.
    std::optional<StorageFolder> suggested_start_folder;

    /// Initial filename offered for editing.
    std::string suggested_file_name;

    /// File types offered to the user.
    std::vector<FileTypeFilter> file_type_choices;

    /// Preferred extension for the proposed filename.
    std::string default_extension;

    /// Whether the picker prompts before selecting an existing file.
    bool confirm_overwrite = true;
};

/// Buttons offered by a message dialog.
enum class MessageButtons : std::uint32_t {
    /// The OK button.
    ok = 1,

    /// Offers OK and Cancel.
    ok_cancel,

    /// Offers Yes and No.
    yes_no,

    /// Offers Yes, No and Cancel.
    yes_no_cancel
};

/// Choice made in a message dialog.
enum class MessageResult : std::uint32_t {
    /// The OK button.
    ok = 1,

    /// The user chose Cancel.
    cancel,

    /// The user chose Yes.
    yes,

    /// The user chose No.
    no
};

/// Contents and button configuration for an owner-modal message.
struct MessageOptions {
    /// Dialog caption and message body in UTF-8.
    std::string title, text;

    /// Button set offered to the user.
    MessageButtons buttons = MessageButtons::ok;

    /// Choice activated by Enter, or an empty optional for the dialog default.
    std::optional<MessageResult> default_button;
};
}
