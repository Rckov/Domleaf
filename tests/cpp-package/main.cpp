#include <domleaf/application.hpp>
#include <domleaf.h>

#include <cstddef>
#include <cstring>
#include <stdexcept>

static_assert(sizeof(void*) == 8);
static_assert(sizeof(DomleafBytes) == 16);
static_assert(sizeof(DomleafStringView) == 16);
static_assert(sizeof(DomleafValue) == 48);
static_assert(offsetof(DomleafValue, integer) == 8);
static_assert(offsetof(DomleafValue, text) == 24);
static_assert(offsetof(DomleafValue, object) == 40);
static_assert(sizeof(DomleafAttribute) == 32);
static_assert(sizeof(DomleafWindowOptions) == 56);
static_assert(offsetof(DomleafWindowOptions, icon_path) == 40);
static_assert(sizeof(DomleafHostCallbacks) == 152);
static_assert(sizeof(DomleafEvent) == 272);
static_assert(offsetof(DomleafEvent, target) == 80);
static_assert(offsetof(DomleafEvent, modifiers) == 104);
static_assert(offsetof(DomleafEvent, client_x) == 128);
static_assert(offsetof(DomleafEvent, cancelable) == 264);

int main() {
    if (domleaf_abi_version() != DOMLEAF_ABI_VERSION) return 1;
    for (int index = 0; index < 100; ++index) {
        if (domleaf_wake(nullptr) != DOMLEAF_STATUS_INVALID_ARGUMENT) return 2;
        const auto error = domleaf_last_error_message();
        const bool matches = error.length == 22 &&
            std::memcmp(error.data, "engine pointer is null", error.length) == 0;
        domleaf_bytes_free(error);
        if (!matches) return 3;
    }
    bool dispatched = false;
    domleaf::Application application([](std::string_view) -> std::optional<std::string> {
        return std::nullopt;
    });
    application.post([&] {
        dispatched = true;
        throw std::runtime_error("callback boundary");
    });
    try {
        application.run();
        return 4;
    } catch (const std::runtime_error& error) {
        return dispatched && std::strcmp(error.what(), "callback boundary") == 0 ? 0 : 5;
    }
}