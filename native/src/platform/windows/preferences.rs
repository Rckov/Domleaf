use crate::preferences::Snapshot;
use crate::{BlitzShellProxy, CallError};
use std::cell::Cell;
use std::ffi::c_void;
use std::ptr::NonNull;

#[repr(C)]
struct Notice {
    wake: extern "C" fn(*mut c_void),
    context: *mut c_void,
}
struct Signals {
    dirty: Cell<bool>,
    proxy: BlitzShellProxy,
}
pub(crate) struct Watch {
    hwnd: NonNull<c_void>,
    _notice: Box<Notice>,
    signals: Box<Signals>,
}
unsafe extern "C" {
    fn domleaf_win_preferences(theme: *mut u32, motion: *mut u32);
    fn domleaf_win_watch_preferences(notice: *mut Notice) -> *mut c_void;
    fn domleaf_win_unwatch_preferences(hwnd: *mut c_void);
}
pub(crate) fn current() -> Snapshot {
    let mut value = Snapshot::default();
    unsafe {
        domleaf_win_preferences(&mut value.theme, &mut value.motion);
    }
    value
}
impl Watch {
    pub(crate) fn new(proxy: BlitzShellProxy) -> Result<Self, CallError> {
        extern "C" fn wake(p: *mut c_void) {
            let state = unsafe { &*p.cast::<Signals>() };
            state.dirty.set(true);
            state.proxy.wake_up();
        }
        let mut signals = Box::new(Signals {
            dirty: Cell::new(false),
            proxy,
        });
        let mut notice = Box::new(Notice {
            wake,
            context: std::ptr::from_mut(&mut *signals).cast(),
        });
        let hwnd = NonNull::new(unsafe { domleaf_win_watch_preferences(&mut *notice) })
            .ok_or_else(|| {
                CallError::failure(format!(
                    "Cannot subscribe to Windows settings: {}",
                    std::io::Error::last_os_error()
                ))
            })?;
        Ok(Self {
            hwnd,
            _notice: notice,
            signals,
        })
    }
    pub(crate) fn changed(&self) -> bool {
        self.signals.dirty.replace(false)
    }
}
impl Drop for Watch {
    fn drop(&mut self) {
        unsafe {
            domleaf_win_unwatch_preferences(self.hwnd.as_ptr());
        }
    }
}
