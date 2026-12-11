//! # 按需读的实现：定位读 ＋ 预取 ＋ 读盘字节计数
//!
//! 这一层是**纯 std**（不依赖 candle）⇒ ⇒ 两种构建都能用，也能被单测直接钉住。
//!
//! ## 口径（必须如实）
//!
//! - **bytes_read ＝ 我们向文件系统请求的字节数**（不含 OS 页缓存命中后的物理盘 I/O）。
//!   这一刀走普通文件读 ⇒ ⇒ 手机 UFS 上的同类数字属于**推断**，不是实测。
//! - **预取命中** ＝ 那一块在用到之前已经被后台线程读好了 ⇒ ⇒ 不计入
//!   bytes_read（因为没在用到的那一刻读）⇒ ⇒ 但计入 prefetch_hits。

use crate::placement::index::WeightIndex;
use crate::placement::{PlacementError, PlacementResult};
use std::collections::{HashMap, HashSet};
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{mpsc::SyncSender, Arc, Condvar, Mutex};
use std::thread::{self, JoinHandle};

/// 一次字节跨度读＝缓存键。
type SpanKey = (u64, u64);

/// 存储选项。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct StoreOptions {
    /// **绕开 OS 页缓存**直读（Windows 上用 FILE_FLAG_NO_BUFFERING）。
    ///
    /// 为什么需要这一档：本机的 checkpoint 只有 0.94 GB，而宿主有 15.9 GB RAM
    /// ⇒ ⇒ 普通的文件读**全部命中页缓存** ⇒ ⇒ 「按需读」那一格测到的是
    /// 内存带宽，不是盘带宽 ⇒ ⇒ 取舍读数会**偏乐观**。
    /// 直读那一档才是「盘真的在读」的读数（与手机的 UFS 口径可比）。
    pub direct: bool,
}

/// 读盘计数器。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct StoreStats {
    /// 向文件系统请求的字节总数。
    pub bytes_read: u64,
    /// 读次数（跨度级）。
    pub reads: u64,
    /// 预取命中次数（用到之前已经读好了）。
    pub prefetch_hits: u64,
    /// 预取未命中次数（用到时现场读）。
    pub prefetch_misses: u64,
    /// 发起过的预取请求数。
    pub prefetch_requests: u64,
}

struct Inner {
    path: PathBuf,
    file: Mutex<File>,
    /// 直读句柄（Windows: FILE_FLAG_NO_BUFFERING）⇒ ⇒ 不走页缓存。
    direct_file: Option<Mutex<File>>,
    /// 文件总长（直读时要判断「读到的对齐区间有没有越过文件尾」）。
    file_len: u64,
    /// 预取好的跨度（用掉即删 ⇒ ⇒ 缓存里最多留「刚预取的那几块」）。
    cache: Mutex<HashMap<SpanKey, Arc<Vec<u8>>>>,
    /// 正在被预取线程读的跨度。
    inflight: Mutex<HashSet<SpanKey>>,
    cv: Condvar,
    tx: Mutex<Option<SyncSender<SpanKey>>>,
    worker: Mutex<Option<JoinHandle<()>>>,
    bytes_read: AtomicU64,
    reads: AtomicU64,
    prefetch_hits: AtomicU64,
    prefetch_misses: AtomicU64,
    prefetch_requests: AtomicU64,
}

/// 按需读的权重存储。
pub struct WeightStore {
    inner: Arc<Inner>,
}

impl WeightStore {
    /// 打开一个 safetensors 文件当按需读源（走页缓存）。
    pub fn open(index: &WeightIndex) -> PlacementResult<WeightStore> {
        WeightStore::open_with(index, StoreOptions::default())
    }

    /// 打开一个 safetensors 文件当按需读源，可选**无缓冲直读**。
    pub fn open_with(index: &WeightIndex, options: StoreOptions) -> PlacementResult<WeightStore> {
        let file = File::open(&index.path)
            .map_err(|e| PlacementError::Io(format!("open {}: {e}", index.path.display())))?;
        let file_len = std::fs::metadata(&index.path).map(|m| m.len()).unwrap_or(0);
        let direct_file = if options.direct {
            open_direct(&index.path).map(Mutex::new)
        } else {
            None
        };
        let inner = Arc::new(Inner {
            path: index.path.clone(),
            file: Mutex::new(file),
            direct_file,
            file_len,
            cache: Mutex::new(HashMap::new()),
            inflight: Mutex::new(HashSet::new()),
            cv: Condvar::new(),
            tx: Mutex::new(None),
            worker: Mutex::new(None),
            bytes_read: AtomicU64::new(0),
            reads: AtomicU64::new(0),
            prefetch_hits: AtomicU64::new(0),
            prefetch_misses: AtomicU64::new(0),
            prefetch_requests: AtomicU64::new(0),
        });
        let worker = spawn_worker(inner.clone())?;
        *inner.worker.lock().unwrap() = Some(worker);
        Ok(WeightStore { inner })
    }

