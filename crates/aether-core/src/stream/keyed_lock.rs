use std::collections::HashMap;
use std::hash::Hash;
use std::sync::{Arc, Mutex};

use tokio::sync::OwnedMutexGuard;

/// One async lock per key. Dropping the guard (or the future holding it, e.g. when an HTTP client
/// disconnects mid-request) always releases the key, so a cancelled holder can never wedge it.
pub(crate) struct KeyedLocks<K> {
    locks: Mutex<HashMap<K, Arc<tokio::sync::Mutex<()>>>>,
}

impl<K: Eq + Hash> KeyedLocks<K> {
    pub(crate) fn new() -> Self {
        Self {
            locks: Mutex::new(HashMap::new()),
        }
    }

    pub(crate) async fn lock(&self, key: K) -> OwnedMutexGuard<()> {
        let lock = {
            let mut locks = self.locks.lock().unwrap_or_else(|p| p.into_inner());
            // Holders and waiters each own a clone; only the map's own reference means idle.
            locks.retain(|_, l| Arc::strong_count(l) > 1);
            locks.entry(key).or_default().clone()
        };
        lock.lock_owned().await
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;
    use tokio::time::timeout;

    const SOON: Duration = Duration::from_millis(200);

    #[tokio::test]
    async fn dropped_holder_releases_the_key() {
        let locks = KeyedLocks::new();
        let _ = timeout(Duration::from_millis(1), async {
            let _guard = locks.lock("a").await;
            std::future::pending::<()>().await;
        })
        .await;
        assert!(timeout(SOON, locks.lock("a")).await.is_ok());
    }

    #[tokio::test]
    async fn same_key_waits_but_other_keys_do_not() {
        let locks = KeyedLocks::new();
        let _a = locks.lock("a").await;
        assert!(timeout(SOON, locks.lock("a")).await.is_err());
        assert!(timeout(SOON, locks.lock("b")).await.is_ok());
    }

    #[tokio::test]
    async fn idle_keys_are_pruned() {
        let locks = KeyedLocks::new();
        for i in 0..100 {
            drop(locks.lock(i).await);
        }
        assert_eq!(locks.locks.lock().unwrap().len(), 1);
    }
}
