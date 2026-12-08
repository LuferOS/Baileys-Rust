//! Small in-memory caches used on the message send path.
//!
//! * [`GroupMetadataCache`] avoids a `w:g2` round-trip for every group message.
//! * [`SentMessageCache`] remembers recently sent messages so retry receipts can be answered.

use crate::proto::Message;
use std::collections::{HashMap, VecDeque};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// Default TTL for cached group participant lists.
pub const DEFAULT_GROUP_CACHE_TTL: Duration = Duration::from_secs(5 * 60);
/// Maximum number of sent messages remembered for retry receipts.
pub const SENT_MESSAGE_CACHE_CAPACITY: usize = 1000;
/// How long a sent message stays eligible for retry.
pub const SENT_MESSAGE_CACHE_TTL: Duration = Duration::from_secs(15 * 60);

fn ttl_to_millis(ttl: Duration) -> u64 {
    u64::try_from(ttl.as_millis()).unwrap_or(u64::MAX)
}

/// Group data needed to address a group send.
#[derive(Debug, Clone)]
pub struct CachedGroupMetadata {
    pub participants: Vec<String>,
    pub addressing_mode: String,
    pub ephemeral: Option<u32>,
    pub fetched_at: Instant,
}

/// TTL cache of group participants keyed by group jid.
pub struct GroupMetadataCache {
    ttl_millis: AtomicU64,
    /// Bumped on every invalidation so an in-flight fetch that raced with an invalidation
    /// does not store stale data.
    epoch: AtomicU64,
    map: Mutex<HashMap<String, Arc<CachedGroupMetadata>>>,
}

impl Default for GroupMetadataCache {
    fn default() -> Self {
        Self::new(DEFAULT_GROUP_CACHE_TTL)
    }
}

impl GroupMetadataCache {
    pub fn new(ttl: Duration) -> Self {
        Self {
            ttl_millis: AtomicU64::new(ttl_to_millis(ttl)),
            epoch: AtomicU64::new(0),
            map: Mutex::new(HashMap::new()),
        }
    }

    pub fn set_ttl(&self, ttl: Duration) {
        self.ttl_millis.store(ttl_to_millis(ttl), Ordering::SeqCst);
    }

    pub fn ttl(&self) -> Duration {
        Duration::from_millis(self.ttl_millis.load(Ordering::SeqCst))
    }

    pub fn epoch(&self) -> u64 {
        self.epoch.load(Ordering::SeqCst)
    }

    pub fn get(&self, jid: &str) -> Option<Arc<CachedGroupMetadata>> {
        let ttl = self.ttl();
        let mut map = self.map.lock().unwrap();
        match map.get(jid) {
            Some(entry) if entry.fetched_at.elapsed() < ttl => Some(Arc::clone(entry)),
            Some(_) => {
                map.remove(jid);
                None
            }
            None => None,
        }
    }

    pub fn insert(&self, jid: &str, meta: CachedGroupMetadata) {
        self.map
            .lock()
            .unwrap()
            .insert(jid.to_string(), Arc::new(meta));
    }

    /// Inserts only if no invalidation happened since `epoch` was read.
    pub fn insert_if_epoch(&self, jid: &str, meta: CachedGroupMetadata, epoch: u64) -> bool {
        let mut map = self.map.lock().unwrap();
        if self.epoch.load(Ordering::SeqCst) != epoch {
            return false;
        }
        map.insert(jid.to_string(), Arc::new(meta));
        true
    }

    pub fn invalidate(&self, jid: &str) {
        let mut map = self.map.lock().unwrap();
        self.epoch.fetch_add(1, Ordering::SeqCst);
        map.remove(jid);
    }

    pub fn clear(&self) {
        let mut map = self.map.lock().unwrap();
        self.epoch.fetch_add(1, Ordering::SeqCst);
        map.clear();
    }

