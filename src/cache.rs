use std::sync::{Arc, RwLock};
use std::time::{Duration, Instant};

struct Cached<T> {
    stored_at: Instant,
    value: Arc<T>,
}

/// Small in-memory TTL cache that is cheap to clone and share between the
/// stdio and HTTP transports.
pub struct TtlCache<T> {
    ttl: Duration,
    inner: Arc<RwLock<Option<Cached<T>>>>,
}

impl<T> Clone for TtlCache<T> {
    fn clone(&self) -> Self {
        Self {
            ttl: self.ttl,
            inner: Arc::clone(&self.inner),
        }
    }
}

impl<T> TtlCache<T> {
    pub fn new(ttl: Duration) -> Self {
        Self {
            ttl,
            inner: Arc::new(RwLock::new(None)),
        }
    }

    /// Return the cached value when it is still fresh.
    pub fn get(&self) -> Option<Arc<T>> {
        let guard = self
            .inner
            .read()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        guard
            .as_ref()
            .filter(|cached| cached.stored_at.elapsed() < self.ttl)
            .map(|cached| Arc::clone(&cached.value))
    }

    /// Store a value, replacing any previous entry.
    pub fn set(&self, value: Arc<T>) {
        let mut guard = self
            .inner
            .write()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        *guard = Some(Cached {
            stored_at: Instant::now(),
            value,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn caches_and_expires() {
        let cache: TtlCache<u32> = TtlCache::new(Duration::from_millis(20));
        assert!(cache.get().is_none());
        cache.set(Arc::new(7));
        assert_eq!(cache.get().as_deref(), Some(&7));
        std::thread::sleep(Duration::from_millis(30));
        assert!(cache.get().is_none());
    }

    #[test]
    fn clones_share_state() {
        let cache: TtlCache<u32> = TtlCache::new(Duration::from_secs(60));
        let clone = cache.clone();
        clone.set(Arc::new(42));
        assert_eq!(cache.get().as_deref(), Some(&42));
    }
}
