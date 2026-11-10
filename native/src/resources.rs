use engine_core::{ResourceHandle, ResourceKind, ResourceSource};

use crate::{
    ENGINE_RESOURCE_AUTHOR_STYLESHEET, ENGINE_RESOURCE_FONT, ENGINE_RESOURCE_RASTER_IMAGE,
    ENGINE_RESOURCE_SVG_DOCUMENT, Engine, EngineResourceSource, NativeCallError, borrow_engine,
    read_slice, read_utf8, require_output, required, run_ffi_call, write_output,
};

fn resource(raw: u64) -> Result<ResourceHandle, NativeCallError> {
    required(ResourceHandle::from_raw(raw), "resource")
}

/// # Safety
///
/// Pointers in `source` must remain valid for this call.
unsafe fn convert_resource_source(
    source: &EngineResourceSource,
) -> Result<ResourceSource, NativeCallError> {
    let kind = match source.kind {
        ENGINE_RESOURCE_AUTHOR_STYLESHEET => ResourceKind::AuthorStylesheet,
        ENGINE_RESOURCE_RASTER_IMAGE => ResourceKind::RasterImage,
        ENGINE_RESOURCE_SVG_DOCUMENT => ResourceKind::SvgDocument,
        ENGINE_RESOURCE_FONT => ResourceKind::Font,
        _ => return Err(NativeCallError::invalid("unknown resource kind")),
    };
    // SAFETY: forwarded from the function contract.
    let (uri, bytes) = unsafe {
        (
            read_utf8(source.uri)?,
            read_slice(source.data, source.length, "resource data")?.to_vec(),
        )
    };
    Ok(ResourceSource { uri, kind, bytes })
}

/// # Safety
///
/// Source pointers must remain valid for this call. `output` must be writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn engine_resource_register(
    engine: *mut Engine,
    source: EngineResourceSource,
    output: *mut u64,
) -> u32 {
    run_ffi_call(engine, || {
        // SAFETY: required by the function contract.
        let mut engine = unsafe { borrow_engine(engine)? };
        require_output(output)?;
        // SAFETY: required by the function contract.
        let source = unsafe { convert_resource_source(&source)? };
        let handle = engine.core.register_resource(source)?;
        // SAFETY: checked above; writable by the function contract.
        unsafe { write_output(output, handle.to_raw()) };
        Ok(())
    })
}

/// # Safety
///
/// Source pointers must remain valid for this call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn engine_resource_replace(
    engine: *mut Engine,
    resource_handle: u64,
    source: EngineResourceSource,
) -> u32 {
    run_ffi_call(engine, || {
        // SAFETY: required by the function contract.
        let mut engine = unsafe { borrow_engine(engine)? };
        // SAFETY: required by the function contract.
        let source = unsafe { convert_resource_source(&source)? };
        engine
            .core
            .replace_resource(resource(resource_handle)?, source)?;
        Ok(())
    })
}

/// # Safety
///
/// `engine` must be a live pointer returned by `engine_new`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn engine_resource_remove(engine: *mut Engine, resource_handle: u64) -> u32 {
    run_ffi_call(engine, || {
        // SAFETY: required by the function contract.
        let mut engine = unsafe { borrow_engine(engine)? };
        engine.core.remove_resource(resource(resource_handle)?)?;
        Ok(())
    })
}
