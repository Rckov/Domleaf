use std::ffi::c_void;
use std::num::NonZeroIsize;

use engine_core::{RenderResult, RenderTargetHandle, SurfaceHandle};

use crate::document::document;
use crate::{
    Engine, EngineReadback, EngineRenderResult, NativeCallError, borrow_engine, free_bytes,
    into_owned_bytes, require_output, required, run_ffi_call, write_output,
};

fn surface(raw: u64) -> Result<SurfaceHandle, NativeCallError> {
    required(SurfaceHandle::from_raw(raw), "surface")
}

fn target(raw: u64) -> Result<RenderTargetHandle, NativeCallError> {
    required(RenderTargetHandle::from_raw(raw), "render target")
}

fn into_result(result: RenderResult) -> EngineRenderResult {
    EngineRenderResult {
        width: result.width,
        height: result.height,
    }
}

/// # Safety
///
/// `window` must be a live Win32 `HWND` that outlives the returned surface. `output` must
/// point to writable storage for one surface handle.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn engine_surface_create_win32(
    engine: *mut Engine,
    window: *mut c_void,
    width: u32,
    height: u32,
    output: *mut u64,
) -> u32 {
    run_ffi_call(engine, || {
        // SAFETY: required by the function contract.
        let mut engine = unsafe { borrow_engine(engine)? };
        require_output(output)?;
        let window = NonZeroIsize::new(window as isize)
            .ok_or_else(|| NativeCallError::invalid("window handle is null"))?;
        // SAFETY: the window outlives the surface by the function contract.
        let created = unsafe { engine.core.create_win32_surface(window, width, height)? };
        // SAFETY: checked above; writable by the function contract.
        unsafe { write_output(output, created.to_raw()) };
        Ok(())
    })
}

/// # Safety
///
/// `engine` must be a live pointer returned by `engine_new`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn engine_surface_resize(
    engine: *mut Engine,
    surface_handle: u64,
    width: u32,
    height: u32,
) -> u32 {
    run_ffi_call(engine, || {
        // SAFETY: required by the function contract.
        let mut engine = unsafe { borrow_engine(engine)? };
        engine
            .core
            .resize_surface(surface(surface_handle)?, width, height)?;
        Ok(())
    })
}

/// # Safety
///
/// `engine` must be a live pointer returned by `engine_new`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn engine_surface_destroy(engine: *mut Engine, surface_handle: u64) -> u32 {
    run_ffi_call(engine, || {
        // SAFETY: required by the function contract.
        let mut engine = unsafe { borrow_engine(engine)? };
        engine.core.destroy_surface(surface(surface_handle)?)?;
        Ok(())
    })
}

/// Renders and presents a frame; returns `ENGINE_STATUS_NO_FRAME` when the window has none.
///
/// # Safety
///
/// `output` must point to writable storage for one render result.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn engine_surface_render(
    engine: *mut Engine,
    document_handle: u64,
    surface_handle: u64,
    output: *mut EngineRenderResult,
) -> u32 {
    run_ffi_call(engine, || {
        // SAFETY: required by the function contract.
        let mut engine = unsafe { borrow_engine(engine)? };
        require_output(output)?;
        let result = engine
            .core
            .render_surface(document(document_handle)?, surface(surface_handle)?)?
            .ok_or_else(NativeCallError::no_frame)?;
        // SAFETY: checked above; writable by the function contract.
        unsafe { write_output(output, into_result(result)) };
        Ok(())
    })
}

/// # Safety
///
/// `output` must point to writable storage for one render target handle.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn engine_render_target_create(
    engine: *mut Engine,
    width: u32,
    height: u32,
    output: *mut u64,
) -> u32 {
    run_ffi_call(engine, || {
        // SAFETY: required by the function contract.
        let mut engine = unsafe { borrow_engine(engine)? };
        require_output(output)?;
        let created = engine.core.create_render_target(width, height)?;
        // SAFETY: checked above; writable by the function contract.
        unsafe { write_output(output, created.to_raw()) };
        Ok(())
    })
}

/// # Safety
///
/// `engine` must be a live pointer returned by `engine_new`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn engine_render_target_resize(
    engine: *mut Engine,
    target_handle: u64,
    width: u32,
    height: u32,
) -> u32 {
    run_ffi_call(engine, || {
        // SAFETY: required by the function contract.
        let mut engine = unsafe { borrow_engine(engine)? };
        engine
            .core
            .resize_render_target(target(target_handle)?, width, height)?;
        Ok(())
    })
}

/// # Safety
///
/// `engine` must be a live pointer returned by `engine_new`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn engine_render_target_destroy(
    engine: *mut Engine,
    target_handle: u64,
) -> u32 {
    run_ffi_call(engine, || {
        // SAFETY: required by the function contract.
        let mut engine = unsafe { borrow_engine(engine)? };
        engine.core.destroy_render_target(target(target_handle)?)?;
        Ok(())
    })
}

/// # Safety
///
/// `output` must point to writable storage for one render result.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn engine_render(
    engine: *mut Engine,
    document_handle: u64,
    target_handle: u64,
    output: *mut EngineRenderResult,
) -> u32 {
    run_ffi_call(engine, || {
        // SAFETY: required by the function contract.
        let mut engine = unsafe { borrow_engine(engine)? };
        require_output(output)?;
        let result = engine
            .core
            .render(document(document_handle)?, target(target_handle)?)?;
        // SAFETY: checked above; writable by the function contract.
        unsafe { write_output(output, into_result(result)) };
        Ok(())
    })
}

/// # Safety
///
/// `output` must point to writable storage for one readback result.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn engine_render_target_readback_rgba8(
    engine: *mut Engine,
    target_handle: u64,
    output: *mut EngineReadback,
) -> u32 {
    run_ffi_call(engine, || {
        // SAFETY: required by the function contract.
        let mut engine = unsafe { borrow_engine(engine)? };
        require_output(output)?;
        let readback = engine.core.readback_rgba8(target(target_handle)?)?;
        let result = EngineReadback {
            width: readback.width,
            height: readback.height,
            pixels: into_owned_bytes(readback.pixels),
        };
        // SAFETY: checked above; writable by the function contract.
        unsafe { write_output(output, result) };
        Ok(())
    })
}

/// # Safety
///
/// `readback` must be empty or have been returned by the native library and not freed before.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn engine_readback_free(readback: EngineReadback) {
    // SAFETY: forwarded from the function contract.
    unsafe { free_bytes(readback.pixels) };
}
