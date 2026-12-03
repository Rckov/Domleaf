#pragma once

#include <domleaf/operation.hpp>
#include <domleaf/storage.hpp>
#include <optional>
#include <string>

namespace domleaf {
/// Extensions are written without dots. Selection filters describe the picker UI.
struct FileTypeFilter {
    /// Label displayed for this file type.
    std::string display_name;

    std::vector<std::string> extensions, ///< Filename extensions offered by this filter.
                             mime_types; ///< Media types used to select matching files.
};

/// Selection options for opening files.
struct FileOpenOptions {
    /// Caption displayed by the platform.
    std::string title;

    /// Whether the user may select more than one item.
    bool allow_multiple = false;

    /// Advisory location from this application. Windows may choose a different folder.
    std::optional<StorageFolder> suggested_start_folder;

    /// Filters offered in the picker. The caller still validates the selected file.
    std::vector<FileTypeFilter> file_type_filters;
};

/// Selection options for opening folders.
struct FolderOpenOptions {
    /// Caption displayed by the platform.
    std::string title;

    /// Whether the user may select more than one item.
    bool allow_multiple = false;

    /// Preferred initial folder. The platform may choose another location.
    std::optional<StorageFolder> suggested_start_folder;
};

/// Options for choosing a destination file.
struct FileSaveOptions {
    /// Caption displayed by the platform.
    std::string title;

    /// Preferred initial folder. The platform may choose another location.
    std::optional<StorageFolder> suggested_start_folder;

    /// Initial filename offered for editing.
    std::string suggested_file_name;

    /// File types offered in the save dialog.
    std::vector<FileTypeFilter> file_type_choices;

    /// Preferred extension for the proposed filename.
    std::string default_extension;

    /// Whether to ask before choosing an existing destination.
    bool confirm_overwrite = true;
};

/// Button combinations supported by a message dialog.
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

/// Choice returned by a message dialog.
enum class MessageResult : std::uint32_t {
    /// The OK button.
    ok = 1,

    /// The user chose Cancel or dismissed a dialog that permits cancellation.
    cancel,

    /// The user chose Yes.
    yes,

    /// The user chose No.
    no
};

/// Text and button choices for a window-owned message.
struct MessageOptions {

    std::string title, ///< Caption displayed by the platform.
                text; ///< Message displayed to the user.

    /// Buttons offered to the user.
    MessageButtons buttons = MessageButtons::ok;

    /// Button activated by Enter, or an empty optional for the dialog default.
    std::optional<MessageResult> default_button;
};
}
