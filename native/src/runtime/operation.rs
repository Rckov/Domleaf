use std::collections::{BTreeMap, HashSet};
use std::ffi::c_void;
use std::ptr;

use crate::{CallError, Engine, EngineStringView, call, owned, shared, string_view};

#[derive(Clone, Copy)]
pub(crate) enum CancellationReason {
    Requested = 1,
    OwnerClosed = 2,
    ApplicationStopping = 3,
}

pub(crate) enum Work {
    Dispatch,
    WaitOpen(u64),
    Close(u64),
    Exit,
    #[cfg(windows)]
    Desktop {
        kind: u32,
        target: String,
    },
    OpenStorage {
        grant: std::sync::Arc<std::path::PathBuf>,
        mode: u32,
    },
    #[cfg(windows)]
    Pick {
        owner: u64,
        options: crate::picker::Options,
    },
    Message {
        owner: u64,
        options: crate::app::message::MessageOptions,
    },
    Dom {
        owner: u64,
    },
    Capabilities,
    Clipboard {
        owner: u64,
        text: Option<String>,
    },
}

/// Receives the operation ID and a result borrowed for the duration of the callback.
pub type Complete = unsafe extern "C" fn(*mut c_void, u64, *const OperationResult);

/// Releases the accepted operation's context after completion.
pub type Release = unsafe extern "C" fn(*mut c_void);

/// Completion and release callbacks. Acceptance transfers the context until release.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct Completion {
    /// Caller context delivered to completion and release.
    pub context: *mut c_void,

    /// Receives the terminal result once for each accepted request.
    pub complete: Option<Complete>,

    /// Releases the context after the completion callback returns.
    pub release: Option<Release>,
}

/// Terminal outcome and callback-scoped payload of an accepted operation.
#[repr(C)]
pub struct OperationResult {
    /// Terminal state: succeeded, canceled or failed.
    pub outcome: u32,

    /// Cause of cancellation for a canceled request.
    pub reason: u32,

    /// SDK status code for a failed operation.
    pub error: u32,

    /// Human-readable description.
    pub message: EngineStringView,

    /// Payload borrowed until the completion callback returns.
    pub value: *const c_void,

    /// Error code supplied by the platform.
    pub native_error: i64,

    /// Nonzero if a native error number is available.
    pub has_native_error: u8,
}

/// Platform capabilities available at the time of the query.
#[repr(C)]
pub struct Capabilities {
    /// Availability mask with one bit per capability.
    pub available: u64,

    /// Nonzero if the save picker can omit its overwrite prompt.
    pub can_disable_overwrite_confirmation: u8,
}

pub(crate) struct Operation {
    context: *mut c_void,
    complete: Complete,
    release: Release,
    work: Option<Work>,
    owner: Option<u64>,
    canceled: Option<CancellationReason>,
    waiting_for_document: bool,
}

unsafe impl Send for Operation {}

impl Operation {
    pub(super) fn finish(self, id: u64, value: Result<*const c_void, &str>) {
        self.finish_result(
            id,
            value.map_err(|message| (crate::DOMLEAF_STATUS_PLATFORM_FAILURE, message, None)),
        );
    }

    pub(super) fn finish_result(
        self,
        id: u64,
        value: Result<*const c_void, (u32, &str, Option<i64>)>,
    ) {
        let (outcome, error, message, payload, native) = match (self.canceled, value) {
            (Some(_), _) => (2, 0, "", ptr::null(), None),
            (None, Ok(payload)) => (1, 0, "", payload, None),
            (None, Err((code, message, native))) => (3, code, message, ptr::null(), native),
        };
        let result = OperationResult {
            outcome,
            reason: self.canceled.map_or(0, |reason| reason as u32),
            error,
            message: string_view(message),
            value: payload,
            native_error: native.unwrap_or_default(),
            has_native_error: u8::from(native.is_some()),
        };
        unsafe {
            (self.complete)(self.context, id, &result);
            (self.release)(self.context);
        }
    }
}

