#include <domleaf.h>
#include <objbase.h>
#include <stddef.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

_Static_assert(sizeof(DomleafOperationResult) == 56 && offsetof(DomleafOperationResult, native_error) == 40, "result layout");
_Static_assert(offsetof(DomleafOperationResult, value) == 32, "payload offset");
_Static_assert(sizeof(DomleafCompletion) == 24, "callback table layout");
_Static_assert(sizeof(DomleafCapabilities) == 16, "capability layout");

static uint8_t get_property(void *user_data, uint64_t object, DomleafStringView name, DomleafValue *result) { abort(); }
static uint8_t set_property(void *user_data, uint64_t object, DomleafStringView name, const DomleafValue *value) { abort(); }
static uint8_t can_execute(void *user_data, uint64_t command, const DomleafValue *parameter, uint8_t *result) { abort(); }
static uint8_t execute(void *user_data, uint64_t command, const DomleafValue *parameter, DomleafEvent *event, DomleafDocument *document) { abort(); }
static uint8_t convert(void *user_data, DomleafStringView converter, const DomleafValue *value, DomleafValue *result) { abort(); }
static uint8_t list_length(void *user_data, uint64_t object, int64_t *result) { abort(); }
static uint8_t list_item(void *user_data, uint64_t object, uint64_t index, DomleafValue *result) { abort(); }
static uint8_t display(void *user_data, uint64_t object, DomleafStringView *result) { abort(); }
static uint8_t equals(void *user_data, uint64_t left, uint64_t right, uint8_t *result) { abort(); }
static uint8_t create_component(void *user_data, DomleafStringView tag, const DomleafAttribute *attributes, size_t attributes_length, DomleafValue *result) { abort(); }
static void retain(void *user_data, uint64_t object) { abort(); }
static void release(void *user_data, uint64_t object) { abort(); }
static void error_message(void *user_data, DomleafStringView *message) { abort(); }
static uint8_t load_resource(void *user_data, DomleafStringView uri, DomleafStringView *bytes, uint8_t *found) { abort(); }
static void report(void *user_data, const DomleafDiagnostic *diagnostic) { abort(); }
static void dispatch_posted(void *user_data) { abort(); }
static void window_event(void *user_data, uint64_t window, uint32_t kind, DomleafStringView detail, double width, double height, uint32_t state, uint64_t ticket) { abort(); }

static const DomleafHostCallbacks host = {
    .get_property = get_property,
    .set_property = set_property,
    .can_execute = can_execute,
    .execute = execute,
    .convert = convert,
    .list_length = list_length,
    .list_item = list_item,
    .display = display,
    .equals = equals,
    .create_component = create_component,
    .retain = retain,
    .release = release,
    .error_message = error_message,
    .load_resource = load_resource,
    .report = report,
    .dispatch_posted = dispatch_posted,
    .window_event = window_event,
};

typedef struct Probe {
    uint64_t id;
    DWORD thread;
    unsigned outcome, reason, calls, releases;
} Probe;

static void complete(void *context, uint64_t id, const DomleafOperationResult *result) {
    Probe *probe = context;
    if (probe->calls++ || probe->releases || probe->id != id || GetCurrentThreadId() != probe->thread) abort();
    if (result->outcome != probe->outcome || result->reason != probe->reason) abort();
    if (probe->outcome == DOMLEAF_OPERATION_SUCCEEDED) {
        if (!result->value) abort();
        const DomleafCapabilities *snapshot = result->value;
        if (snapshot->can_disable_overwrite_confirmation > 1) abort();
    } else if (result->value) abort();
}

static void released(void *context) {
    Probe *probe = context;
    if (probe->releases++ || probe->calls != 1 || GetCurrentThreadId() != probe->thread) abort();
}

typedef struct DeferredDocument {
    Domleaf *engine;
    uint64_t owner, child, close_id, dom_id;
    unsigned opened, decision, dom, close_releases, dom_releases;
} DeferredDocument;

static DomleafStringView page_uri(void) {
    static const uint8_t uri[] = "memory:/deferred.html";
    return (DomleafStringView){uri, sizeof(uri) - 1};
}

static uint8_t load_page(void *ctx, DomleafStringView uri, DomleafStringView *bytes, uint8_t *found) {
    static const uint8_t html[] = "<body><button>Child</button></body>";
    *bytes = (DomleafStringView){html, sizeof(html) - 1};
    *found = 1;
    return 1;
}

static void deferred_complete(void *ctx, uint64_t id, const DomleafOperationResult *result) {
    DeferredDocument *probe = ctx;
    if (result->outcome != DOMLEAF_OPERATION_SUCCEEDED || !result->value) abort();
    if (id == probe->close_id) {
        if (*(const uint8_t*)result->value || probe->decision++) abort();
    } else {
        if (id != probe->dom_id || probe->opened != 1 || probe->dom++) abort();
        static const uint8_t button[] = "button";
        DomleafNodes nodes = {0};
        if (domleaf_dom_query((DomleafDocument*)result->value, 0, (DomleafStringView){button, sizeof(button)-1}, 1, &nodes)
            || nodes.length != 1) abort();
        domleaf_nodes_free(nodes);
        if (domleaf_operation_cancel(probe->engine, id) || domleaf_quit(probe->engine)) abort();
    }
}

