use crate::platform::windows::preferences::{Watch, current};
use crate::{CallError, Engine, call, owned};
use std::{
    cell::{Cell, RefCell},
    ffi::c_void,
};

/// Platform theme and motion preference at observation time.
#[repr(C)]
#[derive(Clone, Copy, Default, PartialEq)]
pub struct Snapshot {
    /// Color scheme: 0 unspecified, 1 light, 2 dark.
    pub theme: u32,

    /// Motion preference: 0 unknown, 1 full, 2 reduced.
    pub motion: u32,
}
type Changed = unsafe extern "C" fn(*mut c_void, Snapshot);

#[derive(Default)]
pub(crate) struct Preferences {
    watch: RefCell<Option<Watch>>,
    last: Cell<Snapshot>,
    listener: Cell<Option<(Changed, *mut c_void)>>,
}
impl Preferences {
    pub(crate) fn stop(&self) {
        self.listener.set(None);
        self.watch.borrow_mut().take();
    }
    pub(crate) fn deliver(&self) {
        if !self.watch.borrow().as_ref().is_some_and(Watch::changed) {
            return;
        }
        let value = current();
        if self.last.replace(value) != value
            && let Some((notify, context)) = self.listener.get()
        {
            unsafe {
                notify(context, value);
            }
        }
    }
}
/// Reads the current theme and motion preferences.
///
/// # Safety
/// The caller supplies writable snapshot storage on the engine thread.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn domleaf_preferences_current(
    engine: *mut Engine,
    output: *mut Snapshot,
) -> u32 {
    call(|| {
        if output.is_null() {
            return Err(CallError::invalid("Missing preference snapshot output."));
        }
        unsafe { owned(engine) }?.shared.ensure_active()?;
        unsafe {
            output.write(current());
        }
        Ok(())
    })
}

/// Installs or replaces the preference listener on the UI thread.
///
/// # Safety
/// Replaces the UI-thread listener. Its context stays live until replacement, removal or shutdown.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn domleaf_preferences_listen(
    engine: *mut Engine,
    context: *mut c_void,
    changed: Option<Changed>,
) -> u32 {
    call(|| {
        let engine = unsafe { owned(engine) }?;
        engine.shared.ensure_active()?;
        let prefs = &engine.preferences;
        if let Some(callback) = changed {
            if prefs.watch.borrow().is_none() {
                prefs
                    .watch
                    .replace(Some(Watch::new(engine.shared.proxy.clone())?));
            }
            prefs.last.set(current());
            prefs.listener.set(Some((callback, context)));
        } else {
            prefs.stop();
        }
        Ok(())
    })
}
