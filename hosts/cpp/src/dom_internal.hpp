#pragma once

#include <domleaf/dom.hpp>
#include <domleaf.h>

#include <thread>

namespace domleaf::detail {

inline DomleafStringView bytes(std::string_view text) {
    return {reinterpret_cast<const std::uint8_t*>(text.data()), text.size()};
}

void check(DomleafStatus status);

struct DomScope {
    DomleafDocument* document;
    DomleafEvent* event = nullptr;
    bool prevented = false;
    std::thread::id thread = std::this_thread::get_id();

    DomleafDocument* get() const;
};

class DomAccess {
public:
    explicit DomAccess(DomleafDocument* document);
    ~DomAccess();
    DomAccess(const DomAccess&) = delete;
    DomAccess& operator=(const DomAccess&) = delete;
    Document document() const;
    DomEvent event(DomleafEvent& event) const;

private:
    std::shared_ptr<DomScope> scope_;
};

}