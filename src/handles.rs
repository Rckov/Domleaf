use std::num::NonZeroU64;
use std::sync::atomic::{AtomicU32, Ordering};

use crate::{CoreError, HandleError};

const KIND_SHIFT: u32 = 60;
const OWNER_SHIFT: u32 = 44;
const SLOT_SHIFT: u32 = 20;
const OWNER_MASK: u64 = 0xffff;
const SLOT_MASK: u64 = 0x00ff_ffff;
const GENERATION_MASK: u64 = 0x000f_ffff;
/// A slot whose generation reaches this value is retired instead of reused.
const LAST_GENERATION: u32 = GENERATION_MASK as u32;
const LAST_OWNER: u32 = OWNER_MASK as u32;

static NEXT_OWNER: AtomicU32 = AtomicU32::new(1);

/// Identity of one `Core` inside handle values.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct Owner(u16);

impl Owner {
    /// Allocates an owner identity that no other core in this process has used.
    pub(crate) fn allocate() -> Result<Self, CoreError> {
        NEXT_OWNER
            .fetch_update(Ordering::Relaxed, Ordering::Relaxed, |owner| {
                (owner <= LAST_OWNER).then_some(owner + 1)
            })
            .map(|owner| Self(owner as u16))
            .map_err(|_| CoreError::ResourceLimit {
                resource: "core".to_owned(),
                limit: "65535 cores per process".to_owned(),
            })
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum HandleKind {
    Document = 1,
    Node = 2,
    Resource = 3,
    RenderTarget = 4,
    Surface = 5,
}

macro_rules! handle_type {
    ($(#[$meta:meta])* $name:ident, $kind:expr) => {
        $(#[$meta])*
        #[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
        pub struct $name(NonZeroU64);

        impl $name {
            /// Returns the value that represents this handle in the C ABI.
            #[must_use]
            pub const fn to_raw(self) -> u64 {
                self.0.get()
            }

            /// Restores a handle from its C ABI value; zero means no handle.
            #[must_use]
            pub const fn from_raw(raw: u64) -> Option<Self> {
                match NonZeroU64::new(raw) {
                    Some(value) => Some(Self(value)),
                    None => None,
                }
            }

            pub(crate) fn new(owner: Owner, slot: u32, generation: u32) -> Self {
                Self(encode($kind, owner, slot, generation))
            }

            pub(crate) fn decode(self, owner: Owner) -> Result<(u32, u32), HandleError> {
                decode(self.0.get(), $kind, owner)
            }
        }
    };
}

handle_type!(
    /// A document owned by a core.
    DocumentHandle,
    HandleKind::Document
);
handle_type!(
    /// A node of one document.
    NodeHandle,
    HandleKind::Node
);
handle_type!(
    /// A registered in-memory resource.
    ResourceHandle,
    HandleKind::Resource
);
handle_type!(
    /// An offscreen render target.
    RenderTargetHandle,
    HandleKind::RenderTarget
);
handle_type!(
    /// A presentation surface attached to a native window.
    SurfaceHandle,
    HandleKind::Surface
);

fn encode(kind: HandleKind, owner: Owner, slot: u32, generation: u32) -> NonZeroU64 {
    let raw = ((kind as u64) << KIND_SHIFT)
        | (u64::from(owner.0) << OWNER_SHIFT)
        | ((u64::from(slot) & SLOT_MASK) << SLOT_SHIFT)
        | (u64::from(generation) & GENERATION_MASK);
    // The kind bits are never zero, so the fallback is unreachable.
    NonZeroU64::new(raw).unwrap_or(NonZeroU64::MIN)
}

fn decode(raw: u64, kind: HandleKind, owner: Owner) -> Result<(u32, u32), HandleError> {
    if raw >> KIND_SHIFT != kind as u64 {
        return Err(HandleError::Invalid);
    }
    if (raw >> OWNER_SHIFT) & OWNER_MASK != u64::from(owner.0) {
        return Err(HandleError::Foreign);
    }
    let slot = ((raw >> SLOT_SHIFT) & SLOT_MASK) as u32;
    let generation = (raw & GENERATION_MASK) as u32;
    if generation == 0 {
        return Err(HandleError::Invalid);
    }
    Ok((slot, generation))
}

struct Slot<T> {
    generation: u32,
    value: Option<T>,
}

/// Generational storage behind every handle kind.
pub(crate) struct SlotTable<T> {
    slots: Vec<Slot<T>>,
    free: Vec<u32>,
}

impl<T> Default for SlotTable<T> {
    fn default() -> Self {
        Self {
            slots: Vec::new(),
            free: Vec::new(),
        }
    }
}

impl<T> SlotTable<T> {
    /// Stores a value and returns its slot and generation.
    pub(crate) fn insert(&mut self, value: T, what: &str) -> Result<(u32, u32), CoreError> {
        if let Some(slot) = self.free.pop() {
            let entry = &mut self.slots[slot as usize];
            entry.generation += 1;
            entry.value = Some(value);
            return Ok((slot, entry.generation));
        }
        let slot = u32::try_from(self.slots.len())
            .ok()
            .filter(|slot| u64::from(*slot) <= SLOT_MASK)
            .ok_or_else(|| CoreError::ResourceLimit {
                resource: what.to_owned(),
                limit: "16777216 live handles of one kind".to_owned(),
            })?;
        self.slots.push(Slot {
            generation: 1,
            value: Some(value),
        });
        Ok((slot, 1))
    }

    pub(crate) fn get(&self, slot: u32, generation: u32) -> Result<&T, HandleError> {
        let entry = self.slots.get(slot as usize).ok_or(HandleError::Invalid)?;
        if entry.generation != generation {
            return Err(HandleError::Stale);
        }
        entry.value.as_ref().ok_or(HandleError::Destroyed)
    }

    pub(crate) fn get_mut(&mut self, slot: u32, generation: u32) -> Result<&mut T, HandleError> {
        let entry = self
            .slots
            .get_mut(slot as usize)
            .ok_or(HandleError::Invalid)?;
        if entry.generation != generation {
            return Err(HandleError::Stale);
        }
        entry.value.as_mut().ok_or(HandleError::Destroyed)
    }

    pub(crate) fn remove(&mut self, slot: u32, generation: u32) -> Result<T, HandleError> {
        let entry = self
            .slots
            .get_mut(slot as usize)
            .ok_or(HandleError::Invalid)?;
        if entry.generation != generation {
            return Err(HandleError::Stale);
        }
        let value = entry.value.take().ok_or(HandleError::Destroyed)?;
        self.release(slot);
        Ok(value)
    }

    /// Removes the value in a slot that the caller knows to be live.
    pub(crate) fn remove_slot(&mut self, slot: u32) -> Option<T> {
        let value = self.slots.get_mut(slot as usize)?.value.take()?;
        self.release(slot);
        Some(value)
    }

    /// Returns a live value by slot without a generation check.
    pub(crate) fn get_slot(&self, slot: u32) -> Option<&T> {
        self.slots.get(slot as usize)?.value.as_ref()
    }

    /// Removes a live value and advances the generation, so old handles report `Stale`.
    pub(crate) fn invalidate_slot(&mut self, slot: u32) {
        let Some(entry) = self.slots.get_mut(slot as usize) else {
            return;
        };
        if entry.value.take().is_none() {
            return;
        }
        if entry.generation < LAST_GENERATION {
            entry.generation += 1;
        }
        self.release(slot);
    }

    /// Returns the current generation of a live slot.
    pub(crate) fn generation(&self, slot: u32) -> Option<u32> {
        let entry = self.slots.get(slot as usize)?;
        entry.value.as_ref().map(|_| entry.generation)
    }

    pub(crate) fn iter_mut(&mut self) -> impl Iterator<Item = (u32, &mut T)> {
        self.slots
            .iter_mut()
            .enumerate()
            .filter_map(|(slot, entry)| entry.value.as_mut().map(|value| (slot as u32, value)))
    }

    fn release(&mut self, slot: u32) {
        // A retired slot keeps its last generation, so its old handles stay stale.
        if self.slots[slot as usize].generation < LAST_GENERATION {
            self.free.push(slot);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reused_slots_reject_earlier_handles_and_retire_at_the_last_generation() {
        let mut table = SlotTable::default();
        let (slot, first) = table.insert(1, "value").unwrap();
        table.remove(slot, first).unwrap();
        let (reused, second) = table.insert(2, "value").unwrap();
        assert_eq!((reused, second), (slot, first + 1));
        assert_eq!(table.get(slot, first), Err(HandleError::Stale));

        table.slots[slot as usize].generation = LAST_GENERATION;
        table.remove(slot, LAST_GENERATION).unwrap();
        let (fresh, _) = table.insert(3, "value").unwrap();
        assert_ne!(fresh, slot);
    }

    #[test]
    fn handles_reject_other_kinds_and_owners() {
        let owner = Owner(7);
        let node = NodeHandle::new(owner, 5, 9);
        assert_eq!(node.decode(owner), Ok((5, 9)));
        assert_eq!(node.decode(Owner(8)), Err(HandleError::Foreign));
        let document = DocumentHandle::from_raw(node.to_raw()).unwrap();
        assert_eq!(document.decode(owner), Err(HandleError::Invalid));
    }
}
