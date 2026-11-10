use engine_core::{DiagnosticCode, DiagnosticSeverity, DocumentHandle, NodeHandle};

use crate::{
    ENGINE_DIAGNOSTIC_BINDING_ERROR, ENGINE_DIAGNOSTIC_CAPABILITY_UNAVAILABLE,
    ENGINE_DIAGNOSTIC_DEVICE_LOST, ENGINE_DIAGNOSTIC_INFORMATION,
    ENGINE_DIAGNOSTIC_MISSING_RESOURCE, ENGINE_DIAGNOSTIC_RENDERER_INITIALIZED,
    ENGINE_DIAGNOSTIC_WARNING, Engine, EngineDiagnostic, EngineDiagnosticArray,
    EngineDiagnosticContext, borrow_engine, free_bytes, into_owned_bytes, leak_slice,
    reclaim_slice, require_output, run_ffi_call, write_output,
};

fn convert_diagnostic_code(code: DiagnosticCode) -> u32 {
    match code {
        DiagnosticCode::RendererInitialized => ENGINE_DIAGNOSTIC_RENDERER_INITIALIZED,
        DiagnosticCode::MissingResource => ENGINE_DIAGNOSTIC_MISSING_RESOURCE,
        DiagnosticCode::CapabilityUnavailable => ENGINE_DIAGNOSTIC_CAPABILITY_UNAVAILABLE,
        DiagnosticCode::DeviceLost => ENGINE_DIAGNOSTIC_DEVICE_LOST,
        DiagnosticCode::BindingError => ENGINE_DIAGNOSTIC_BINDING_ERROR,
    }
}

fn convert_diagnostic_severity(severity: DiagnosticSeverity) -> u32 {
    match severity {
        DiagnosticSeverity::Information => ENGINE_DIAGNOSTIC_INFORMATION,
        DiagnosticSeverity::Warning => ENGINE_DIAGNOSTIC_WARNING,
    }
}

/// # Safety
///
/// `output` must point to writable storage for one diagnostic array.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn engine_diagnostics_drain(
    engine: *mut Engine,
    output: *mut EngineDiagnosticArray,
) -> u32 {
    run_ffi_call(engine, || {
        // SAFETY: required by the function contract.
        let mut engine = unsafe { borrow_engine(engine)? };
        require_output(output)?;
        let diagnostics = engine
            .core
            .drain_diagnostics()?
            .into_iter()
            .map(|diagnostic| {
                let context = diagnostic
                    .context
                    .into_iter()
                    .map(|entry| EngineDiagnosticContext {
                        key: into_owned_bytes(entry.key.into_bytes()),
                        value: into_owned_bytes(entry.value.into_bytes()),
                    })
                    .collect();
                let (context, context_length) = leak_slice(context);
                EngineDiagnostic {
                    code: convert_diagnostic_code(diagnostic.code),
                    severity: convert_diagnostic_severity(diagnostic.severity),
                    document: diagnostic.document.map_or(0, DocumentHandle::to_raw),
                    node: diagnostic.node.map_or(0, NodeHandle::to_raw),
                    message: into_owned_bytes(diagnostic.message.into_bytes()),
                    context,
                    context_length,
                }
            })
            .collect();
        let (data, length) = leak_slice(diagnostics);
        // SAFETY: checked above; writable by the function contract.
        unsafe { write_output(output, EngineDiagnosticArray { data, length }) };
        Ok(())
    })
}

/// # Safety
///
/// `diagnostics` must be empty or have been returned by `engine_diagnostics_drain` and not
/// freed before.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn engine_diagnostics_free(diagnostics: EngineDiagnosticArray) {
    // SAFETY: every pointer comes from `engine_diagnostics_drain` by the function contract.
    unsafe {
        let Some(diagnostics) = reclaim_slice(diagnostics.data, diagnostics.length) else {
            return;
        };
        for diagnostic in diagnostics.iter() {
            free_bytes(diagnostic.message);
            if let Some(context) = reclaim_slice(diagnostic.context, diagnostic.context_length) {
                for entry in context.iter() {
                    free_bytes(entry.key);
                    free_bytes(entry.value);
                }
            }
        }
    }
}