#[derive(Default)]
pub(super) struct Operations {
    last: u64,
    entries: BTreeMap<u64, Operation>,
}

impl Operations {
    pub(super) fn accept(&mut self, callbacks: Completion, work: Work) -> Result<u64, CallError> {
        let complete = callbacks
            .complete
            .ok_or_else(|| CallError::invalid("Missing completion callback."))?;
        let release = callbacks
            .release
            .ok_or_else(|| CallError::invalid("Missing context release callback."))?;
        let id = self
            .last
            .checked_add(1)
            .ok_or_else(|| CallError::failure("Operation IDs exhausted.".into()))?;
        let owner = match &work {
            Work::Capabilities
            | Work::Dispatch
            | Work::WaitOpen(_)
            | Work::Close(_)
            | Work::Exit
            | Work::OpenStorage { .. } => None,
            #[cfg(windows)]
            Work::Desktop { .. } => None,
            #[cfg(windows)]
            Work::Pick { owner, .. } => Some(*owner),
            Work::Message { owner, .. } | Work::Clipboard { owner, .. } | Work::Dom { owner } => {
                Some(*owner)
            }
        };
        self.entries.insert(
            id,
            Operation {
                context: callbacks.context,
                complete,
                release,
                work: Some(work),
                owner,
                canceled: None,
                waiting_for_document: false,
            },
        );
        self.last = id;
        Ok(id)
    }

    pub(super) fn can_deliver(&self, id: u64) -> bool {
        self.entries
            .get(&id)
            .is_some_and(|entry| entry.canceled.is_none())
    }

    pub(super) fn waiting_for_document(&self, owner: u64) -> Vec<u64> {
        self.entries
            .iter()
            .filter_map(|(&id, entry)| {
                (entry.waiting_for_document && entry.owner == Some(owner)).then_some(id)
            })
            .collect()
    }

    pub(super) fn join_close(&mut self, members: &HashSet<u64>, veto_exit: bool) -> Vec<u64> {
        // A request accepted during the vote can be queued behind the vote itself.
        let mut waiters = Vec::new();
        for (&id, entry) in &mut self.entries {
            match entry.work {
                Some(Work::Close(owner)) if members.contains(&owner) => {}
                Some(Work::Exit) if veto_exit => {}
                _ => continue,
            }
            entry.work = None;
            waiters.push(id);
        }
        waiters
    }

    pub(super) fn start_unless_opening(
        &mut self,
        id: u64,
        opening: impl FnOnce(u64) -> bool,
    ) -> Option<Work> {
        let entry = self.entries.get_mut(&id)?;
        if let Some(Work::Dom { owner }) = entry.work
            && opening(owner)
        {
            entry.waiting_for_document = true;
            return None;
        }
        self.start(id)
    }

    pub(super) fn start(&mut self, id: u64) -> Option<Work> {
        let entry = self.entries.get_mut(&id)?;
        if entry.canceled.is_some() && !matches!(entry.work, Some(Work::Close(_) | Work::Exit)) {
            return None;
        }
        entry.work.take()
    }

    pub(super) fn cancel(&mut self, id: u64) -> bool {
        self.cancel_with(id, CancellationReason::Requested)
    }
    pub(super) fn cancel_with(&mut self, id: u64, reason: CancellationReason) -> bool {
        let Some(entry) = self.entries.get_mut(&id) else {
            return false;
        };
        if entry.canceled.is_some() {
            return false;
        }
        entry.canceled = Some(reason);
        true
    }

    pub(super) fn take(&mut self, id: u64) -> Option<Operation> {
        self.entries.remove(&id)
    }

    pub(super) fn take_all(&mut self) -> BTreeMap<u64, Operation> {
        std::mem::take(&mut self.entries)
    }

    pub(super) fn stop(&mut self) {
        for entry in self.entries.values_mut() {
            entry
                .canceled
                .get_or_insert(CancellationReason::ApplicationStopping);
        }
    }