    pub fn path(&self) -> &std::path::Path {
        &self.inner.path
    }

    /// 直读句柄**真的开成了**吗？（开不成会静默退回普通读 ⇒ ⇒ 读数必须能说清这一点）
    pub fn is_direct(&self) -> bool {
        self.inner.direct_file.is_some()
    }

    pub fn stats(&self) -> StoreStats {
        StoreStats {
            bytes_read: self.inner.bytes_read.load(Ordering::Relaxed),
            reads: self.inner.reads.load(Ordering::Relaxed),
            prefetch_hits: self.inner.prefetch_hits.load(Ordering::Relaxed),
            prefetch_misses: self.inner.prefetch_misses.load(Ordering::Relaxed),
            prefetch_requests: self.inner.prefetch_requests.load(Ordering::Relaxed),
        }
    }

    /// 读一段字节。**优先吃预取好的**；预取在飞 ⇒ 等它；都没有 ⇒ 现场读。
    pub fn read_span(&self, offset: u64, len: u64) -> PlacementResult<Arc<Vec<u8>>> {
        let key = (offset, len);
        if len == 0 {
            return Ok(Arc::new(Vec::new()));
        }
        {
            let mut cache = self.inner.cache.lock().unwrap();
            if let Some(v) = cache.remove(&key) {
                self.inner.prefetch_hits.fetch_add(1, Ordering::Relaxed);
                return Ok(v);
            }
        }
        {
            let inflight = self.inner.inflight.lock().unwrap();
            if inflight.contains(&key) {
                drop(inflight);
                let mut cache = self.inner.cache.lock().unwrap();
                while !cache.contains_key(&key) {
                    cache = self.inner.cv.wait(cache).unwrap();
                }
                let v = cache
                    .remove(&key)
                    .expect("prefetched span must be in the cache once notified");
                self.inner.prefetch_hits.fetch_add(1, Ordering::Relaxed);
                return Ok(v);
            }
        }
        // 现场读之前再看一眼缓存（预取线程可能刚好在这中间写进去了）。
        {
            let mut cache = self.inner.cache.lock().unwrap();
            if let Some(v) = cache.remove(&key) {
                self.inner.prefetch_hits.fetch_add(1, Ordering::Relaxed);
                return Ok(v);
            }
        }
        self.inner.prefetch_misses.fetch_add(1, Ordering::Relaxed);
        let data = self.read_bytes(offset, len)?;
        // ⚠️ **主线程的同步读也要记账**（否则「读盘字节数」只统计了预取线程那一半）
        // ⇒ ⇒ 读多少、读在哪，都得在案。
        self.inner.bytes_read.fetch_add(len, Ordering::Relaxed);
        self.inner.reads.fetch_add(1, Ordering::Relaxed);
        Ok(Arc::new(data))
    }

    /// 发起一次预取（后台线程读）。**不阻塞调用方**。
    pub fn prefetch_span(&self, offset: u64, len: u64) {
        if len == 0 {
            return;
        }
        let key = (offset, len);
        {
            let cache = self.inner.cache.lock().unwrap();
            if cache.contains_key(&key) {
                return;
            }
        }
        {
            let mut inflight = self.inner.inflight.lock().unwrap();
            if !inflight.insert(key) {
                return;
            }
        }
        self.inner.prefetch_requests.fetch_add(1, Ordering::Relaxed);
        let tx = self.inner.tx.lock().unwrap().clone();
        match tx {
            Some(tx) => {
                if tx.send(key).is_err() {
                    // 预取线程已经没了 ⇒ ⇒ 别把这一块永远挂在 inflight 里。
                    self.inner.inflight.lock().unwrap().remove(&key);
                    self.inner.cv.notify_all();
                }
            }
            None => {
                self.inner.inflight.lock().unwrap().remove(&key);
                self.inner.cv.notify_all();
            }
        }
    }

    /// 读一段字节：**能直读就直读**（绕开页缓存）⇒ ⇒ 读不到就退回普通读。
    fn read_bytes(&self, offset: u64, len: u64) -> PlacementResult<Vec<u8>> {
        if let Some(f) = &self.inner.direct_file {
            if let Ok(data) = read_unbuffered(f, offset, len, self.inner.file_len) {
                return Ok(data);
            }
        }
        read_from_file(&self.inner.file, offset, len)
    }
}

impl Drop for WeightStore {
    fn drop(&mut self) {
        // 关掉通道 ⇒ ⇒ 预取线程的 recv 立刻返回 Err ⇒ ⇒ 线程退出。
        {
            let mut tx = self.inner.tx.lock().unwrap();
            *tx = None;
        }
        if let Some(h) = self.inner.worker.lock().unwrap().take() {
            let _ = h.join();
        }
    }
}

