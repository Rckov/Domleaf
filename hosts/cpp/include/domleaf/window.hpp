#pragma once

#include <cstdint>
#include <string>

namespace domleaf {

using WindowId = std::uint64_t;
enum class WindowChrome { native, custom };

struct WindowOptions {
    std::string title;
    int width = 960;
    int height = 640;
    int min_width = 0;
    int min_height = 0;
    WindowChrome chrome = WindowChrome::native;
    bool resizable = true;
    bool maximized = false;
    std::string icon_path;
};

}
