use crate::runtime::operation::{Completion, Work};
use crate::{CallError, Engine, EngineStringView, Shared, call, owned, read_text, storage::Item};
use std::sync::Arc;

/// File type label, extensions and media types borrowed on submission.
#[repr(C)]
pub struct Filter {
    /// Provider or model name.
    pub name: EngineStringView,

    /// Array of filename extensions without leading dots.
    pub extensions: *const EngineStringView,

    /// Number of extension views.
    pub extension_count: usize,

    /// Array of MIME type views.
    pub mime_types: *const EngineStringView,

    /// Number of MIME type views.
    pub mime_count: usize,
}

/// Options for choosing files, folders or a save destination.
#[repr(C)]
pub struct PickerOptions {
    /// Picker kind: file, folder or save destination.
    pub kind: u32,

    /// Nonzero to permit multiple selections.
    pub multiple: u8,

    /// Nonzero to request overwrite confirmation.
    pub overwrite: u8,

    /// Window or dialog caption in UTF-8.
    pub title: EngineStringView,

    /// Initial filename offered by the save picker.
    pub filename: EngineStringView,

    /// Preferred filename extension.
    pub extension: EngineStringView,

    /// Preferred starting folder, or null.
    pub folder: *const Item,

    /// Borrowed array of file type filters.
    pub filters: *const Filter,

    /// Number of filters in the array.
    pub filter_count: usize,
}
#[repr(C)]
pub(crate) struct Items {
    pub(crate) data: *const *const Item,
    pub(crate) length: usize,
}
pub(crate) struct Options {
    pub(crate) kind: u32,
    pub(crate) multiple: bool,
    pub(crate) overwrite: bool,
    pub(crate) title: String,
    pub(crate) filename: String,
    pub(crate) extension: String,
    pub(crate) folder: String,
    pub(crate) filters: Vec<(String, String)>,
}
unsafe fn array<'a, T>(p: *const T, count: usize) -> Result<&'a [T], CallError> {
    if count == 0 {
        return Ok(&[]);
    }
    if p.is_null() || count > isize::MAX as usize / size_of::<T>() {
        return Err(CallError::invalid("Invalid option array."));
    }
    Ok(unsafe { std::slice::from_raw_parts(p, count) })
}
unsafe fn field(view: EngineStringView) -> Result<String, CallError> {
    let value = unsafe { read_text(view) }?;
    if value.contains('\0') {
        return Err(CallError::invalid("Dialog text contains NUL."));
    }
    Ok(value)
}
fn extension(value: &str) -> bool {
    !value.trim().is_empty() && !value.contains(['.', '/', '\\', '*', '?', ';', '\0'])
}
fn mime(value: &str) -> bool {
    value.split_once('/').is_some_and(|(kind, sub)| {
        [kind, sub].into_iter().all(|part| {
            !part.is_empty()
                && part
                    .bytes()
                    .all(|c| c.is_ascii_alphanumeric() || b"!#$&^_.+-".contains(&c))
        })
    })
}
impl Options {
    unsafe fn read(input: &PickerOptions, engine: &Arc<Shared>) -> Result<Self, CallError> {
        if !(1..=3).contains(&input.kind) || input.kind == 3 && input.multiple != 0 {
            return Err(CallError::invalid("Invalid picker options."));
        }
        let filename = unsafe { field(input.filename) }?;
        let ext = unsafe { field(input.extension) }?;
        if filename.contains(['/', '\\'])
            || matches!(filename.as_str(), "." | "..")
            || !ext.is_empty() && !extension(&ext)
        {
            return Err(CallError::invalid(
                "Invalid suggested filename or default extension.",
            ));
        }
        if input.kind != 3 && (!filename.is_empty() || !ext.is_empty())
            || input.kind == 2 && input.filter_count != 0
        {
            return Err(CallError::invalid(
                "These options do not apply to this picker.",
            ));
        }
        let folder = if let Some(item) = unsafe { input.folder.as_ref() } {
            item.verify(engine)?;
            if !item.folder {
                return Err(CallError::invalid(
                    "The suggested location must be a folder.",
                ));
            }
            item.grant.to_str().unwrap_or_default().to_owned()
        } else {
            String::new()
        };
        let mut filters = Vec::new();
        for filter in unsafe { array(input.filters, input.filter_count) }? {
            let name = unsafe { field(filter.name) }?;
            if name.trim().is_empty() {
                return Err(CallError::invalid("A filter needs a display name."));
            }
            let mut patterns = Vec::new();
            for &v in unsafe { array(filter.extensions, filter.extension_count) }? {
                let ext = unsafe { field(v) }?;
                if !extension(&ext) {
                    return Err(CallError::invalid("Invalid filter extension."));
                }
                patterns.push(format!("*.{ext}"));
            }
            for &v in unsafe { array(filter.mime_types, filter.mime_count) }? {
                let value = unsafe { field(v) }?;
                if !mime(&value) {
                    return Err(CallError::invalid("Invalid concrete MIME type."));
                }
                #[cfg(windows)]
                {
                    let ext = crate::platform::windows::picker::mime_extension(&value)
                        .filter(|ext| extension(ext))
                        .ok_or_else(|| CallError {
                            native_code: None,
                            status: crate::DOMLEAF_STATUS_UNSUPPORTED_OPTION,
                            message: format!("No Windows filter for {value}."),
                        })?;
                    patterns.push(format!("*.{ext}"));
                }
            }
            if patterns.is_empty() {
                return Err(CallError::invalid(
                    "A filter needs an extension or MIME type.",
                ));
            }
            filters.push((name, patterns.join(";")));
        }
        Ok(Self {
            kind: input.kind,
            multiple: input.multiple != 0,
            overwrite: input.overwrite != 0,
            title: unsafe { field(input.title) }?,
            filename,
            extension: ext,
            folder,
            filters,
        })
    }
}
/// Queues a file or folder picker for the owner window.
///
/// # Safety
/// Submit on the owner's UI thread. Inputs and arrays must be readable and are copied before return.
/// Success borrows an array of item handles during completion; retain each handle that escapes.
#[unsafe(no_mangle)]
#[cfg(windows)]
pub unsafe extern "C" fn domleaf_pick(
    engine: *mut Engine,
    owner: u64,
    options: *const PickerOptions,
    callbacks: Completion,
    output: *mut u64,
) -> u32 {
    call(|| {
        if output.is_null() {
            return Err(CallError::invalid("Missing operation output."));
        }
        unsafe { output.write(0) };
        let shared = &unsafe { owned(engine) }?.shared;
        shared.ensure_active()?;
        let input = unsafe { options.as_ref() }
            .ok_or_else(|| CallError::invalid("Missing picker options."))?;
        let options = unsafe { Options::read(input, shared) }?;
        let id = shared.submit_operation(callbacks, Work::Pick { owner, options })?;
        unsafe { output.write(id) };
        Ok(())
    })
}
