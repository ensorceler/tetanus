use std::{
    collections::{ HashMap, VecDeque },
    sync::{ Mutex, atomic::{ AtomicU64, Ordering } },
    time::{ Instant },
};

use serde::{ Deserialize, Serialize };

const MAX_RECENT_SIZE: usize = 100;
const MAX_TOP_SIZE: usize = 10_000;

#[derive(Debug, Default, PartialEq, Clone, Serialize, Deserialize)]
pub enum QueryStatus {
    Forwarded,
    Blocked,
    #[default] Failed,
}

#[derive(Debug, Default, Clone, Serialize, Deserialize)]
pub struct QueryRecord {
    pub domain: String,
    pub origin: String,
    pub query_type: String,
    pub status: QueryStatus,
    pub latency_ms: u64,
}

#[derive(Debug)]
pub struct Stats {
    pub total_queries: AtomicU64,
    pub total_blocked_queries: AtomicU64,
    pub total_forwarded_queries: AtomicU64,
    pub total_failed_queries: AtomicU64,

    pub blocklist_size: u64,
    pub started_at: Instant,

    pub recent_queries: Mutex<VecDeque<QueryRecord>>,
    pub top_queried: Mutex<HashMap<String, u64>>,
    pub top_blocked: Mutex<HashMap<String, u64>>,
}

#[derive(Debug, Default, Serialize, Deserialize)]
pub struct StatsSnapshot {
    pub total_queries: u64,
    pub total_blocked: u64,
    pub total_forwarded: u64,
    pub total_failed: u64,
    pub blocklist_size: u64,
    pub uptime_secs: u64,
    pub recent_queries: Vec<QueryRecord>,
    pub top_queried: Vec<(String, u64)>,
    pub top_blocked: Vec<(String, u64)>,
}

impl Stats {
    pub fn new(blocklist_size: u64) -> Stats {
        return Stats {
            total_queries: AtomicU64::new(0),
            total_blocked_queries: AtomicU64::new(0),
            total_forwarded_queries: AtomicU64::new(0),
            total_failed_queries: AtomicU64::new(0),
            blocklist_size,
            started_at: Instant::now(),
            recent_queries: Mutex::new(VecDeque::new()),
            top_queried: Mutex::new(HashMap::new()),
            top_blocked: Mutex::new(HashMap::new()),
        };
    }

    pub fn record(&self, record: QueryRecord) {
        self.total_queries.fetch_add(1, Ordering::Relaxed);

        match record.status {
            QueryStatus::Failed => {
                self.total_failed_queries.fetch_add(1, Ordering::Relaxed);
            }
            QueryStatus::Blocked => {
                self.total_blocked_queries.fetch_add(1, Ordering::Relaxed);
            }
            QueryStatus::Forwarded => {
                self.total_forwarded_queries.fetch_add(1, Ordering::Relaxed);
            }
        }

        let mut recent_queries = self.recent_queries.lock().unwrap();

        if recent_queries.len() > MAX_RECENT_SIZE {
            recent_queries.pop_front();
        }
        recent_queries.push_back(record.clone());

        let mut top_queried = self.top_queried.lock().unwrap();
        if top_queried.len() < MAX_TOP_SIZE || top_queried.contains_key(&record.domain) {
            *top_queried.entry(record.domain.clone()).or_insert(0) += 1;
        }

        if record.status == QueryStatus::Blocked {
            let mut top_blocked = self.top_blocked.lock().unwrap();
            if top_blocked.len() < MAX_TOP_SIZE || top_blocked.contains_key(&record.domain) {
                *top_blocked.entry(record.domain.clone()).or_insert(0) += 1;
            }
        }
    }

    pub fn snapshot(&self) -> StatsSnapshot {
        let total_queries = self.total_queries.load(Ordering::Relaxed);
        let total_blocked = self.total_blocked_queries.load(Ordering::Relaxed);
        let total_forwarded = self.total_forwarded_queries.load(Ordering::Relaxed);
        let total_failed = self.total_failed_queries.load(Ordering::Relaxed);

        let recent_queries: Vec<QueryRecord> = self.recent_queries
            .lock()
            .unwrap()
            .iter()
            .cloned()
            .collect();

        let mut top_queried: Vec<(String, u64)> = self.top_queried
            .lock()
            .unwrap()
            .iter()
            .map(|x| { (x.0.clone(), x.1.clone()) })
            .collect();

        let mut top_blocked: Vec<(String, u64)> = self.top_blocked
            .lock()
            .unwrap()
            .iter()
            .map(|x| { (x.0.clone(), x.1.clone()) })
            .collect();

        top_queried.sort_by(|a, b| { b.1.cmp(&a.1) });
        top_blocked.sort_by(|a, b| { b.1.cmp(&a.1) });

        StatsSnapshot {
            total_queries,
            total_blocked,
            total_forwarded,
            total_failed,
            blocklist_size: self.blocklist_size,
            uptime_secs: self.started_at.elapsed().as_secs(),
            recent_queries,
            top_queried,
            top_blocked,
        }
    }
}
