use crate::types::{init_auth_creds, AuthenticationCreds};
use crate::utils::crypto::CryptoError;
use serde::{de::DeserializeOwned, Serialize};
use serde_json::Value;
use std::collections::{HashMap, HashSet, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex as StdMutex, MutexGuard};
use std::time::Duration;
use thiserror::Error;
use tokio::fs;
use tokio::sync::{Mutex, Notify};

/// Default maximum number of key entries kept in memory.
pub const DEFAULT_MAX_KEY_CACHE_ENTRIES: usize = 16_384;
/// Default write-behind flush interval in milliseconds.
pub const DEFAULT_FLUSH_INTERVAL_MS: u64 = 75;

#[derive(Debug, Error)]
pub enum AuthStateError {
    #[error("io error: {0}")]
    Io(#[from] std::io::Error),
    #[error("json error: {0}")]
    Json(#[from] serde_json::Error),
    #[error("crypto error: {0}")]
    Crypto(#[from] CryptoError),
    #[error("path {0} exists and is not a directory")]
    NotADirectory(String),
}

/// Tunables for [`MultiFileAuthState`].
#[derive(Debug, Clone)]
pub struct MultiFileAuthStateOptions {
    /// When true (default) `set_keys` only updates memory and a background task persists
    /// changes in batches. When false every `set_keys` writes to disk before returning.
    pub write_behind: bool,
    /// Delay between the first pending change and the batched disk write.
    pub flush_interval_ms: u64,
    /// Maximum number of cached key entries (dirty entries are never evicted).
    pub max_cache_entries: usize,
}

impl Default for MultiFileAuthStateOptions {
    fn default() -> Self {
        Self {
            write_behind: true,
            flush_interval_ms: DEFAULT_FLUSH_INTERVAL_MS,
            max_cache_entries: DEFAULT_MAX_KEY_CACHE_ENTRIES,
        }
    }
}

struct Entry {
    value: Option<Value>,
    ver: u64,
    dirty: bool,
    queued: bool,
}

struct KeyCache {
    entries: HashMap<String, Entry>,
    /// Eviction order (FIFO). Only contains keys whose entry has `queued == true`.
    order: VecDeque<String>,
    dirty: HashSet<String>,
    ver: u64,
}

impl KeyCache {
    fn new() -> Self {
        Self {
            entries: HashMap::with_capacity(256),
            order: VecDeque::with_capacity(256),
            dirty: HashSet::new(),
            ver: 0,
        }
    }

    fn evict(&mut self, cap: usize) {
        let mut budget = self.order.len();
        while self.entries.len() > cap && budget > 0 {
            budget -= 1;
            let Some(key) = self.order.pop_front() else {
                break;
            };
            match self.entries.get_mut(&key) {
                Some(e) if e.dirty => e.queued = false,
                Some(_) => {
                    self.entries.remove(&key);
                }
                None => {}
            }
        }
    }

    /// Insert a value read from disk only if nothing is cached for the key yet.
    fn insert_loaded(&mut self, key: String, value: Option<Value>, cap: usize) {
        if self.entries.contains_key(&key) {
            return;
        }
        self.order.push_back(key.clone());
        self.entries.insert(
            key,
            Entry {
                value,
                ver: 0,
                dirty: false,
                queued: true,
            },
        );
        self.evict(cap);
    }

    /// Set a value (source of truth) and mark it dirty.
    fn set(&mut self, key: String, value: Option<Value>, cap: usize) {
        self.ver += 1;
        let ver = self.ver;
        match self.entries.get_mut(&key) {
            Some(e) => {
                e.value = value;
                e.ver = ver;
                e.dirty = true;
                if !e.queued {
                    e.queued = true;
                    self.order.push_back(key.clone());
                }
            }
            None => {
                self.order.push_back(key.clone());
                self.entries.insert(
                    key.clone(),
                    Entry {
                        value,
                        ver,
                        dirty: true,
                        queued: true,
                    },
                );
            }
        }
        self.dirty.insert(key);
        self.evict(cap);
    }
}

struct Inner {
    folder: PathBuf,
    cache: StdMutex<KeyCache>,
    flush_lock: StdMutex<()>,
    notify: Notify,
    write_behind: AtomicBool,
    flush_interval_ms: AtomicU64,
    max_entries: AtomicUsize,
    shutdown: AtomicBool,
}

fn fix_file_name(file: &str) -> String {
    file.replace('/', "__").replace(':', "-")
}

fn lock<T>(m: &StdMutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

fn key_file(key_type: &str, id: &str) -> String {
    format!("{}-{}.json", key_type, id)
}

impl Inner {
    fn cap(&self) -> usize {
        self.max_entries.load(Ordering::Relaxed).max(1)
    }

    fn has_dirty(&self) -> bool {
        !lock(&self.cache).dirty.is_empty()
    }

    fn read_file(folder: &Path, file: &str) -> Option<Value> {
        let raw = std::fs::read(folder.join(fix_file_name(file))).ok()?;
        serde_json::from_slice(&raw).ok()
    }

    /// Persist every dirty entry (latest value wins). Blocking.
    fn flush_blocking(&self) -> Result<(), AuthStateError> {
        let _flush_guard = lock(&self.flush_lock);
        let snapshot: Vec<(String, u64, Option<Value>)> = {
            let cache = lock(&self.cache);
            cache
                .dirty
                .iter()
                .filter_map(|k| cache.entries.get(k).map(|e| (k.clone(), e.ver, e.value.clone())))
                .collect()
        };
        if snapshot.is_empty() {
            return Ok(());
        }

        let mut done: Vec<(String, u64)> = Vec::with_capacity(snapshot.len());
        let mut first_err: Option<AuthStateError> = None;
        for (file, ver, value) in snapshot {
            let fixed = fix_file_name(&file);
            let path = self.folder.join(&fixed);
            let res: Result<(), AuthStateError> = match &value {
                Some(v) => (|| {
                    let bytes = serde_json::to_vec(v)?;
                    let tmp = self.folder.join(format!("{}.tmp", fixed));
                    std::fs::write(&tmp, bytes)?;
                    std::fs::rename(&tmp, &path)?;
                    Ok(())
                })(),
                None => match std::fs::remove_file(&path) {
                    Ok(()) => Ok(()),
                    Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
                    Err(e) => Err(e.into()),
                },
            };
            match res {
                Ok(()) => done.push((file, ver)),
                Err(e) => {
                    if first_err.is_none() {
                        first_err = Some(e);
                    }
                }
            }
        }

        let cap = self.cap();
        let mut cache = lock(&self.cache);
        for (file, ver) in done {
            let mut requeue = false;
            if let Some(e) = cache.entries.get_mut(&file) {
                if e.ver == ver {
                    e.dirty = false;
                    if !e.queued {
                        e.queued = true;
                        requeue = true;
                    }
                    cache.dirty.remove(&file);
                }
            }
            if requeue {
                cache.order.push_back(file);
            }
        }
        cache.evict(cap);
        drop(cache);

        match first_err {
            Some(e) => Err(e),
            None => Ok(()),
        }
    }

    /// Load the given files (cache misses) from disk in one blocking batch and
    /// populate the cache without overwriting anything set in the meantime.
    async fn fetch_missing(self: &Arc<Self>, files: Vec<String>) -> Vec<Option<Value>> {
        const MAX_ATTEMPTS: usize = 3;
        let cap = self.cap();
        let mut out: Vec<Option<Value>> = vec![None; files.len()];
        let mut pending: Vec<usize> = (0..files.len()).collect();
        for attempt in 1..=MAX_ATTEMPTS {
            let start_ver = lock(&self.cache).ver;
            let this = Arc::clone(self);
            let files_for_task: Vec<String> = pending.iter().map(|&i| files[i].clone()).collect();
            let n = files_for_task.len();
            let loaded: Vec<Option<Value>> = tokio::task::spawn_blocking(move || {
                files_for_task
                    .iter()
                    .map(|f| Inner::read_file(&this.folder, f))
                    .collect()
            })
            .await
            .unwrap_or_else(|_| vec![None; n]);

            let mut cache = lock(&self.cache);
            let unchanged = cache.ver == start_ver;
            let last = attempt == MAX_ATTEMPTS;
            let mut still = Vec::new();
            for (idx, value) in pending.into_iter().zip(loaded) {
                if let Some(e) = cache.entries.get(&files[idx]) {
                    out[idx] = e.value.clone();
                } else if unchanged {
                    cache.insert_loaded(files[idx].clone(), value.clone(), cap);
                    out[idx] = value;
                } else if last {
                    // Out of attempts: return what was read.
                    out[idx] = value;
                } else {
                    // The cache changed during the read; the disk value may be stale.
                    still.push(idx);
                }
            }
            drop(cache);
            if still.is_empty() {
                break;
            }
            pending = still;
        }
        out
    }
}

async fn flusher_task(inner: Arc<Inner>) {
    loop {
        inner.notify.notified().await;
        if inner.shutdown.load(Ordering::Acquire) {
            break;
        }
        let ms = inner.flush_interval_ms.load(Ordering::Relaxed);
        if ms > 0 {
            tokio::time::sleep(Duration::from_millis(ms)).await;
        }
        if inner.shutdown.load(Ordering::Acquire) {
            break;
        }
        if !inner.has_dirty() {
            continue;
        }
        let i2 = Arc::clone(&inner);
        let res = tokio::task::spawn_blocking(move || i2.flush_blocking()).await;
        if !matches!(res, Ok(Ok(()))) {
            // Retry later (at most once a second) without a hot loop.
            tokio::time::sleep(Duration::from_millis(ms.max(1000))).await;
            inner.notify.notify_one();
        }
    }
}

pub struct MultiFileAuthState {
    folder: PathBuf,
    pub creds: AuthenticationCreds,
    creds_lock: Arc<Mutex<()>>,
    inner: Arc<Inner>,
}

impl Drop for MultiFileAuthState {
    fn drop(&mut self) {
        self.inner.shutdown.store(true, Ordering::Release);
        self.inner.notify.notify_one();
        // Best-effort final synchronous flush so nothing pending is lost on a clean drop.
        let _ = self.inner.flush_blocking();
    }
}

impl MultiFileAuthState {
    pub async fn new(folder: impl AsRef<Path>) -> Result<Self, AuthStateError> {
        Self::new_with_options(folder, MultiFileAuthStateOptions::default()).await
    }

    pub async fn new_with_options(
        folder: impl AsRef<Path>,
        options: MultiFileAuthStateOptions,
    ) -> Result<Self, AuthStateError> {
        let folder = folder.as_ref().to_path_buf();

        match fs::metadata(&folder).await {
            Ok(meta) => {
                if !meta.is_dir() {
                    return Err(AuthStateError::NotADirectory(
                        folder.to_string_lossy().into_owned(),
                    ));
                }
            }
            Err(_) => {
                fs::create_dir_all(&folder).await?;
            }
        }

        let inner = Arc::new(Inner {
            folder: folder.clone(),
            cache: StdMutex::new(KeyCache::new()),
            flush_lock: StdMutex::new(()),
            notify: Notify::new(),
            write_behind: AtomicBool::new(options.write_behind),
            flush_interval_ms: AtomicU64::new(options.flush_interval_ms),
            max_entries: AtomicUsize::new(options.max_cache_entries.max(1)),
            shutdown: AtomicBool::new(false),
        });
        tokio::spawn(flusher_task(Arc::clone(&inner)));

        let mut state = Self {
            folder,
            creds: init_auth_creds()?,
            creds_lock: Arc::new(Mutex::new(())),
            inner,
        };

        if let Some(loaded) = state.read_data::<AuthenticationCreds>("creds.json").await {
            state.creds = loaded;
        }

        Ok(state)
    }

    /// Enable/disable write-behind persistence. When disabled, `set_keys` writes to disk
    /// before returning. Pending changes are flushed by the next flush.
    pub fn set_write_behind(&self, enabled: bool) {
        self.inner.write_behind.store(enabled, Ordering::Relaxed);
    }

    pub fn write_behind_enabled(&self) -> bool {
        self.inner.write_behind.load(Ordering::Relaxed)
    }

    /// Set the write-behind flush interval (milliseconds).
    pub fn set_flush_interval_ms(&self, ms: u64) {
        self.inner.flush_interval_ms.store(ms, Ordering::Relaxed);
    }

    /// Set the maximum number of cached entries (dirty entries are never evicted).
    pub fn set_max_cache_entries(&self, max: usize) {
        self.inner.max_entries.store(max.max(1), Ordering::Relaxed);
    }

    /// Number of key files changed in memory but not yet written to disk.
    pub fn pending_writes(&self) -> usize {
        lock(&self.inner.cache).dirty.len()
    }

    /// Number of entries currently cached in memory.
    pub fn cached_entries(&self) -> usize {
        lock(&self.inner.cache).entries.len()
    }

    /// Force all pending key changes to disk. Call before shutdown.
    pub async fn flush(&self) -> Result<(), AuthStateError> {
        if !self.inner.has_dirty() {
            return Ok(());
        }
        let inner = Arc::clone(&self.inner);
        match tokio::task::spawn_blocking(move || inner.flush_blocking()).await {
            Ok(res) => res,
            Err(e) => Err(AuthStateError::Io(std::io::Error::other(e.to_string()))),
        }
    }

    async fn write_data<T: Serialize>(&self, data: &T, file: &str) -> Result<(), AuthStateError> {
        let fixed = fix_file_name(file);
        let file_path = self.folder.join(&fixed);
        let tmp_path = self.folder.join(format!("{}.tmp", fixed));
        let serialized = serde_json::to_vec(data)?;
        let _guard = self.creds_lock.lock().await;
        fs::write(&tmp_path, serialized).await?;
        fs::rename(&tmp_path, &file_path).await?;
        Ok(())
    }

    async fn read_data<T: DeserializeOwned>(&self, file: &str) -> Option<T> {
        let file_path = self.folder.join(fix_file_name(file));
        let raw = fs::read(&file_path).await.ok()?;
        serde_json::from_slice(&raw).ok()
    }

    pub async fn save_creds(&self) -> Result<(), AuthStateError> {
        self.write_data(&self.creds, "creds.json").await
    }

    pub async fn write_creds(&self, creds: &AuthenticationCreds) -> Result<(), AuthStateError> {
        self.write_data(creds, "creds.json").await
    }

    pub async fn get_keys(&self, key_type: &str, ids: &[String]) -> HashMap<String, Option<Value>> {
        let mut result = HashMap::with_capacity(ids.len());
        let mut misses: Vec<(String, String)> = Vec::new();

        {
            let cache = lock(&self.inner.cache);
            for id in ids {
                let file = key_file(key_type, id);
                if let Some(e) = cache.entries.get(&file) {
                    result.insert(id.clone(), e.value.clone());
                } else {
                    misses.push((id.clone(), file));
                }
            }
        }

        if misses.is_empty() {
            return result;
        }

        let (miss_ids, files): (Vec<String>, Vec<String>) = misses.into_iter().unzip();
        let loaded = self.inner.fetch_missing(files).await;
        for (id, value) in miss_ids.into_iter().zip(loaded) {
            result.insert(id, value);
        }
        result
    }

    /// Fetch one key and deserialize it by reference (no `Value` clone on cache hits).
    pub async fn get_key_typed<T: DeserializeOwned>(&self, key_type: &str, id: &str) -> Option<T> {
        let file = key_file(key_type, id);
        {
            let cache = lock(&self.inner.cache);
            if let Some(e) = cache.entries.get(&file) {
                return e.value.as_ref().and_then(|v| T::deserialize(v).ok());
            }
        }
        let loaded = self.inner.fetch_missing(vec![file]).await;
        loaded
            .into_iter()
            .next()
            .flatten()
            .and_then(|v| T::deserialize(&v).ok())
    }

    /// Typed counterpart of [`get_key_typed`]; `None` deletes the key.
    pub async fn set_key_typed<T: Serialize>(
        &self,
        key_type: &str,
        id: &str,
        value: Option<&T>,
    ) -> Result<(), AuthStateError> {
        let value = match value {
            Some(v) => Some(serde_json::to_value(v)?),
            None => None,
        };
        self.apply_sets(vec![(key_file(key_type, id), value)]).await
    }

    async fn apply_sets(&self, ops: Vec<(String, Option<Value>)>) -> Result<(), AuthStateError> {
        if ops.is_empty() {
            return Ok(());
        }
        {
            let cap = self.inner.cap();
            let mut cache = lock(&self.inner.cache);
            for (file, value) in ops {
                cache.set(file, value, cap);
            }
        }
        if self.inner.write_behind.load(Ordering::Relaxed) {
            self.inner.notify.notify_one();
            Ok(())
        } else {
            self.flush().await
        }
    }

    pub async fn set_keys(
        &self,
        data: HashMap<String, HashMap<String, Option<Value>>>,
    ) -> Result<(), AuthStateError> {
        let mut ops: Vec<(String, Option<Value>)> = Vec::new();
        for (category, entries) in data {
            for (id, value) in entries {
                ops.push((key_file(&category, &id), value));
            }
        }
        self.apply_sets(ops).await
    }

    /// Drop clean cached entries. Entries with unflushed changes are kept.
    pub async fn clear_cache(&self) {
        let mut cache = lock(&self.inner.cache);
        cache.entries.retain(|_, e| e.dirty);
        let keys: VecDeque<String> = cache.entries.keys().cloned().collect();
        cache.order = keys;
        for e in cache.entries.values_mut() {
            e.queued = true;
        }
    }
}

pub async fn use_multi_file_auth_state(
    folder: impl AsRef<Path>,
) -> Result<MultiFileAuthState, AuthStateError> {
    MultiFileAuthState::new(folder).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use rand::Rng;

    #[tokio::test]
    async fn test_multi_file_auth_state_roundtrip() {
        let suffix: u64 = rand::thread_rng().gen();
        let dir = std::env::temp_dir().join(format!("baileys_rs_auth_test_{}", suffix));

        let mut auth = use_multi_file_auth_state(&dir).await.unwrap();
        let original_reg_id = auth.creds.registration_id;
        auth.creds.registered = true;
        auth.save_creds().await.unwrap();

        let mut entries = HashMap::new();
        entries.insert(
            "573001234567:1".to_string(),
            Some(serde_json::json!({"ok": true})),
        );
        let mut batch = HashMap::new();
        batch.insert("session".to_string(), entries);
        auth.set_keys(batch).await.unwrap();
        auth.flush().await.unwrap();

        let reloaded = use_multi_file_auth_state(&dir).await.unwrap();
        assert_eq!(reloaded.creds.registration_id, original_reg_id);
        assert!(reloaded.creds.registered);

        let keys = reloaded
            .get_keys("session", &["573001234567:1".to_string()])
            .await;
        assert_eq!(
            keys.get("573001234567:1").unwrap(),
            &Some(serde_json::json!({"ok": true}))
        );

        let mut remove_entries = HashMap::new();
        remove_entries.insert("573001234567:1".to_string(), None);
        let mut remove_batch = HashMap::new();
        remove_batch.insert("session".to_string(), remove_entries);
        reloaded.set_keys(remove_batch).await.unwrap();
        reloaded.flush().await.unwrap();
        assert!(!dir.join("session-573001234567-1.json").exists());

        let after_remove = reloaded
            .get_keys("session", &["573001234567:1".to_string()])
            .await;
        assert_eq!(after_remove.get("573001234567:1").unwrap(), &None);

        let _ = fs::remove_dir_all(&dir).await;
    }

    fn one(t: &str, id: &str, v: Option<Value>) -> HashMap<String, HashMap<String, Option<Value>>> {
        let mut inner = HashMap::new();
        inner.insert(id.to_string(), v);
        let mut m = HashMap::new();
        m.insert(t.to_string(), inner);
        m
    }

    fn tmpdir(tag: &str) -> PathBuf {
        let suffix: u64 = rand::thread_rng().gen();
        std::env::temp_dir().join(format!("baileys_rs_{}_{}", tag, suffix))
    }

    #[tokio::test]
    async fn test_write_behind_visible_immediately_and_flush_persists() {
        let dir = tmpdir("wb");
        let auth = MultiFileAuthState::new(&dir).await.unwrap();
        auth.set_flush_interval_ms(60_000);
        auth.set_keys(one("session", "a", Some(serde_json::json!({"n": 1}))))
            .await
            .unwrap();
        auth.set_keys(one("session", "a", Some(serde_json::json!({"n": 2}))))
            .await
            .unwrap();
        assert_eq!(auth.pending_writes(), 1);
        assert!(!dir.join("session-a.json").exists());
        let got = auth.get_keys("session", &["a".to_string()]).await;
        assert_eq!(got["a"], Some(serde_json::json!({"n": 2})));
        auth.flush().await.unwrap();
        assert_eq!(auth.pending_writes(), 0);
        let raw = std::fs::read(dir.join("session-a.json")).unwrap();
        assert_eq!(
            serde_json::from_slice::<Value>(&raw).unwrap(),
            serde_json::json!({"n": 2})
        );
        let _ = fs::remove_dir_all(&dir).await;
    }

    #[tokio::test]
    async fn test_background_flusher_writes() {
        let dir = tmpdir("bg");
        let auth = MultiFileAuthState::new(&dir).await.unwrap();
        auth.set_flush_interval_ms(10);
        auth.set_keys(one("pre-key", "7", Some(serde_json::json!(1))))
            .await
            .unwrap();
        for _ in 0..100 {
            if dir.join("pre-key-7.json").exists() && auth.pending_writes() == 0 {
                break;
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
        assert!(dir.join("pre-key-7.json").exists());
        let _ = fs::remove_dir_all(&dir).await;
    }

    #[tokio::test]
    async fn test_sync_mode_writes_before_return() {
        let dir = tmpdir("sync");
        let auth = MultiFileAuthState::new_with_options(
            &dir,
            MultiFileAuthStateOptions {
                write_behind: false,
                ..Default::default()
            },
        )
        .await
        .unwrap();
        auth.set_keys(one("session", "s", Some(serde_json::json!(true))))
            .await
            .unwrap();
        assert!(dir.join("session-s.json").exists());
        auth.set_keys(one("session", "s", None)).await.unwrap();
        assert!(!dir.join("session-s.json").exists());
        let _ = fs::remove_dir_all(&dir).await;
    }

    #[tokio::test]
    async fn test_stale_disk_read_does_not_overwrite_set() {
        let dir = tmpdir("race");
        let auth = MultiFileAuthState::new(&dir).await.unwrap();
        std::fs::write(dir.join("session-x.json"), b"{\"v\":\"old\"}").unwrap();
        // Simulate a disk read that started before a concurrent set.
        let file = key_file("session", "x");
        let start_ver = lock(&auth.inner.cache).ver;
        let stale = Inner::read_file(&auth.inner.folder, &file);
        auth.set_keys(one("session", "x", Some(serde_json::json!({"v": "new"}))))
            .await
            .unwrap();
        {
            let cap = auth.inner.cap();
            let mut c = lock(&auth.inner.cache);
            assert_ne!(c.ver, start_ver);
            c.insert_loaded(file, stale, cap);
        }
        let got = auth.get_keys("session", &["x".to_string()]).await;
        assert_eq!(got["x"], Some(serde_json::json!({"v": "new"})));
        let _ = fs::remove_dir_all(&dir).await;
    }

    #[tokio::test]
    async fn test_eviction_never_drops_dirty() {
        let dir = tmpdir("evict");
        let auth = MultiFileAuthState::new(&dir).await.unwrap();
        auth.set_flush_interval_ms(60_000);
        auth.set_max_cache_entries(4);
        for i in 0..20 {
            auth.set_keys(one("session", &i.to_string(), Some(serde_json::json!(i))))
                .await
                .unwrap();
        }
        assert_eq!(auth.pending_writes(), 20);
        for i in 0..20 {
            let got = auth.get_keys("session", &[i.to_string()]).await;
            assert_eq!(got[&i.to_string()], Some(serde_json::json!(i)));
        }
        auth.flush().await.unwrap();
        assert!(auth.cached_entries() <= 4);
        // Evicted entries come back from disk.
        for i in 0..20 {
            let v: Option<i32> = auth.get_key_typed("session", &i.to_string()).await;
            assert_eq!(v, Some(i));
        }
        let _ = fs::remove_dir_all(&dir).await;
    }

    #[tokio::test]
    async fn test_typed_helpers_and_drop_flushes() {
        let dir = tmpdir("typed");
        {
            let auth = MultiFileAuthState::new(&dir).await.unwrap();
            auth.set_flush_interval_ms(60_000);
            auth.set_key_typed("device-list", "u", Some(&vec!["0".to_string(), "1".to_string()]))
                .await
                .unwrap();
            let v: Option<Vec<String>> = auth.get_key_typed("device-list", "u").await;
            assert_eq!(v, Some(vec!["0".to_string(), "1".to_string()]));
        }
        assert!(dir.join("device-list-u.json").exists());
        let _ = fs::remove_dir_all(&dir).await;
    }
}