    pub fn len(&self) -> usize {
        self.map.lock().unwrap().len()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

struct SentEntry {
    chat: String,
    message: Arc<Message>,
    stored_at: Instant,
}

struct SentInner {
    map: HashMap<String, SentEntry>,
    order: VecDeque<String>,
}

/// Bounded cache of recently sent messages, keyed by message id (the chat jid is stored
/// alongside so lookups work regardless of PN/LID addressing of the retrying device).
pub struct SentMessageCache {
    capacity: usize,
    ttl: Duration,
    inner: Mutex<SentInner>,
}

impl Default for SentMessageCache {
    fn default() -> Self {
        Self::new(SENT_MESSAGE_CACHE_CAPACITY, SENT_MESSAGE_CACHE_TTL)
    }
}

impl SentMessageCache {
    pub fn new(capacity: usize, ttl: Duration) -> Self {
        Self {
            capacity: capacity.max(1),
            ttl,
            inner: Mutex::new(SentInner {
                map: HashMap::new(),
                order: VecDeque::new(),
            }),
        }
    }

    pub fn insert(&self, chat: &str, id: &str, message: Arc<Message>) {
        let mut inner = self.inner.lock().unwrap();
        let entry = SentEntry {
            chat: chat.to_string(),
            message,
            stored_at: Instant::now(),
        };
        if inner.map.insert(id.to_string(), entry).is_some() {
            // Re-insert: move to the back so expiry order stays age order.
            if let Some(pos) = inner.order.iter().position(|k| k == id) {
                inner.order.remove(pos);
            }
        }
        inner.order.push_back(id.to_string());
        // Expire from the front (insertion order == age order).
        while let Some(front) = inner.order.front() {
            let expired = inner
                .map
                .get(front)
                .is_none_or(|e| e.stored_at.elapsed() > self.ttl);
            if expired || inner.map.len() > self.capacity {
                let key = inner.order.pop_front().unwrap();
                inner.map.remove(&key);
            } else {
                break;
            }
        }
    }

    /// Returns `(chat_jid, message)` for a recently sent message id.
    pub fn get(&self, id: &str) -> Option<(String, Arc<Message>)> {
        let inner = self.inner.lock().unwrap();
        let e = inner.map.get(id)?;
        if e.stored_at.elapsed() > self.ttl {
            return None;
        }
        Some((e.chat.clone(), Arc::clone(&e.message)))
    }

    pub fn len(&self) -> usize {
        self.inner.lock().unwrap().map.len()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn meta() -> CachedGroupMetadata {
        CachedGroupMetadata {
            participants: vec!["1@s.whatsapp.net".into()],
            addressing_mode: "lid".into(),
            ephemeral: None,
            fetched_at: Instant::now(),
        }
    }

    #[test]
    fn group_cache_hit_invalidate_ttl() {
        let c = GroupMetadataCache::new(Duration::from_secs(60));
        assert!(c.get("g@g.us").is_none());
        c.insert("g@g.us", meta());
        assert_eq!(c.get("g@g.us").unwrap().participants.len(), 1);
        c.invalidate("g@g.us");
        assert!(c.get("g@g.us").is_none());

        c.set_ttl(Duration::from_secs(0));
        c.insert("g@g.us", meta());
        assert!(c.get("g@g.us").is_none());
    }

    #[test]
    fn group_cache_rejects_stale_insert_after_invalidate() {
        let c = GroupMetadataCache::default();
        let e = c.epoch();
        c.invalidate("g@g.us");
        assert!(!c.insert_if_epoch("g@g.us", meta(), e));
        assert!(c.insert_if_epoch("g@g.us", meta(), c.epoch()));
        assert!(c.get("g@g.us").is_some());
    }

    #[test]
    fn sent_cache_bounded_and_ttl() {
        let c = SentMessageCache::new(3, Duration::from_secs(60));
        for i in 0..5 {
            c.insert("chat", &format!("id{i}"), Arc::new(Message::default()));
        }
        assert_eq!(c.len(), 3);
        assert!(c.get("id0").is_none());
        assert!(c.get("id1").is_none());
        let (chat, _) = c.get("id4").unwrap();
        assert_eq!(chat, "chat");

        let c = SentMessageCache::new(10, Duration::from_millis(0));
        c.insert("chat", "a", Arc::new(Message::default()));
        std::thread::sleep(Duration::from_millis(2));
        assert!(c.get("a").is_none());
    }

    #[test]
    fn sent_cache_reinsert_moves_to_back() {
        let c = SentMessageCache::new(2, Duration::from_secs(60));
        c.insert("chat", "a", Arc::new(Message::default()));
        c.insert("chat", "b", Arc::new(Message::default()));
        c.insert("chat", "a", Arc::new(Message::default()));
        c.insert("chat", "c", Arc::new(Message::default()));
        // "b" is now the oldest and must be evicted, not the re-inserted "a".
        assert!(c.get("b").is_none());
        assert!(c.get("a").is_some());
        assert!(c.get("c").is_some());
        assert_eq!(c.len(), 2);
    }

    #[test]
    fn group_cache_ttl_keeps_millis() {
        let c = GroupMetadataCache::default();
        c.set_ttl(Duration::from_millis(500));
        assert_eq!(c.ttl(), Duration::from_millis(500));
        c.insert("g@g.us", meta());
        assert!(c.get("g@g.us").is_some());
    }
}
