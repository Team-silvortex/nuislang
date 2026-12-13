//! A move into the Data fabric, not a pointer into an ExecutionState heap.
//! Cloning a view pins one immutable allocation, never the original heap.
use crate::HeapBuffer;
use std::sync::Arc;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SharedKind {
    Buffer,
    Bytes,
}

#[derive(Debug, PartialEq, Eq)]
enum Storage {
    Buffer(HeapBuffer),
    Bytes(Vec<i64>),
}

impl Storage {
    fn words(&self) -> &[i64] {
        match self {
            Self::Buffer(buffer) => &buffer.elements,
            Self::Bytes(words) => words,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SharedWord {
    storage: Arc<Storage>,
    index: usize,
}

impl SharedWord {
    pub fn buffer(owner: HeapBuffer, index: usize) -> Result<Self, String> {
        Self::new(Storage::Buffer(owner), index)
    }

    /// OwnedBytes stores i64 words. The index is a word offset, not a byte offset.
    pub fn bytes(owner: Vec<i64>, index: usize) -> Result<Self, String> {
        Self::new(Storage::Bytes(owner), index)
    }

    fn new(storage: Storage, index: usize) -> Result<Self, String> {
        if index >= storage.words().len() {
            return Err(format!("shared word index {index} out of bounds"));
        }
        Ok(Self {
            storage: Arc::new(storage),
            index,
        })
    }

    pub fn kind(&self) -> SharedKind {
        match &*self.storage {
            Storage::Buffer(_) => SharedKind::Buffer,
            Storage::Bytes(_) => SharedKind::Bytes,
        }
    }

    pub fn index(&self) -> usize {
        self.index
    }

    pub fn read(&self) -> i64 {
        self.storage.words()[self.index]
    }

    /// The coordinator retains the owner until all frame and worker views exit.
    /// A leaked lease is an error, not evidence of a successful release.
    pub fn release(self) -> Result<(), String> {
        let owner =
            Arc::try_unwrap(self.storage).map_err(|_| "shared word still has live consumers")?;
        drop(owner);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn views_pin_the_original_storage_until_the_last_reader_drops() {
        for kind in [SharedKind::Buffer, SharedKind::Bytes] {
            let words = vec![42, -7, 99];
            let original = words.as_ptr();
            let owner = match kind {
                SharedKind::Buffer => SharedWord::buffer(HeapBuffer { elements: words }, 1),
                SharedKind::Bytes => SharedWord::bytes(words, 1),
            }
            .unwrap();
            let witness = Arc::downgrade(&owner.storage);
            let a = owner.clone();
            let b = owner.clone();
            assert_eq!(a.storage.words().as_ptr(), original);
            assert_eq!(b.storage.words().as_ptr(), original);
            assert_eq!(a.kind(), kind);
            assert!(a.release().is_err());
            assert_eq!(b.read(), -7);
            drop(b);
            assert_eq!(witness.strong_count(), 1);
            owner.release().unwrap();
            assert!(witness.upgrade().is_none());
        }
        assert!(SharedWord::buffer(HeapBuffer { elements: vec![] }, 0).is_err());
        assert!(SharedWord::bytes(vec![1], usize::MAX).is_err());
    }
}
