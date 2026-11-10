use std::collections::HashMap;
use std::sync::{Arc, RwLock, RwLockWriteGuard};

use blitz_traits::net::{Bytes, NetHandler, NetProvider, Request};

use crate::handles::{Owner, SlotTable};
use crate::{CoreError, ResourceHandle};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ResourceKind {
    AuthorStylesheet,
    RasterImage,
    SvgDocument,
    Font,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ResourceSource {
    pub uri: String,
    pub kind: ResourceKind,
    pub bytes: Vec<u8>,
}

impl ResourceSource {
    #[must_use]
    pub fn new(uri: impl Into<String>, kind: ResourceKind, bytes: impl Into<Vec<u8>>) -> Self {
        Self {
            uri: uri.into(),
            kind,
            bytes: bytes.into(),
        }
    }
}

struct StoredResource {
    uri: String,
    kind: ResourceKind,
    bytes: Bytes,
}

/// A document request for a URI that was not registered yet.
///
/// The request stays open instead of failing, because Blitz never retries a failed image
/// request: its image handler ignores errors and keeps the URI pending forever.
struct PendingFetch {
    document: usize,
    uri: String,
    handler: Box<dyn NetHandler>,
}

#[derive(Default)]
struct ResourceState {
    slots: SlotTable<StoredResource>,
    by_uri: HashMap<String, u32>,
    missing_uris: Vec<String>,
    pending: Vec<PendingFetch>,
}

/// The in-memory resource registry shared by every document of one core.
///
/// Blitz requires its network provider to be `Send + Sync`, so the registry sits behind a lock
/// even though only the owning thread uses it.
pub(crate) struct ResourceStore {
    owner: Owner,
    state: RwLock<ResourceState>,
}

impl ResourceStore {
    pub(crate) fn new(owner: Owner) -> Self {
        Self {
            owner,
            state: RwLock::default(),
        }
    }

    pub(crate) fn provider(self: &Arc<Self>) -> Arc<dyn NetProvider> {
        Arc::new(MemoryNetProvider {
            store: Arc::clone(self),
        })
    }

    /// Registers a resource and completes the open requests for its URI.
    ///
    /// Returns the handle and the Blitz ids of the documents whose requests were completed.
    pub(crate) fn insert(
        &self,
        source: ResourceSource,
    ) -> Result<(ResourceHandle, Vec<usize>), CoreError> {
        let mut state = self.write()?;
        if state.by_uri.contains_key(&source.uri) {
            return Err(CoreError::InvalidArgument {
                name: "resource uri",
                reason: "the URI is already registered".to_owned(),
            });
        }
        let uri = source.uri.clone();
        let resource = stored(source);
        let bytes = resource.bytes.clone();
        let (slot, generation) = state.slots.insert(resource, "resource")?;
        state.by_uri.insert(uri.clone(), slot);
        let completed = take_pending(&mut state, &uri);
        drop(state);
        let documents = complete(completed, &uri, &bytes);
        Ok((ResourceHandle::new(self.owner, slot, generation), documents))
    }

    /// Replaces a resource and returns its old URI, new URI, old kind, new kind, and the Blitz
    /// ids of documents whose open requests for the new URI were completed.
    pub(crate) fn replace(
        &self,
        handle: ResourceHandle,
        source: ResourceSource,
    ) -> Result<Replacement, CoreError> {
        let (slot, generation) = handle.decode(self.owner)?;
        let mut state = self.write()?;
        let current = state.slots.get(slot, generation)?;
        let old_uri = current.uri.clone();
        let old_kind = current.kind;
        let new_uri = source.uri.clone();
        let new_kind = source.kind;
        if old_uri != new_uri && state.by_uri.contains_key(&new_uri) {
            return Err(CoreError::InvalidArgument {
                name: "resource uri",
                reason: "the URI is already registered".to_owned(),
            });
        }
        let resource = stored(source);
        let bytes = resource.bytes.clone();
        *state.slots.get_mut(slot, generation)? = resource;
        state.by_uri.remove(&old_uri);
        state.by_uri.insert(new_uri.clone(), slot);
        let completed = take_pending(&mut state, &new_uri);
        drop(state);
        let documents = complete(completed, &new_uri, &bytes);
        Ok(Replacement {
            old_uri,
            new_uri,
            old_kind,
            new_kind,
            documents,
        })
    }

    /// Drops the open requests of a document that no longer exists.
    pub(crate) fn forget_document(&self, document: usize) -> Result<(), CoreError> {
        self.write()?
            .pending
            .retain(|pending| pending.document != document);
        Ok(())
    }

    pub(crate) fn remove(
        &self,
        handle: ResourceHandle,
    ) -> Result<(String, ResourceKind), CoreError> {
        let (slot, generation) = handle.decode(self.owner)?;
        let mut state = self.write()?;
        let removed = state.slots.remove(slot, generation)?;
        state.by_uri.remove(&removed.uri);
        Ok((removed.uri, removed.kind))
    }

    pub(crate) fn take_missing(&self) -> Result<Vec<String>, CoreError> {
        Ok(std::mem::take(&mut self.write()?.missing_uris))
    }

    fn write(&self) -> Result<RwLockWriteGuard<'_, ResourceState>, CoreError> {
        self.state.write().map_err(|_| CoreError::DocumentFailure {
            stage: "resource registry",
            reason: "registry lock was poisoned by an earlier panic".to_owned(),
        })
    }
}

pub(crate) struct Replacement {
    pub(crate) old_uri: String,
    pub(crate) new_uri: String,
    pub(crate) old_kind: ResourceKind,
    pub(crate) new_kind: ResourceKind,
    pub(crate) documents: Vec<usize>,
}

fn take_pending(state: &mut ResourceState, uri: &str) -> Vec<PendingFetch> {
    let (completed, open) = std::mem::take(&mut state.pending)
        .into_iter()
        .partition(|pending| pending.uri == uri);
    state.pending = open;
    completed
}

fn complete(completed: Vec<PendingFetch>, uri: &str, bytes: &Bytes) -> Vec<usize> {
    let mut documents = Vec::with_capacity(completed.len());
    for pending in completed {
        pending.handler.bytes(uri.to_owned(), bytes.clone());
        documents.push(pending.document);
    }
    documents
}

fn stored(source: ResourceSource) -> StoredResource {
    StoredResource {
        uri: source.uri,
        kind: source.kind,
        bytes: Bytes::from(source.bytes),
    }
}

struct MemoryNetProvider {
    store: Arc<ResourceStore>,
}

impl NetProvider for MemoryNetProvider {
    fn fetch(&self, doc_id: usize, request: Request, handler: Box<dyn NetHandler>) {
        let uri = request.url.as_str().to_owned();
        let Ok(mut state) = self.store.state.write() else {
            handler.error(
                uri,
                "resource registry lock was poisoned by an earlier panic".to_owned(),
            );
            return;
        };
        let bytes = state
            .by_uri
            .get(&uri)
            .and_then(|slot| state.slots.get_slot(*slot))
            .map(|resource| resource.bytes.clone());
        match bytes {
            Some(bytes) => {
                drop(state);
                handler.bytes(uri, bytes);
            }
            None => {
                if !state.missing_uris.contains(&uri) {
                    state.missing_uris.push(uri.clone());
                }
                state.pending.push(PendingFetch {
                    document: doc_id,
                    uri,
                    handler,
                });
            }
        }
    }
}