static void decision_release(void *ctx) {
    DeferredDocument *probe = ctx;
    if (probe->decision != 1 || probe->close_releases++ || domleaf_operation_cancel(probe->engine, probe->close_id)) abort();
}

static void document_release(void *ctx) {
    DeferredDocument *probe = ctx;
    if (probe->dom != 1 || probe->dom_releases++ || domleaf_operation_cancel(probe->engine, probe->dom_id)) abort();
}

static void deferred_event(void *ctx, uint64_t window, uint32_t kind, DomleafStringView detail,
    double width, double height, uint32_t state, uint64_t ticket) {
    DeferredDocument *probe = ctx;
    if (kind == DOMLEAF_WINDOW_OPENED && window == probe->owner) {
        DomleafCompletion close = {probe, deferred_complete, decision_release};
        DomleafCompletion dom = {probe, deferred_complete, document_release};
        DomleafWindowOptions options = domleaf_window_options_init();
        options.owner = window;
        if (domleaf_window_request_close(probe->engine, window, close, &probe->close_id) ||
            domleaf_window_open(probe->engine, page_uri(), 0, &options, &probe->child) ||
            domleaf_window_update_dom(probe->engine, probe->child, dom, &probe->dom_id)) abort();
    } else if (kind == DOMLEAF_WINDOW_CLOSING) {
        if (domleaf_window_vote(probe->engine, window, ticket, 0)) abort();
    } else if (kind == DOMLEAF_WINDOW_OPENED && window == probe->child) {
        ++probe->opened;
    }
}

static int deferred_document(void) {
    DeferredDocument probe = {0};
    DomleafHostCallbacks callbacks = host;
    callbacks.user_data = &probe;
    callbacks.load_resource = load_page;
    callbacks.window_event = deferred_event;
    DomleafWindowOptions options = domleaf_window_options_init();
    if (domleaf_new(&callbacks, &probe.engine) ||
        domleaf_window_open(probe.engine, page_uri(), 0, &options, &probe.owner) ||
        domleaf_run(probe.engine) || domleaf_free(probe.engine)) return 1;
    return !(probe.decision == 1 && probe.dom == 1 && probe.opened == 1 && probe.close_releases == 1 && probe.dom_releases == 1);
}

int main(int argc, char **argv) {
    if (argc > 2) return 1;
    if (domleaf_abi_version() != DOMLEAF_ABI_VERSION) return 1;
    if (FAILED(CoInitializeEx(NULL, COINIT_APARTMENTTHREADED))) return 2;
    if (argc == 2 && strcmp(argv[1], "deferred") == 0) {
        int status = deferred_document();
        CoUninitialize();
        return status;
    }
    if (argc == 2 && strcmp(argv[1], "dispose") != 0) return 1;
    Domleaf *engine = NULL;
    if (domleaf_new(&host, &engine)) return 3;
    int dispose = argc == 2;
    Probe success = {.thread = GetCurrentThreadId(),
                     .outcome = dispose ? DOMLEAF_OPERATION_CANCELED : DOMLEAF_OPERATION_SUCCEEDED,
                     .reason = dispose ? DOMLEAF_CANCEL_APPLICATION_STOPPING : 0};
    Probe canceled = {.thread = success.thread, .outcome = DOMLEAF_OPERATION_CANCELED, .reason = DOMLEAF_CANCEL_REQUESTED};
    DomleafCompletion first = {&success, complete, released}, second = {&canceled, complete, released};
    DomleafCompletion invalid = {&success, complete, NULL};
    uint64_t rejected = 123;
    if (domleaf_get_capabilities(engine, invalid, &rejected) != DOMLEAF_STATUS_INVALID_ARGUMENT || rejected) return 4;
    if (domleaf_get_capabilities(engine, first, &success.id) || !success.id || success.calls) return 5;
    if (domleaf_get_capabilities(engine, second, &canceled.id) || canceled.id <= success.id || canceled.calls) return 6;
    if (domleaf_operation_cancel(engine, canceled.id) || domleaf_operation_cancel(engine, canceled.id)) return 7;
    if (!dispose) {
        if (domleaf_run(engine) || domleaf_operation_cancel(engine, success.id)) return 8;
        rejected = 123;
        if (domleaf_get_capabilities(engine, first, &rejected) != DOMLEAF_STATUS_INVALID_STATE || rejected) return 9;
    }
    if (domleaf_free(engine)) return 10;
    CoUninitialize();
    if (success.releases != 1 || canceled.releases != 1) return 11;
    puts("PASS C ABI operation ownership");
    return 0;
}