/// 打开一个**无缓冲**句柄（Windows: FILE_FLAG_NO_BUFFERING）⇒ ⇒ 读不经过页缓存。
#[cfg(windows)]
fn open_direct(path: &std::path::Path) -> Option<File> {
    use std::os::windows::fs::OpenOptionsExt;
    const FILE_FLAG_NO_BUFFERING: u32 = 0x2000_0000;
    std::fs::OpenOptions::new()
        .read(true)
        .custom_flags(FILE_FLAG_NO_BUFFERING)
        .open(path)
        .ok()
}

#[cfg(not(windows))]
fn open_direct(_path: &std::path::Path) -> Option<File> {
    None
}

/// 无缓冲直读一段字节。
///
/// ⚠️ Windows 的无缓冲 I/O 要求：**文件偏移与读长都按扇区（512/4096）对齐**、
/// **缓冲区首地址也对齐** ⇒ ⇒ 这里把区间向下/向上对齐到 4096，再把要的字节切出来。
#[cfg(windows)]
fn read_unbuffered(
    file: &Mutex<File>,
    offset: u64,
    len: u64,
    file_len: u64,
) -> Result<Vec<u8>, String> {
    use std::io::{Read, Seek, SeekFrom};
    const SECTOR: u64 = 4096;
    let aligned_off = offset & !(SECTOR - 1);
    let end = offset + len;
    let aligned_len = ((end + SECTOR - 1) & !(SECTOR - 1)) - aligned_off;
    if aligned_off + aligned_len > file_len {
        return Err("aligned read would run past the end of the file".to_string());
    }
    let mut buf = vec![0u8; (aligned_len + SECTOR) as usize];
    let base = buf.as_ptr() as usize;
    let pad = (SECTOR as usize - base % SECTOR as usize) % SECTOR as usize;
    {
        let mut f = file.lock().unwrap();
        f.seek(SeekFrom::Start(aligned_off))
            .map_err(|e| format!("seek: {e}"))?;
        let slice = &mut buf[pad..pad + aligned_len as usize];
        f.read_exact(slice).map_err(|e| format!("read: {e}"))?;
    }
    let rel = (offset - aligned_off) as usize;
    Ok(buf[pad + rel..pad + rel + len as usize].to_vec())
}

#[cfg(not(windows))]
fn read_unbuffered(
    _file: &Mutex<File>,
    _offset: u64,
    _len: u64,
    _file_len: u64,
) -> Result<Vec<u8>, String> {
    Err("unbuffered reads are only wired for Windows".to_string())
}

/// 从文件里定位读一段字节。
fn read_from_file(file: &Mutex<File>, offset: u64, len: u64) -> PlacementResult<Vec<u8>> {
    let mut f = file.lock().unwrap();
    f.seek(SeekFrom::Start(offset)).map_err(|e| {
        PlacementError::Io(format!("seek to {offset}: {e}"))
    })?;
    let mut buf = vec![0u8; len as usize];
    f.read_exact(&mut buf).map_err(|e| {
        PlacementError::Io(format!("read {len} bytes at {offset}: {e}"))
    })?;
    Ok(buf)
}

/// 起预取线程：它自己开一个文件句柄 ⇒ ⇒ 不与主线程抢同一个 seek 位置。
fn spawn_worker(inner: Arc<Inner>) -> PlacementResult<JoinHandle<()>> {
    let (tx, rx) = std::sync::mpsc::sync_channel::<SpanKey>(8);
    *inner.tx.lock().unwrap() = Some(tx);
    let file = File::open(&inner.path)
        .map_err(|e| PlacementError::Io(format!("open {}: {e}", inner.path.display())))?;
    let direct = inner.direct_file.as_ref().map(|f| {
        f.lock().unwrap().try_clone().ok()
    });
    let direct = match direct {
        Some(Some(f)) => Some(Mutex::new(f)),
        _ => None,
    };
    let file_len = inner.file_len;
    thread::Builder::new()
        .name("neuron-placement-prefetch".to_string())
        .spawn(move || {
            let file = Mutex::new(file);
            while let Ok(key) = rx.recv() {
                let (offset, len) = key;
                let result = match &direct {
                    Some(f) => {
                        read_unbuffered(f, offset, len, file_len).or_else(|_| {
                            read_from_file(&file, offset, len)
                        })
                    }
                    None => read_from_file(&file, offset, len),
                };
                match result {
                    Ok(data) => {
                        inner.bytes_read.fetch_add(data.len() as u64, Ordering::Relaxed);
                        inner.reads.fetch_add(1, Ordering::Relaxed);
                        let mut cache = inner.cache.lock().unwrap();
                        cache.insert(key, Arc::new(data));
                        drop(cache);
                        inner.inflight.lock().unwrap().remove(&key);
                        inner.cv.notify_all();
                    }
                    Err(_) => {
                        inner.inflight.lock().unwrap().remove(&key);
                        inner.cv.notify_all();
                    }
                }
            }
        })
        .map_err(|e| PlacementError::Io(format!("spawn prefetch thread: {e}")))
}
