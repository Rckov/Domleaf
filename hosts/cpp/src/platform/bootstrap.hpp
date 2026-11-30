#pragma once

namespace domleaf::detail {

class PlatformBootstrap {
public:
    PlatformBootstrap();
    ~PlatformBootstrap();
    PlatformBootstrap(const PlatformBootstrap&) = delete;
    PlatformBootstrap& operator=(const PlatformBootstrap&) = delete;
};

}