    pub(super) fn close_owner(&mut self, owner: u64) -> Vec<(u64, Operation)> {
        self.entries
            .extract_if(.., |_, op| {
                if op.owner != Some(owner) {
                    return false;
                }
                op.canceled.get_or_insert(CancellationReason::OwnerClosed);
                true
            })
            .collect()
    }
}

/// Requests a snapshot of the platform services available to the engine.
///
/// # Safety
/// The engine belongs to the caller's UI thread. Output must be writable.
/// Acceptance transfers the callback context until release on the UI thread.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn domleaf_get_capabilities(
    engine: *mut Engine,
    callbacks: Completion,
    output: *mut u64,
) -> u32 {
    call(|| {
        if output.is_null() {
            return Err(CallError::invalid("Missing operation output."));
        }
        unsafe { output.write(0) };
        let engine = unsafe { owned(engine) }?;
        let id = engine
            .shared
            .submit_operation(callbacks, Work::Capabilities)?;
        unsafe { output.write(id) };
        Ok(())
    })
}

/// Requests cancellation of an accepted operation. A late request has no effect.
///
/// # Safety
/// The engine must remain live throughout this any-thread call. A completed ID is a no-op.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn domleaf_operation_cancel(engine: *mut Engine, id: u64) -> u32 {
    call(|| {
        if id == 0 {
            return Err(CallError::invalid("Invalid operation ID."));
        }
        unsafe { shared(engine) }?.cancel_operation(id);
        Ok(())
    })
}

/// Schedules a completion on the engine thread. May be submitted from another thread.
///
/// # Safety
/// Submit from any thread while the engine lives. Output must be writable. Context must be
/// ready before submission: the engine thread can deliver and release it before this call returns.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn domleaf_dispatch(
    engine: *mut Engine,
    callbacks: Completion,
    output: *mut u64,
) -> u32 {
    call(|| {
        if output.is_null() {
            return Err(CallError::invalid("Missing operation output."));
        }
        unsafe { output.write(0) };
        let id = unsafe { shared(engine) }?.submit_operation(callbacks, Work::Dispatch)?;
        unsafe { output.write(id) };
        Ok(())
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct Calls {
        outcome: u32,
        reason: u32,
        complete: usize,
        release: usize,
    }

    unsafe extern "C" fn complete(context: *mut c_void, _: u64, result: *const OperationResult) {
        let calls = unsafe { &mut *context.cast::<Calls>() };
        let result = unsafe { &*result };
        calls.outcome = result.outcome;
        calls.reason = result.reason;
        calls.complete += 1;
    }

    unsafe extern "C" fn release(context: *mut c_void) {
        let calls = unsafe { &mut *context.cast::<Calls>() };
        calls.release += 1;
    }

    #[test]
    fn late_result_and_cancellation_leave_one_terminal_callback() {
        let mut registry = Operations::default();
        let mut calls = Calls::default();
        let callbacks = Completion {
            context: ptr::from_mut(&mut calls).cast(),
            complete: Some(complete),
            release: Some(release),
        };
        let id = registry
            .accept(
                callbacks,
                Work::Clipboard {
                    owner: 42,
                    text: None,
                },
            )
            .unwrap_or_else(|e| panic!("{}", e.message));
        assert!(registry.start(id).is_some());
        assert!(registry.cancel(id));
        assert!(!registry.cancel(id));
        for (id, entry) in registry.close_owner(42) {
            entry.finish(id, Err("late failure"));
        }
        assert!(registry.take(id).is_none());
        assert!(!registry.cancel(id));
        assert_eq!(
            (calls.outcome, calls.reason, calls.complete, calls.release),
            (2, 1, 1, 1)
        );

        let id = registry
            .accept(callbacks, Work::Dispatch)
            .unwrap_or_else(|e| panic!("{}", e.message));
        assert!(registry.start(id).is_some());
        registry.take(id).unwrap().finish(id, Err("platform error"));
        assert!(!registry.cancel(id));
        assert_eq!(
            (calls.outcome, calls.reason, calls.complete, calls.release),
            (3, 0, 2, 2)
        );
    }
}
