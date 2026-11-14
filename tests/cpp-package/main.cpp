#include <domleaf/application.hpp>
#include <domleaf.h>

int main() {
    return domleaf_abi_version() == DOMLEAF_ABI_VERSION ? 0 : 1;
}