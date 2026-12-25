//! Unified Rust SearchSession shared between the floating panel and main search window.
//! Orchestrates `findex-index` (names/content/regex/symbol/query/recent) and `findex-engine search-service`
//! (multimodal semantic search), merges hits via Reciprocal Rank Fusion (RRF), converts UTF-8
//! byte offsets to UTF-16 ranges, enforces metadata filters, and broadcasts full snapshots.

use crate::disk_index::{
    match_ranges_utf16, DiskIndexClient, DiskIndexFileMatches, DiskIndexRequest, DiskIndexResponse,
};
use crate::helper::SearchService;
use crate::media::MediaRegistry;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
use std::path::{Component, Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use tauri::async_runtime::JoinHandle;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SearchMode {
    #[default]
    Automatic,
    Meaning,
    Names,
    Content,
    Regex,
    Symbols,
    Query,
    Recent,
}

impl SearchMode {
    pub fn searches_content(self) -> bool {
        matches!(self, SearchMode::Content | SearchMode::Regex | SearchMode::Symbols)
    }

    pub fn uses_semantic(self) -> bool {
        matches!(self, SearchMode::Automatic | SearchMode::Meaning | SearchMode::Content)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ResultKind {
    Screenshots,
    Images,
    Documents,
    Video,
    Audio,
    Code,
    Folders,
    Other,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum MatchSource {
    Meaning,
    Name,
    Content,
    Symbol,
    Recent,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DiskIndexFilters {
    #[serde(default)]
    pub scope: String,
    #[serde(default)]
    pub ext: String,
    #[serde(default, rename = "type")]
    pub file_type: String,
    #[serde(default)]
    pub kind: String,
    #[serde(default)]
    pub size: String,
    #[serde(default)]
    pub mtime: String,
    #[serde(default)]
    pub git: String,
    #[serde(default = "default_case_mode")]
    pub case_mode: String,
    #[serde(default = "default_context")]
    pub context: usize,
    #[serde(default = "default_boost")]
    pub boost: bool,
    #[serde(default)]
    pub near: String,
    #[serde(default)]
    pub hide_ignored: bool,
}

fn default_case_mode() -> String {
    "smart".into()
}
fn default_context() -> usize {
    2
}
fn default_boost() -> bool {
    true
}

impl Default for DiskIndexFilters {
    fn default() -> Self {
        Self {
            scope: String::new(),
            ext: String::new(),
            file_type: String::new(),
            kind: String::new(),
            size: String::new(),
            mtime: String::new(),
            git: String::new(),
            case_mode: default_case_mode(),
            context: default_context(),
            boost: default_boost(),
            near: String::new(),
            hide_ignored: false,
        }
    }
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MatchLineDto {
    pub line: usize,
    pub text: String,
    pub col_utf16: usize,
    pub ranges_utf16: Vec<[usize; 2]>,
    pub is_definition: bool,
    pub before: Vec<String>,
    pub after: Vec<String>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SemanticHitDto {
    pub kind: String,
    pub excerpt: String,
    pub place: Option<String>,
    pub segment: String,
    pub loc: Option<f64>,
    pub loc_end: Option<f64>,
    pub focus: Option<f64>,
    pub size: u64,
    pub modified: u64,
    pub matched_meaning: bool,
    pub matched_words: bool,
    pub open_title: String,
    pub render_args: Option<(String, Option<f64>)>,
    pub info: Value,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DiskIndexHitDto {
    pub kind: String,
    pub size: Option<u64>,
    pub modified: Option<u64>,
    pub git: Option<String>,
    pub matches: Vec<MatchLineDto>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CombinedResultDto {
    pub id: String,
    pub path: String,
    pub name: String,
    pub folder: String,
    pub kind: ResultKind,
    pub sources: Vec<MatchSource>,
    pub media_token: String,
    pub is_weak_only: bool,
    pub semantic: Option<SemanticHitDto>,
    pub file: Option<DiskIndexHitDto>,
}

#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DiskIndexStatusDto {
    pub entries: Option<usize>,
    pub dirs: Option<usize>,
    pub index_bytes: Option<usize>,
    pub content_docs: Option<usize>,
    pub content_segments: Option<usize>,
    pub content_bytes: Option<usize>,
    pub content_pending: Option<usize>,
    pub full_disk_access: Option<bool>,
    pub app_full_disk_access: Option<bool>,
    pub status_error: Option<String>,
    pub checking_status: bool,
    pub helper_path: Option<String>,
    pub index_dir: Option<String>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionSnapshot {
    pub generation: u64,
    pub revision: u64,
    pub query: String,
    pub mode: SearchMode,
    pub filters: DiskIndexFilters,
    pub kind_filter: Option<ResultKind>,
    pub source_filter: Option<MatchSource>,
    pub selection: Option<String>,
    pub navigated: bool,
    pub show_weaker: bool,
    pub has_more: bool,
    pub weaker_count: usize,
    pub searching: bool,
    pub partial: bool,
    pub content_pending: usize,
    pub took_us: Option<u64>,
    pub error: Option<String>,
    pub encoder: String,
    pub has_folders: bool,
    pub has_code: bool,
    pub recent_searches: Vec<String>,
    pub results: Vec<CombinedResultDto>,
    pub disk_index_status: DiskIndexStatusDto,
}

#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq)]
enum DiskIndexLane {
    Names,
    Content,
    Single,
}

#[derive(Clone, Debug)]
struct DiskIndexRowInternal {
    path: String,
    kind: String,
    size: Option<u64>,
    modified: Option<u64>,
    git: Option<String>,
    matches: Vec<MatchLineDto>,
    sources: HashSet<MatchSource>,
}

#[derive(Clone, Debug, Default)]
struct DiskIndexLaneState {
    rows: Vec<DiskIndexRowInternal>,
    next: Option<usize>,
    error: Option<String>,
    unavailable: bool,
    took_us: Option<u64>,
    partial: bool,
    indexing: usize,
    loading: bool,
}

#[derive(Clone, Debug)]
struct SemanticRowInternal {
    path: String,
    dto: SemanticHitDto,
    weaker: bool,
}

#[derive(Clone, Debug, Default)]
struct SemanticLaneState {
    strong: Vec<SemanticRowInternal>,
    weaker: Vec<SemanticRowInternal>,
    error: Option<String>,
    loading: bool,
}

struct SessionState {
    generation: u64,
    snapshot_revision: u64,
    query: String,
    mode: SearchMode,
    filters: DiskIndexFilters,
    kind_filter: Option<ResultKind>,
    source_filter: Option<MatchSource>,
    selection: Option<String>,
    navigated: bool,
    follows_top: bool,
    show_weaker: bool,
    surfaces: HashSet<String>,
    disk_index_lanes: HashMap<DiskIndexLane, DiskIndexLaneState>,
    semantic: SemanticLaneState,
    encoder: String,
    has_folders: bool,
    has_code: bool,
    recent_searches: Vec<String>,
    active_recent_slot: Option<String>,
    shrinking_query: bool,
    disk_index_status: DiskIndexStatusDto,
    active_tasks: Vec<JoinHandle<()>>,
    recent_task: Option<JoinHandle<()>>,
    status_task: Option<JoinHandle<()>>,
    canonical_cache: HashMap<String, String>,
}

const MAX_RECENT_SEARCHES: usize = 8;
const RECENT_DWELL_MS: u64 = 1500;

pub type SnapshotEmitter = Arc<dyn Fn(&SessionSnapshot) + Send + Sync>;
pub type RecentsSink = Arc<dyn Fn(Vec<String>) + Send + Sync>;

pub struct SearchSession {
    state: Mutex<SessionState>,
    disk_index: DiskIndexClient,
    engine: Arc<SearchService>,
    media: Arc<MediaRegistry>,
    emitter: SnapshotEmitter,
    on_recents: RecentsSink,
    license_unlocked: Arc<AtomicBool>,
    auto_restarted_for_fda: AtomicBool,
}

fn parse_semantic_hit(
    v: &Value,
    mode: SearchMode,
    weaker: bool,
) -> Option<SemanticRowInternal> {
    let path = v["path"].as_str()?.to_string();
    let kind = v["kind"].as_str().unwrap_or("doc").to_string();
    let segment = v["segment"].as_str().unwrap_or("name").to_string();
    let loc = v["loc"].as_f64();
    let loc_end = v["loc_end"].as_f64();
    let focus = v["focus"].as_f64();
    let z = v["z"].as_f64().unwrap_or(0.0);
    let matched_meaning = z >= 2.0;
    let matched_words = v["keyword_rank"].is_number() || !matched_meaning;
    if mode == SearchMode::Meaning && !matched_meaning {
        return None;
    }
    let modified = v["modified"]
        .as_u64()
        .or_else(|| {
            v["modified"]
                .as_f64()
                .filter(|f| f.is_finite() && *f >= 0.0)
                .map(|f| f as u64)
        })
        .unwrap_or(0);
    let place = format_place(&segment, loc, loc_end, &kind);
    let render_args = match kind.as_str() {
        "image" | "screenshot" => Some(("image".to_string(), None)),
        "video" => Some(("video".to_string(), Some(loc.unwrap_or(0.5)))),
        "pdf" => Some((
            "pdf".to_string(),
            Some(if segment == "page" || segment == "page_image" {
                loc.unwrap_or(1.0)
            } else {
                1.0
            }),
        )),
        _ => None,
    };
    Some(SemanticRowInternal {
        path,
        weaker,
        dto: SemanticHitDto {
            kind,
            excerpt: v["excerpt"].as_str().unwrap_or_default().to_string(),
            place,
            segment,
            loc,
            loc_end,
            focus,
            size: v["size"].as_u64().unwrap_or(0),
            modified,
            matched_meaning,
            matched_words,
            open_title: "Open".to_string(),
            render_args,
            info: v["info"].clone(),
        },
    })
}

impl SearchSession {
    pub fn new(
        disk_index: DiskIndexClient,
        engine: Arc<SearchService>,
        media: Arc<MediaRegistry>,
        has_folders: bool,
        has_code: bool,
        recent_searches: Vec<String>,
        emitter: SnapshotEmitter,
        on_recents: RecentsSink,
        license_unlocked: Arc<AtomicBool>,
    ) -> Arc<Self> {
        let helper_path = disk_index.resolve_helper().map(|p| p.display().to_string());
        let index_dir = crate::disk_index::index_dir().map(|p| p.display().to_string());
        let app_full_disk_access = crate::disk_index::app_has_full_disk_access();
        Arc::new(Self {
            state: Mutex::new(SessionState {
                generation: 0,
                snapshot_revision: 0,
                query: String::new(),
                mode: SearchMode::Automatic,
                filters: DiskIndexFilters::default(),
                kind_filter: None,
                source_filter: None,
                selection: None,
                navigated: false,
                follows_top: true,
                show_weaker: false,
                surfaces: HashSet::new(),
                disk_index_lanes: HashMap::new(),
                semantic: SemanticLaneState::default(),
                encoder: "stopped".into(),
                has_folders,
                has_code,
                recent_searches: normalize_recent_searches(recent_searches),
                active_recent_slot: None,
                shrinking_query: false,
                disk_index_status: DiskIndexStatusDto {
                    app_full_disk_access,
                    helper_path,
                    index_dir,
                    ..Default::default()
                },
                active_tasks: Vec::new(),
                recent_task: None,
                status_task: None,
                canonical_cache: HashMap::new(),
            }),
            disk_index,
            engine,
            media,
            emitter,
            on_recents,
            license_unlocked,
            auto_restarted_for_fda: AtomicBool::new(false),
        })
    }

    pub fn snapshot(&self) -> SessionSnapshot {
        let mut st = self.state.lock().unwrap_or_else(|e| e.into_inner());
        self.build_snapshot_locked(&mut st)
    }

    pub fn update_folder_flags(&self, has_folders: bool, has_code: bool) {
        let snap = {
            let mut st = self.state.lock().unwrap_or_else(|e| e.into_inner());
            st.has_folders = has_folders;
            st.has_code = has_code;
            self.build_snapshot_locked(&mut st)
        };
        (self.emitter)(&snap);
    }

    pub fn set_encoder_state(&self, encoder: String) {
        let snap = {
            let mut st = self.state.lock().unwrap_or_else(|e| e.into_inner());
            if st.encoder == encoder {
                return;
            }
            st.encoder = encoder;
            self.build_snapshot_locked(&mut st)
        };
        (self.emitter)(&snap);
    }

    pub fn register_surface(self: &Arc<Self>, surface: &str) -> SessionSnapshot {
        let should_refresh_status;
        let snap = {
            let mut st = self.state.lock().unwrap_or_else(|e| e.into_inner());
            let was_empty = st.surfaces.is_empty();
            st.surfaces.insert(surface.to_string());
            should_refresh_status = was_empty;
            self.build_snapshot_locked(&mut st)
        };
        if should_refresh_status {
            self.refresh_disk_index_status();
        }
        snap
    }

    pub fn unregister_surface(&self, surface: &str) -> SessionSnapshot {
        let mut recents_to_persist = None;
        let snap = {
            let mut st = self.state.lock().unwrap_or_else(|e| e.into_inner());
            st.surfaces.remove(surface);
            if st.surfaces.is_empty() {
                for handle in st.active_tasks.drain(..) {
                    handle.abort();
                }
                if let Some(h) = st.status_task.take() {
                    h.abort();
                }
                if st.recent_task.take().is_some()
                    && !st.shrinking_query
                    && !st.query.trim().is_empty()
                {
                    recents_to_persist = self.record_recent_locked(&mut st);
                }
                for lane in st.disk_index_lanes.values_mut() {
                    lane.loading = false;
                }
                st.semantic.loading = false;
            }
            self.build_snapshot_locked(&mut st)
        };
        if let Some(recents) = recents_to_persist {
            (self.emitter)(&snap);
            (self.on_recents)(recents);
        }
        snap
    }

    pub fn set_query(self: &Arc<Self>, query: String) -> SessionSnapshot {
        let mut recents_to_persist: Option<Vec<String>> = None;
        {
            let mut st = self.state.lock().unwrap_or_else(|e| e.into_inner());
            if st.query == query {
                return self.build_snapshot_locked(&mut st);
            }
            if query.trim().is_empty() {
                if !st.query.trim().is_empty()
                    && !st.shrinking_query
                    && !self.filtered_results_locked(&mut st).is_empty()
                {
                    recents_to_persist = self.record_recent_locked(&mut st);
                }
                st.active_recent_slot = None;
                st.shrinking_query = false;
            } else {
                st.shrinking_query = is_backspace_shrink(&st.query, &query);
            }
            st.query = query;
            self.reset_search_locked(&mut st);
        }
        if let Some(recents) = recents_to_persist {
            (self.on_recents)(recents);
        }
        self.dispatch_search(false)
    }

    pub fn set_mode(self: &Arc<Self>, mode: SearchMode) -> SessionSnapshot {
        {
            let mut st = self.state.lock().unwrap_or_else(|e| e.into_inner());
            if st.mode == mode {
                return self.build_snapshot_locked(&mut st);
            }
            st.mode = mode;
            st.source_filter = None;
            self.reset_search_locked(&mut st);
        }
        self.dispatch_search(true)
    }

    pub fn set_filters(self: &Arc<Self>, filters: DiskIndexFilters) -> SessionSnapshot {
        {
            let mut st = self.state.lock().unwrap_or_else(|e| e.into_inner());
            if st.filters == filters {
                return self.build_snapshot_locked(&mut st);
            }
            st.filters = filters;
            self.reset_search_locked(&mut st);
        }
        self.dispatch_search(false)
    }

    pub fn set_kind_filter(&self, kind: Option<ResultKind>) -> SessionSnapshot {
        let snap = {
            let mut st = self.state.lock().unwrap_or_else(|e| e.into_inner());
            if st.kind_filter != kind {
                st.kind_filter = kind;
                st.follows_top = true;
                st.selection = None;
                st.navigated = false;
            }
            self.build_snapshot_locked(&mut st)
        };
        (self.emitter)(&snap);
        snap
    }

    pub fn set_source_filter(&self, source: Option<MatchSource>) -> SessionSnapshot {
        let snap = {
            let mut st = self.state.lock().unwrap_or_else(|e| e.into_inner());
            if st.source_filter != source {
                st.source_filter = source;
                st.follows_top = true;
                st.selection = None;
                st.navigated = false;
            }
            self.build_snapshot_locked(&mut st)
        };
        (self.emitter)(&snap);
        snap
    }

    pub fn select(&self, id: Option<String>, navigated: bool) -> SessionSnapshot {
        let (snap, recents_to_persist) = {
            let mut st = self.state.lock().unwrap_or_else(|e| e.into_inner());
            st.follows_top = id.is_none();
            st.selection = id.clone();
            st.navigated = navigated;
            let recents = if navigated && id.is_some() && !st.query.trim().is_empty() {
                self.record_recent_locked(&mut st)
            } else {
                None
            };
            (self.build_snapshot_locked(&mut st), recents)
        };
        (self.emitter)(&snap);
        if let Some(recents) = recents_to_persist {
            (self.on_recents)(recents);
        }
        snap
    }

    pub fn move_selection(&self, delta: i32) -> SessionSnapshot {
        let (snap, recents_to_persist) = {
            let mut st = self.state.lock().unwrap_or_else(|e| e.into_inner());
            let list = self.filtered_results_locked(&mut st);
            let mut recents = None;
            if !list.is_empty() {
                let cur = st
                    .selection
                    .as_deref()
                    .and_then(|sel| list.iter().position(|r| r.id == sel));
                let next_idx = match cur {
                    Some(idx) => (idx as isize + delta as isize).clamp(0, list.len() as isize - 1) as usize,
                    None if delta > 0 => 0,
                    None => list.len() - 1,
                };
                st.follows_top = false;
                st.navigated = true;
                st.selection = Some(list[next_idx].id.clone());
                if !st.query.trim().is_empty() {
                    recents = self.record_recent_locked(&mut st);
                }
            }
            (self.build_snapshot_locked(&mut st), recents)
        };
        (self.emitter)(&snap);
        if let Some(recents) = recents_to_persist {
            (self.on_recents)(recents);
        }
        snap
    }

    pub fn toggle_weaker(&self) -> SessionSnapshot {
        let snap = {
            let mut st = self.state.lock().unwrap_or_else(|e| e.into_inner());
            st.show_weaker = !st.show_weaker;
            self.build_snapshot_locked(&mut st)
        };
        (self.emitter)(&snap);
        snap
    }

    pub fn cancel_composition(&self) -> u64 {
        let mut st = self.state.lock().unwrap_or_else(|e| e.into_inner());
        st.generation += 1;
        if let Some(h) = st.recent_task.take() {
            h.abort();
        }
        for handle in st.active_tasks.drain(..) {
            handle.abort();
        }
        for lane in st.disk_index_lanes.values_mut() {
            lane.loading = false;
        }
        st.semantic.loading = false;
        st.generation
    }

    pub fn refresh(self: &Arc<Self>) -> SessionSnapshot {
        {
            let mut st = self.state.lock().unwrap_or_else(|e| e.into_inner());
            self.reset_search_locked(&mut st);
        }
        self.refresh_disk_index_status();
        self.dispatch_search(true)
    }

    fn record_recent_locked(&self, st: &mut SessionState) -> Option<Vec<String>> {
        if let Some(h) = st.recent_task.take() {
            h.abort();
        }
        let (updated, recorded) = upsert_recent_search(
            &st.recent_searches,
            &st.query,
            st.active_recent_slot.as_deref(),
            MAX_RECENT_SEARCHES,
        )?;
        st.active_recent_slot = Some(recorded);
        if updated != st.recent_searches {
            st.recent_searches = updated.clone();
            Some(updated)
        } else {
            None
        }
    }

    fn schedule_recent_dwell(self: &Arc<Self>, generation: u64) {
        let me = Arc::clone(self);
        let handle = tauri::async_runtime::spawn(async move {
            tokio::time::sleep(Duration::from_millis(RECENT_DWELL_MS)).await;
            let (snap, recents) = {
                let mut st = me.state.lock().unwrap_or_else(|e| e.into_inner());
                if st.generation != generation {
                    return;
                }
                st.recent_task = None;
                if st.query.trim().is_empty() {
                    return;
                }
                let Some(recents) = me.record_recent_locked(&mut st) else {
                    return;
                };
                (me.build_snapshot_locked(&mut st), recents)
            };
            (me.emitter)(&snap);
            (me.on_recents)(recents);
        });
        let mut st = self.state.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(prev) = st.recent_task.take() {
            prev.abort();
        }
        if st.generation == generation {
            st.recent_task = Some(handle);
        } else {
            handle.abort();
        }
    }

    pub fn record_recent_search(&self) -> Vec<String> {
        let mut st = self.state.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(updated) = self.record_recent_locked(&mut st) {
            let snap = self.build_snapshot_locked(&mut st);
            drop(st);
            (self.emitter)(&snap);
            (self.on_recents)(updated.clone());
            return updated;
        }
        st.recent_searches.clone()
    }

    pub fn remove_recent(&self, text: &str) -> SessionSnapshot {
        let (snap, recents) = {
            let mut st = self.state.lock().unwrap_or_else(|e| e.into_inner());
            if let Some(h) = st.recent_task.take() {
                h.abort();
            }
            st.recent_searches.retain(|q| q != text);
            if st
                .active_recent_slot
                .as_deref()
                .is_some_and(|slot| slot.to_lowercase() == text.to_lowercase())
            {
                st.active_recent_slot = None;
            }
            let recents = st.recent_searches.clone();
            (self.build_snapshot_locked(&mut st), recents)
        };
        (self.emitter)(&snap);
        (self.on_recents)(recents);
        snap
    }

    pub fn clear_recents(&self) -> SessionSnapshot {
        let snap = {
            let mut st = self.state.lock().unwrap_or_else(|e| e.into_inner());
            if let Some(h) = st.recent_task.take() {
                h.abort();
            }
            st.recent_searches.clear();
            st.active_recent_slot = None;
            self.build_snapshot_locked(&mut st)
        };
        (self.emitter)(&snap);
        (self.on_recents)(Vec::new());
        snap
    }

    pub fn resolve_result_path(&self, id: &str) -> Option<String> {
        let mut st = self.state.lock().unwrap_or_else(|e| e.into_inner());
        let results = self.filtered_results_locked(&mut st);
        results.into_iter().find(|r| r.id == id).map(|r| r.path)
    }

    pub fn record_disk_index_open(self: &Arc<Self>, path: String) {
        let client = self.disk_index.clone();
        tauri::async_runtime::spawn(async move {
            let mut req = DiskIndexRequest::new("open");
            req.path = Some(path);
            let _ = client.request(req).await;
        });
    }

    pub fn load_more(self: &Arc<Self>) {
        let lanes_to_fetch: Vec<(DiskIndexLane, usize, SearchMode, String, DiskIndexFilters)>;
        let generation;
        {
            let mut st = self.state.lock().unwrap_or_else(|e| e.into_inner());
            generation = st.generation;
            let active_lanes = Self::disk_index_lanes_for(st.mode, &st.query);
            let mut pending = Vec::new();
            for lane in active_lanes {
                if let Some(ls) = st.disk_index_lanes.get_mut(&lane) {
                    if !ls.loading {
                        if let Some(next_offset) = ls.next {
                            ls.loading = true;
                            ls.error = None;
                            pending.push((lane, next_offset, st.mode, st.query.clone(), st.filters.clone()));
                        }
                    }
                }
            }
            lanes_to_fetch = pending;
        }
        if lanes_to_fetch.is_empty() {
            return;
        }
        self.emit_current();
        for (lane, offset, mode, query, filters) in lanes_to_fetch {
            self.spawn_disk_index_lane(generation, lane, offset, mode, query, filters, true);
        }
    }

    pub fn refresh_disk_index_status(self: &Arc<Self>) {
        self.refresh_disk_index_status_inner(false);
    }

    pub fn restart_disk_index_daemon(self: &Arc<Self>) {
        self.refresh_disk_index_status_inner(true);
    }

    fn refresh_disk_index_status_inner(self: &Arc<Self>, force_restart: bool) {
        let mut st = self.state.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(h) = st.status_task.take() {
            h.abort();
        }
        st.disk_index_status.checking_status = true;
        st.disk_index_status.helper_path = self.disk_index.resolve_helper().map(|p| p.display().to_string());
        st.disk_index_status.index_dir = crate::disk_index::index_dir().map(|p| p.display().to_string());
        st.disk_index_status.app_full_disk_access = crate::disk_index::app_has_full_disk_access();
        if force_restart {
            st.disk_index_status.status_error = None;
        }
        let snap = self.build_snapshot_locked(&mut st);
        drop(st);
        (self.emitter)(&snap);

        let me = Arc::clone(self);
        let handle = tauri::async_runtime::spawn(async move {
            if force_restart {
                if let Err(err) = me.disk_index.restart_daemon().await {
                    let mut st = me.state.lock().unwrap_or_else(|e| e.into_inner());
                    st.disk_index_status.checking_status = false;
                    st.disk_index_status.app_full_disk_access = crate::disk_index::app_has_full_disk_access();
                    st.disk_index_status.status_error = Some(err.to_string());
                    drop(st);
                    me.emit_current();
                    return;
                }
            }

            loop {
                let res = me.disk_index.request(DiskIndexRequest::new("status")).await;
                let app_fda = crate::disk_index::app_has_full_disk_access();
                // Auto-heal once per session when Findex.app already holds Full Disk Access while
                // an older `findex-index serve` daemon started earlier and cached `full_disk_access=false`.
                if !force_restart
                    && matches!(&res, Ok(resp) if resp.full_disk_access == Some(false))
                    && app_fda == Some(true)
                    && !me.auto_restarted_for_fda.swap(true, std::sync::atomic::Ordering::AcqRel)
                    && me.disk_index.restart_daemon().await.is_ok()
                {
                    continue;
                }

                let (needs_poll, should_rerun) = {
                    let mut st = me.state.lock().unwrap_or_else(|e| e.into_inner());
                    st.disk_index_status.checking_status = false;
                    st.disk_index_status.app_full_disk_access = app_fda;
                    match res {
                        Ok(resp) => {
                            let was_indexing = st
                                .disk_index_status
                                .status_error
                                .as_deref()
                                .is_some_and(|e| e.starts_with("indexing:") || e.starts_with("Indexing:"));
                            let prev_fda = st.disk_index_status.full_disk_access;
                            let pending = resp.content_pending.unwrap_or(0);
                            let prev_pending = st.disk_index_lanes.values().map(|l| l.indexing).max().unwrap_or(0);
                            st.disk_index_status.entries = resp.entries;
                            st.disk_index_status.dirs = resp.dirs;
                            st.disk_index_status.index_bytes = resp.index_bytes;
                            st.disk_index_status.content_docs = resp.content_docs;
                            st.disk_index_status.content_segments = resp.content_segments;
                            st.disk_index_status.content_bytes = resp.content_bytes;
                            st.disk_index_status.content_pending = resp.content_pending;
                            st.disk_index_status.full_disk_access = resp.full_disk_access;
                            st.disk_index_status.status_error = None;
                            let finished = pending == 0 && prev_pending > 0;
                            let fda_gained = prev_fda == Some(false) && resp.full_disk_access == Some(true);
                            let lane_was_indexing = st
                                .disk_index_lanes
                                .values()
                                .any(|l| l.error.as_deref().is_some_and(|e| e.starts_with("indexing:")));
                            (pending > 0, finished || fda_gained || (was_indexing && lane_was_indexing))
                        }
                        Err(err) => {
                            let msg = err.to_string();
                            let indexing = msg.starts_with("indexing:");
                            st.disk_index_status.status_error = Some(msg);
                            (indexing, false)
                        }
                    }
                };
                me.emit_current();
                if should_rerun {
                    me.dispatch_search(true);
                }
                if !needs_poll {
                    break;
                }
                tokio::time::sleep(Duration::from_secs(3)).await;
            }
        });
        let mut st = self.state.lock().unwrap_or_else(|e| e.into_inner());
        st.status_task = Some(handle);
    }

    fn reset_search_locked(&self, st: &mut SessionState) {
        st.generation += 1;
        if let Some(h) = st.recent_task.take() {
            h.abort();
        }
        for handle in st.active_tasks.drain(..) {
            handle.abort();
        }
        st.disk_index_lanes.clear();
        st.semantic = SemanticLaneState::default();
        st.follows_top = true;
        st.selection = None;
        st.navigated = false;
        st.show_weaker = false;
    }

    fn has_active_filters(filters: &DiskIndexFilters) -> bool {
        [
            &filters.scope,
            &filters.ext,
            &filters.file_type,
            &filters.kind,
            &filters.size,
            &filters.mtime,
            &filters.git,
        ]
        .iter()
        .any(|s| !s.trim().is_empty())
    }

    fn disk_index_lanes_for(mode: SearchMode, query: &str) -> Vec<DiskIndexLane> {
        match mode {
            SearchMode::Automatic => {
                if query.trim().is_empty() {
                    vec![DiskIndexLane::Names]
                } else {
                    vec![DiskIndexLane::Names, DiskIndexLane::Content]
                }
            }
            SearchMode::Meaning => vec![],
            _ => vec![DiskIndexLane::Single],
        }
    }

    fn can_search_disk_index(mode: SearchMode, query: &str, filters: &DiskIndexFilters) -> bool {
        let trimmed = query.trim();
        match mode {
            SearchMode::Automatic => !trimmed.is_empty() || Self::has_active_filters(filters),
            SearchMode::Meaning => false,
            SearchMode::Recent => true,
            _ if mode.searches_content() => !trimmed.is_empty(),
            _ => !trimmed.is_empty() || Self::has_active_filters(filters),
        }
    }

    fn dispatch_search(self: &Arc<Self>, immediate: bool) -> SessionSnapshot {
        if !self.license_unlocked.load(Ordering::Relaxed) {
            let snap = {
                let mut st = self.state.lock().unwrap_or_else(|e| e.into_inner());
                self.build_snapshot_locked(&mut st)
            };
            (self.emitter)(&snap);
            return snap;
        }
        let (generation, mode, query, filters, do_disk_index, disk_index_lanes, semantic_q, snap);
        {
            let mut st = self.state.lock().unwrap_or_else(|e| e.into_inner());
            generation = st.generation;
            mode = st.mode;
            query = st.query.clone();
            filters = st.filters.clone();
            do_disk_index = Self::can_search_disk_index(mode, &query, &filters);
            disk_index_lanes = if do_disk_index { Self::disk_index_lanes_for(mode, &query) } else { vec![] };
            semantic_q = semantic_query(mode, &query, st.has_folders);

            for lane in &disk_index_lanes {
                st.disk_index_lanes.insert(
                    *lane,
                    DiskIndexLaneState {
                        loading: true,
                        ..Default::default()
                    },
                );
            }
            if semantic_q.is_some() {
                st.semantic.loading = true;
            }
            snap = self.build_snapshot_locked(&mut st);
        }
        (self.emitter)(&snap);

        if do_disk_index {
            for lane in disk_index_lanes {
                self.spawn_disk_index_lane(generation, lane, 0, mode, query.clone(), filters.clone(), immediate);
            }
        }
        if let Some(clean_q) = semantic_q {
            self.spawn_semantic_lane(generation, mode, clean_q);
        }
        snap
    }

    fn spawn_disk_index_lane(
        self: &Arc<Self>,
        generation: u64,
        lane: DiskIndexLane,
        offset: usize,
        mode: SearchMode,
        query: String,
        filters: DiskIndexFilters,
        immediate: bool,
    ) {
        let effective_mode = match lane {
            DiskIndexLane::Names => SearchMode::Names,
            DiskIndexLane::Content => SearchMode::Content,
            DiskIndexLane::Single => mode,
        };
        let req = build_disk_index_request(effective_mode, &query, &filters, offset);
        let me = Arc::clone(self);
        let handle = tauri::async_runtime::spawn(async move {
            if !immediate {
                tokio::time::sleep(Duration::from_millis(180)).await;
            }
            let res = me.disk_index.request(req).await;
            let mut st = me.state.lock().unwrap_or_else(|e| e.into_inner());
            if st.generation != generation {
                return;
            }
            let entry = st.disk_index_lanes.entry(lane).or_default();
            entry.loading = false;
            match res {
                Ok(resp) => {
                    let parsed = parse_disk_index_rows(&resp, effective_mode, &query);
                    entry.rows = merge_disk_index_rows(&entry.rows, parsed);
                    entry.next = resp.next.filter(|&n| n > offset);
                    entry.took_us = resp.took_us;
                    entry.partial = resp.complete == Some(false);
                    entry.indexing = resp.indexing.unwrap_or(0);
                    entry.error = None;
                    entry.unavailable = false;
                }
                Err(err) => {
                    entry.unavailable = matches!(err, crate::disk_index::DiskIndexError::Unavailable);
                    entry.error = Some(err.to_string());
                }
            }
            let snap = me.build_snapshot_locked(&mut st);
            drop(st);
            (me.emitter)(&snap);
            if !snap.searching
                && !snap.results.is_empty()
                && is_recordable_recent_query(&snap.query)
            {
                me.schedule_recent_dwell(generation);
            }
        });
        let mut st = self.state.lock().unwrap_or_else(|e| e.into_inner());
        if st.generation == generation {
            st.active_tasks.push(handle);
        } else {
            handle.abort();
        }
    }

    fn spawn_semantic_lane(
        self: &Arc<Self>,
        generation: u64,
        mode: SearchMode,
        clean_q: String,
    ) {
        let engine = Arc::clone(&self.engine);
        let me = Arc::clone(self);
        let handle = tauri::async_runtime::spawn(async move {
            let _ = engine
                .ask(json!({ "op": "embed_ahead", "q": clean_q, "code": false }))
                .await;
            tokio::time::sleep(Duration::from_millis(120)).await;
            let meaning = mode != SearchMode::Content;
            let res = engine
                .ask(json!({
                    "op": "search",
                    "q": clean_q,
                    "code": false,
                    "meaning": meaning,
                    "limit": 120,
                    "content_only": mode == SearchMode::Content,
                }))
                .await;
            let mut st = me.state.lock().unwrap_or_else(|e| e.into_inner());
            if st.generation != generation {
                return;
            }
            st.semantic.loading = false;
            match res {
                Ok(reply) => {
                    let hits = reply["hits"].as_array().cloned().unwrap_or_default();
                    let strong_count = reply["strong"].as_u64().unwrap_or(hits.len() as u64) as usize;
                    let strong_count = strong_count.min(hits.len());
                    st.semantic.strong = hits[..strong_count]
                        .iter()
                        .filter_map(|v| parse_semantic_hit(v, mode, false))
                        .collect();
                    st.semantic.weaker = hits[strong_count..]
                        .iter()
                        .filter_map(|v| parse_semantic_hit(v, mode, true))
                        .collect();
                    st.semantic.error = None;
                }
                Err(err) => {
                    // Only surface semantic failure when user specifically asked for Meaning mode;
                    // in Automatic mode, missing findex-engine/model degrades silently to DiskIndex.
                    if mode == SearchMode::Meaning {
                        st.semantic.error = Some(err);
                    }
                }
            }
            let snap = me.build_snapshot_locked(&mut st);
            drop(st);
            (me.emitter)(&snap);
            if !snap.searching
                && !snap.results.is_empty()
                && is_recordable_recent_query(&snap.query)
            {
                me.schedule_recent_dwell(generation);
            }
        });
        let mut st = self.state.lock().unwrap_or_else(|e| e.into_inner());
        if st.generation == generation {
            st.active_tasks.push(handle);
        } else {
            handle.abort();
        }
    }

    fn emit_current(&self) {
        let snap = self.snapshot();
        (self.emitter)(&snap);
    }

    fn filtered_results_locked(&self, st: &mut SessionState) -> Vec<CombinedResultDto> {
        let mut semantic_rows: Vec<&SemanticRowInternal> = st.semantic.strong.iter().collect();
        if st.show_weaker && matches!(st.mode, SearchMode::Automatic | SearchMode::Meaning) {
            semantic_rows.extend(st.semantic.weaker.iter());
        }

        // Interleave active DiskIndex lanes fairly before RRF merge (matching DiskIndexModel.updateResults).
        let lane_order = Self::disk_index_lanes_for(st.mode, &st.query);
        let max_len = lane_order
            .iter()
            .filter_map(|l| st.disk_index_lanes.get(l).map(|s| s.rows.len()))
            .max()
            .unwrap_or(0);
        let mut interleaved_disk_index = Vec::new();
        for idx in 0..max_len {
            for lane in &lane_order {
                if let Some(row) = st.disk_index_lanes.get(lane).and_then(|s| s.rows.get(idx)) {
                    interleaved_disk_index.push(row.clone());
                }
            }
        }
        let disk_index_merged = merge_disk_index_rows(&[], interleaved_disk_index);

        let mut effective_filters = st.filters.clone();
        if st.mode == SearchMode::Meaning {
            effective_filters.git.clear();
            effective_filters.hide_ignored = false;
        }
        let now_secs = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs() as f64)
            .unwrap_or(0.0);

        let merged = rrf_merge_results(
            &semantic_rows,
            &disk_index_merged,
            &effective_filters,
            now_secs,
            &mut st.canonical_cache,
            &self.media,
        );

        merged
            .into_iter()
            .filter(|row| {
                (st.kind_filter.is_none() || Some(row.kind) == st.kind_filter)
                    && (st.source_filter.is_none() || row.sources.contains(&st.source_filter.unwrap()))
            })
            .collect()
    }

    fn build_snapshot_locked(&self, st: &mut SessionState) -> SessionSnapshot {
        let results = self.filtered_results_locked(st);
        if (st.follows_top || !st.selection.as_deref().is_some_and(|s| results.iter().any(|r| r.id == s)))
            && st.selection != results.first().map(|r| r.id.clone())
        {
            st.selection = results.first().map(|r| r.id.clone());
        }
        let searching = st.semantic.loading || st.disk_index_lanes.values().any(|l| l.loading);
        let has_more = st.disk_index_lanes.values().any(|l| l.next.is_some());
        let took_us = st.disk_index_lanes.values().filter_map(|l| l.took_us).max();
        let partial = st.disk_index_lanes.values().any(|l| l.partial);
        let content_pending = st.disk_index_lanes.values().map(|l| l.indexing).max().unwrap_or(0);

        let mut errors = Vec::new();
        for lane in Self::disk_index_lanes_for(st.mode, &st.query) {
            if let Some(state) = st.disk_index_lanes.get(&lane) {
                if let Some(msg) = state.error.as_ref() {
                    // In Automatic mode with semantic folders available, gracefully degrade if the
                    // disk-index helper is absent rather than spamming an error banner.
                    if st.mode == SearchMode::Automatic && state.unavailable && st.has_folders {
                        continue;
                    }
                    if st.mode == SearchMode::Automatic {
                        let prefix = if lane == DiskIndexLane::Names { "Names: " } else { "Content: " };
                        errors.push(format!("{prefix}{msg}"));
                    } else {
                        errors.push(msg.clone());
                    }
                }
            }
        }
        if let Some(err) = &st.semantic.error {
            errors.push(err.clone());
        }

        st.snapshot_revision += 1;

        SessionSnapshot {
            generation: st.generation,
            revision: st.snapshot_revision,
            query: st.query.clone(),
            mode: st.mode,
            filters: st.filters.clone(),
            kind_filter: st.kind_filter,
            source_filter: st.source_filter,
            selection: st.selection.clone(),
            navigated: st.navigated,
            show_weaker: st.show_weaker,
            has_more,
            weaker_count: st.semantic.weaker.len(),
            searching,
            partial,
            content_pending,
            took_us,
            error: (!errors.is_empty()).then(|| errors.join("\n")),
            encoder: st.encoder.clone(),
            has_folders: st.has_folders,
            has_code: st.has_code,
            recent_searches: st.recent_searches.clone(),
            results,
            disk_index_status: st.disk_index_status.clone(),
        }
    }
}

fn semantic_query(mode: SearchMode, query: &str, has_folders: bool) -> Option<String> {
    let trimmed = query.trim();
    (mode.uses_semantic() && has_folders && !trimmed.is_empty()).then(|| trimmed.to_string())
}

pub fn is_recordable_recent_query(raw: &str) -> bool {
    let trimmed = raw.trim();
    if trimmed.is_empty()
        || trimmed.chars().count() > 120
        || trimmed.contains('\n')
        || trimmed.contains('\r')
    {
        return false;
    }
    if trimmed.is_ascii() && trimmed.chars().count() < 2 {
        return false;
    }
    trimmed.chars().any(|c| c.is_alphanumeric())
}

fn is_query_refinement(prev: &str, next: &str) -> bool {
    let p = prev.trim().to_lowercase();
    let n = next.trim().to_lowercase();
    !p.is_empty() && !n.is_empty() && (n.starts_with(&p) || p.starts_with(&n) || n.contains(&p) || p.contains(&n))
}

fn is_backspace_shrink(prev: &str, next: &str) -> bool {
    let p = prev.trim();
    let n = next.trim();
    !n.is_empty() && n.len() < p.len() && p.starts_with(n)
}

fn upsert_recent_search(
    existing: &[String],
    query: &str,
    active_slot: Option<&str>,
    max_items: usize,
) -> Option<(Vec<String>, String)> {
    let trimmed = query.trim();
    if !is_recordable_recent_query(trimmed) {
        return None;
    }
    let trimmed_lower = trimmed.to_lowercase();
    let replace_lower = active_slot
        .filter(|prev| is_query_refinement(prev, trimmed))
        .map(|prev| prev.trim().to_lowercase());
    let mut updated: Vec<String> = existing
        .iter()
        .filter(|q| {
            let ql = q.to_lowercase();
            ql != trimmed_lower && replace_lower.as_deref() != Some(ql.as_str())
        })
        .cloned()
        .collect();
    updated.insert(0, trimmed.to_string());
    updated.truncate(max_items);
    Some((updated, trimmed.to_string()))
}

pub fn normalize_recent_searches(values: Vec<String>) -> Vec<String> {
    let mut out = Vec::new();
    for raw in values {
        let trimmed = raw.trim().to_string();
        if !is_recordable_recent_query(&trimmed)
            || out.iter().any(|existing: &String| existing.to_lowercase() == trimmed.to_lowercase())
        {
            continue;
        }
        out.push(trimmed);
        if out.len() == MAX_RECENT_SEARCHES {
            break;
        }
    }
    out
}

fn build_disk_index_request(mode: SearchMode, query: &str, filters: &DiskIndexFilters, offset: usize) -> DiskIndexRequest {
    let typed = if mode.searches_content() {
        query.to_string()
    } else {
        query.trim().to_string()
    };
    let op = if mode == SearchMode::Recent {
        "recent"
    } else if mode.searches_content() {
        "grep"
    } else {
        "search"
    };
    let mut req = DiskIndexRequest::new(op);
    if mode.searches_content() {
        req.q = (!filters.git.is_empty()).then(|| format!(" git:{}", filters.git));
        req.pattern = Some(typed);
        req.mode = Some(match mode {
            SearchMode::Regex => "regex".into(),
            SearchMode::Symbols => "symbol".into(),
            _ => "literal".into(),
        });
    } else {
        let mut q = typed;
        if mode != SearchMode::Recent && !filters.git.is_empty() {
            if !q.is_empty() {
                q.push(' ');
            }
            q.push_str("git:");
            q.push_str(filters.git.trim());
        }
        req.q = Some(q);
    }
    req.offset = Some(offset);
    req.limit = (mode != SearchMode::Query).then_some(50);
    req.scope = nonempty(&filters.scope);
    req.ext = nonempty(&filters.ext);
    req.file_type = nonempty(&filters.file_type);
    req.kind = nonempty(&filters.kind);
    req.size = nonempty(&filters.size);
    req.mtime = nonempty(&filters.mtime);
    req.case_mode = Some(filters.case_mode.clone());
    req.context = Some(filters.context);
    req.per_file = Some(20);
    req.defs = Some(true);
    req.git = Some(true);
    req.ignored = (mode != SearchMode::Recent && filters.hide_ignored).then_some(false);
    if !mode.searches_content() && mode != SearchMode::Recent {
        req.boost = Some(filters.boost);
        req.near = nonempty(&filters.near);
    }
    req
}

fn nonempty(s: &str) -> Option<String> {
    let t = s.trim();
    (!t.is_empty()).then(|| t.to_string())
}

fn parse_disk_index_rows(resp: &DiskIndexResponse, mode: SearchMode, query: &str) -> Vec<DiskIndexRowInternal> {
    if let Some(files) = &resp.files {
        let has_sym_prefix = query.split_whitespace().any(|tok| {
            let l = tok.to_lowercase();
            l.starts_with("sym:") || l.starts_with("symbol:")
        });
        let source = if mode == SearchMode::Symbols || has_sym_prefix {
            MatchSource::Symbol
        } else {
            MatchSource::Content
        };
        return files
            .iter()
            .map(|f| convert_disk_index_file_match(f, source))
            .collect();
    }
    let source = if mode == SearchMode::Recent {
        MatchSource::Recent
    } else {
        MatchSource::Name
    };
    resp.hits
        .as_deref()
        .unwrap_or(&[])
        .iter()
        .map(|h| DiskIndexRowInternal {
            path: h.path.clone(),
            kind: h.kind.clone(),
            size: Some(h.size),
            modified: Some(u64::from(h.mtime)),
            git: h.git.clone(),
            matches: Vec::new(),
            sources: HashSet::from([source]),
        })
        .collect()
}

fn convert_disk_index_file_match(f: &DiskIndexFileMatches, source: MatchSource) -> DiskIndexRowInternal {
    let matches = f
        .matches
        .iter()
        .map(|m| {
            let (col_utf16, ranges_utf16) = match_ranges_utf16(m);
            MatchLineDto {
                line: m.line,
                text: m.text.clone(),
                col_utf16,
                ranges_utf16,
                is_definition: m.is_definition == Some(true),
                before: m.before.clone().unwrap_or_default(),
                after: m.after.clone().unwrap_or_default(),
            }
        })
        .collect();
    DiskIndexRowInternal {
        path: f.path.clone(),
        kind: "file".to_string(),
        size: None,
        modified: None,
        git: f.git.clone(),
        matches,
        sources: HashSet::from([source]),
    }
}

fn merge_disk_index_rows(base: &[DiskIndexRowInternal], incoming: Vec<DiskIndexRowInternal>) -> Vec<DiskIndexRowInternal> {
    let mut merged: Vec<DiskIndexRowInternal> = base.to_vec();
    let mut index_by_path: HashMap<String, usize> = merged
        .iter()
        .enumerate()
        .map(|(i, r)| (r.path.clone(), i))
        .collect();
    for row in incoming {
        if let Some(&idx) = index_by_path.get(&row.path) {
            let prev = &mut merged[idx];
            if prev.size.is_none() && row.size.is_some() {
                prev.kind = row.kind;
            }
            if prev.size.is_none() {
                prev.size = row.size;
            }
            if prev.modified.is_none() {
                prev.modified = row.modified;
            }
            if prev.git.is_none() {
                prev.git = row.git;
            }
            for m in row.matches {
                if !prev
                    .matches
                    .iter()
                    .any(|e| e.line == m.line && e.text == m.text && e.col_utf16 == m.col_utf16)
                {
                    prev.matches.push(m);
                }
            }
            prev.matches.sort_by_key(|m| (m.line, m.col_utf16));
            prev.sources.extend(row.sources);
        } else {
            index_by_path.insert(row.path.clone(), merged.len());
            merged.push(row);
        }
    }
    merged
}

struct Accumulator {
    id: String,
    path: String,
    rank: f64,
    sources: HashSet<MatchSource>,
    semantic: Option<SemanticHitDto>,
    is_weak_only: bool,
    file: Option<DiskIndexRowInternal>,
}

fn rrf_merge_results(
    semantic_rows: &[&SemanticRowInternal],
    disk_index_rows: &[DiskIndexRowInternal],
    filters: &DiskIndexFilters,
    now_secs: f64,
    cache: &mut HashMap<String, String>,
    media: &MediaRegistry,
) -> Vec<CombinedResultDto> {
    let mut combined: HashMap<String, Accumulator> = HashMap::new();

    for (index, row) in semantic_rows.iter().enumerate() {
        let key = canonical_path_key(&row.path, cache);
        let entry = combined.entry(key.clone()).or_insert_with(|| Accumulator {
            id: key.clone(),
            path: row.path.clone(),
            rank: 0.0,
            sources: HashSet::new(),
            semantic: None,
            is_weak_only: row.weaker,
            file: None,
        });
        if entry.semantic.is_none() {
            entry.semantic = Some(row.dto.clone());
            // Exact keyword matches inside document/PDF/OCR content outrank coincidental
            // name-only fuzzy hits, while dual-engine hits still take top priority.
            let weight = if !row.weaker && row.dto.matched_words && row.dto.segment != "name" {
                1.15
            } else {
                1.0
            };
            entry.rank += weight / (60.0 + (index + 1) as f64);
            entry.is_weak_only = row.weaker;
        }
        if row.dto.matched_meaning {
            entry.sources.insert(MatchSource::Meaning);
        } else if row.dto.segment == "name" {
            entry.sources.insert(MatchSource::Name);
        } else if row.dto.matched_words {
            entry.sources.insert(MatchSource::Content);
        }
    }

    for (index, row) in disk_index_rows.iter().enumerate() {
        let key = canonical_path_key(&row.path, cache);
        let entry = combined.entry(key.clone()).or_insert_with(|| Accumulator {
            id: key.clone(),
            path: row.path.clone(),
            rank: 0.0,
            sources: HashSet::new(),
            semantic: None,
            is_weak_only: false,
            file: None,
        });
        entry.is_weak_only = false;
        if entry.file.is_none() {
            entry.file = Some(row.clone());
            let name_only = row.sources.len() == 1 && row.sources.contains(&MatchSource::Name);
            let weight = if name_only && is_cache_noise_path(&key) {
                0.5
            } else {
                1.0
            };
            entry.rank += weight / (60.0 + (index + 1) as f64);
        }
        entry.sources.extend(row.sources.iter().copied());
    }

    let mut items: Vec<(f64, CombinedResultDto)> = combined
        .into_values()
        .filter(|acc| {
            if acc.file.is_some() {
                return true;
            }
            semantic_accepts_filters(&acc.path, &acc.id, acc.semantic.as_ref(), filters, now_secs)
        })
        .map(|acc| {
            let p = Path::new(&acc.path);
            let name = p
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or(&acc.path)
                .to_string();
            let folder = tilde_path(p.parent().map(|d| d.to_string_lossy().to_string()).unwrap_or_default());
            let kind = classify_kind(p, acc.semantic.as_ref(), acc.file.as_ref());
            let mut sources: Vec<MatchSource> = acc.sources.into_iter().collect();
            sources.sort();
            let media_token = media.mint(p);
            let file_dto = acc.file.map(|f| DiskIndexHitDto {
                kind: f.kind,
                size: f.size,
                modified: f.modified,
                git: f.git,
                matches: f.matches,
            });
            (
                acc.rank,
                CombinedResultDto {
                    id: acc.id,
                    path: acc.path,
                    name,
                    folder,
                    kind,
                    sources,
                    media_token,
                    is_weak_only: acc.is_weak_only,
                    semantic: acc.semantic,
                    file: file_dto,
                },
            )
        })
        .collect();

    items.sort_by(|(ra, a), (rb, b)| {
        let evidence_tier = |dto: &CombinedResultDto| -> u8 {
            if dto.sources.contains(&MatchSource::Content) || dto.sources.contains(&MatchSource::Meaning) {
                0
            } else {
                1
            }
        };
        rb.partial_cmp(ra)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| evidence_tier(a).cmp(&evidence_tier(b)))
            .then_with(|| a.id.cmp(&b.id))
    });
    items.into_iter().map(|(_, dto)| dto).collect()
}

fn is_cache_noise_path(canonical_key: &str) -> bool {
    let lower = canonical_key.to_ascii_lowercase();
    [
        "/appdata/local/pnpm/",
        "/appdata/local/npm-cache/",
        "/appdata/local/temp/",
        "/appdata/local/packages/",
        "/.pnpm-store/",
        "/node_modules/",
    ]
    .iter()
    .any(|needle| lower.contains(needle))
}

/// Strips Windows extended-length verbatim prefixes (`\\?\`, `\\?\UNC\`) so paths from
/// `std::fs::canonicalize`, `findex-engine` (`C:/...`), and `findex-index` (`C:\...`) normalize identically.
pub fn strip_windows_verbatim_prefix(raw: &str) -> String {
    if let Some(rest) = raw.strip_prefix(r"\\?\UNC\").or_else(|| raw.strip_prefix(r"\\?\unc\")) {
        format!(r"\\{rest}")
    } else if let Some(rest) = raw.strip_prefix(r"\\?\") {
        rest.to_string()
    } else {
        raw.to_string()
    }
}

fn normalize_sep_for_key(raw: &str) -> String {
    let stripped = strip_windows_verbatim_prefix(raw);
    if cfg!(windows) || is_windows_like_path(&stripped) {
        stripped.replace('\\', "/")
    } else {
        stripped
    }
}

fn is_windows_like_path(s: &str) -> bool {
    let b = s.as_bytes();
    (b.len() >= 2 && b[0].is_ascii_alphabetic() && b[1] == b':') || s.starts_with(r"\\")
}

pub fn canonical_path_key(raw: &str, cache: &mut HashMap<String, String>) -> String {
    if let Some(cached) = cache.get(raw) {
        return cached.clone();
    }
    let resolved = std::fs::canonicalize(raw)
        .map(|p| p.to_string_lossy().to_string())
        .unwrap_or_else(|_| clean_lexical_path(raw));
    let normalized = normalize_sep_for_key(&resolved);
    let key = if cfg!(any(target_os = "macos", windows)) || is_windows_like_path(&normalized) {
        normalized.to_lowercase()
    } else {
        normalized
    };
    if cache.len() < 4096 {
        cache.insert(raw.to_string(), key.clone());
    }
    key
}

fn clean_lexical_path(raw: &str) -> String {
    let stripped = strip_windows_verbatim_prefix(raw);
    let mut out = PathBuf::new();
    for comp in Path::new(&stripped).components() {
        match comp {
            Component::CurDir => {}
            Component::ParentDir => {
                out.pop();
            }
            c => out.push(c.as_os_str()),
        }
    }
    out.to_string_lossy().to_string()
}

pub fn tilde_path(path: String) -> String {
    let home = std::env::var_os("HOME")
        .or_else(|| std::env::var_os("USERPROFILE"))
        .filter(|v| !v.is_empty())
        .map(|v| v.to_string_lossy().into_owned());
    tilde_path_with_home(path, home.as_deref(), cfg!(windows))
}

fn tilde_path_with_home(path: String, home: Option<&str>, case_insensitive: bool) -> String {
    if let Some(home_str) = home {
        let norm_home = home_str.replace('\\', "/");
        let trimmed = norm_home.trim_end_matches('/');
        let norm_path = path.replace('\\', "/");
        let eq = if case_insensitive {
            norm_path.eq_ignore_ascii_case(trimmed)
        } else {
            norm_path == trimmed
        };
        if eq {
            return "~".to_string();
        }
        let prefix = format!("{trimmed}/");
        // Byte-index slicing would panic when the cut lands inside a multi-byte character (e.g. a CJK
        // folder name right after the home prefix length), so compare with char-boundary-safe `get`.
        let head = norm_path.get(..prefix.len());
        let matches_home = norm_path.len() > prefix.len()
            && head.is_some_and(|head| {
                if case_insensitive {
                    head.eq_ignore_ascii_case(&prefix)
                } else {
                    head == prefix
                }
            });
        if matches_home {
            if let Some(rest) = norm_path.get(prefix.len()..) {
                return format!("~/{rest}");
            }
        }
    }
    path
}

fn expand_tilde(raw: &str) -> PathBuf {
    if raw == "~" || raw.starts_with("~/") || raw.starts_with("~\\") {
        if let Some(home) = std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE")).filter(|v| !v.is_empty()) {
            let rest = raw.trim_start_matches('~').trim_start_matches(['/', '\\']);
            return PathBuf::from(home).join(rest);
        }
    }
    PathBuf::from(raw)
}

fn semantic_accepts_filters(
    raw_path: &str,
    canonical_id: &str,
    semantic: Option<&SemanticHitDto>,
    filters: &DiskIndexFilters,
    now_secs: f64,
) -> bool {
    let Some(sem) = semantic else { return false };
    let scope = filters.scope.trim();
    if !scope.is_empty() {
        let root_pb = expand_tilde(scope);
        let root_str = root_pb.to_string_lossy().to_string();
        let root_clean = clean_lexical_path(&root_str);
        let root_resolved = std::fs::canonicalize(&root_pb)
            .map(|p| p.to_string_lossy().to_string())
            .unwrap_or_else(|_| root_clean.clone());
        let check_prefix = |target: &str, prefix: &str| {
            let np = normalize_sep_for_key(prefix);
            let nt = normalize_sep_for_key(target);
            let p = if cfg!(any(target_os = "macos", windows)) || is_windows_like_path(&np) {
                np.to_lowercase()
            } else {
                np
            };
            let t = if cfg!(any(target_os = "macos", windows)) || is_windows_like_path(&nt) {
                nt.to_lowercase()
            } else {
                nt
            };
            p == "/" || t == p || t.starts_with(&format!("{}/", p.trim_end_matches('/')))
        };
        if !check_prefix(raw_path, &root_clean) && !check_prefix(canonical_id, &root_resolved) {
            return false;
        }
    }
    if !filters.git.trim().is_empty() || filters.hide_ignored {
        return false;
    }
    let kind_filter = filters.kind.trim().to_lowercase();
    if !kind_filter.is_empty() && kind_filter != "file" && kind_filter != "f" {
        return false;
    }

    let mut allowed: HashSet<String> = filters
        .ext
        .trim()
        .to_lowercase()
        .split(',')
        .map(|s| s.trim().trim_start_matches('.').to_string())
        .filter(|s| !s.is_empty())
        .collect();
    for typ in filters.file_type.split(',').map(str::trim).filter(|s| !s.is_empty()) {
        let Some(exts) = extension_group(&typ.to_lowercase()) else {
            return false;
        };
        for &e in exts {
            allowed.insert(e.to_string());
        }
    }
    if !allowed.is_empty() {
        let ext = Path::new(raw_path)
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or_default()
            .to_lowercase();
        if !allowed.contains(&ext) {
            return false;
        }
    }
    if !in_range(sem.size as f64, &filters.size, SIZE_UNITS) {
        return false;
    }
    if !filters.mtime.trim().is_empty() {
        let age = now_secs.floor() - (sem.modified as f64);
        if age < 0.0 || !in_range(age, &filters.mtime, AGE_UNITS) {
            return false;
        }
    }
    true
}

const SIZE_UNITS: &[(&str, f64)] = &[
    ("", 1.0),
    ("b", 1.0),
    ("k", 1e3),
    ("kb", 1e3),
    ("m", 1e6),
    ("mb", 1e6),
    ("g", 1e9),
    ("gb", 1e9),
    ("t", 1e12),
    ("tb", 1e12),
];

const AGE_UNITS: &[(&str, f64)] = &[
    ("s", 1.0),
    ("m", 60.0),
    ("min", 60.0),
    ("h", 3600.0),
    ("", 86400.0),
    ("d", 86400.0),
    ("w", 604800.0),
    ("mo", 2592000.0),
    ("y", 31536000.0),
];

fn in_range(value: f64, expr: &str, units: &[(&str, f64)]) -> bool {
    let text = expr.trim().to_lowercase();
    if text.is_empty() {
        return true;
    }
    let parse_num = |s: &str| -> Option<f64> {
        let idx = s
            .find(|c: char| !(c.is_ascii_digit() || c == '.'))
            .unwrap_or(s.len());
        let (digits, unit_str) = s.split_at(idx);
        let n: f64 = digits.parse().ok()?;
        if !n.is_finite() || n < 0.0 {
            return None;
        }
        let mult = units.iter().find(|&&(u, _)| u == unit_str)?.1;
        Some((n * mult).floor())
    };
    for prefix in [">=", "<=", ">", "<"] {
        if let Some(rest) = text.strip_prefix(prefix) {
            let Some(boundary) = parse_num(rest) else {
                return false;
            };
            return if prefix.starts_with('>') {
                value >= boundary
            } else {
                value <= boundary
            };
        }
    }
    if let Some((a, b)) = text.split_once("..") {
        if let (Some(lo), Some(hi)) = (parse_num(a), parse_num(b)) {
            return value >= lo && value <= hi;
        }
    }
    parse_num(&text).is_some_and(|n| value == n)
}

fn classify_kind(path: &Path, semantic: Option<&SemanticHitDto>, file: Option<&DiskIndexRowInternal>) -> ResultKind {
    if let Some(sem) = semantic {
        return match sem.kind.as_str() {
            "screenshot" => ResultKind::Screenshots,
            "image" => ResultKind::Images,
            "pdf" | "doc" => ResultKind::Documents,
            "video" => ResultKind::Video,
            "audio" => ResultKind::Audio,
            "code" => ResultKind::Code,
            _ => ResultKind::Other,
        };
    }
    if file.is_some_and(|f| f.kind == "dir") {
        return ResultKind::Folders;
    }
    let name_lower = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or_default()
        .to_lowercase();
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or_default()
        .to_lowercase();
    if EXT_CODE.contains(&ext.as_str())
        || ["makefile", "dockerfile", "gemfile", "rakefile", "justfile"].contains(&name_lower.as_str())
    {
        return ResultKind::Code;
    }
    if EXT_IMAGE.contains(&ext.as_str()) {
        let parent_screenshots = path
            .parent()
            .and_then(|p| p.file_name())
            .and_then(|n| n.to_str())
            .is_some_and(|n| n.eq_ignore_ascii_case("screenshots"));
        let prefix_match = ["screenshot", "screen shot", "cleanshot", "scr-", "截屏", "截图", "螢幕截圖"]
            .iter()
            .any(|p| name_lower.starts_with(p));
        return if prefix_match || parent_screenshots {
            ResultKind::Screenshots
        } else {
            ResultKind::Images
        };
    }
    if EXT_VIDEO.contains(&ext.as_str()) {
        return ResultKind::Video;
    }
    if EXT_AUDIO.contains(&ext.as_str()) {
        return ResultKind::Audio;
    }
    if EXT_DOC.contains(&ext.as_str()) {
        return ResultKind::Documents;
    }
    ResultKind::Other
}

fn extension_group(group: &str) -> Option<&'static [&'static str]> {
    match group {
        "image" => Some(EXT_IMAGE),
        "video" => Some(EXT_VIDEO),
        "audio" => Some(EXT_AUDIO),
        "doc" => Some(EXT_DOC),
        "code" => Some(EXT_CODE),
        "archive" => Some(EXT_ARCHIVE),
        "font" => Some(EXT_FONT),
        _ => None,
    }
}

const EXT_IMAGE: &[&str] = &[
    "png", "jpg", "jpeg", "gif", "heic", "heif", "webp", "tiff", "tif", "bmp", "svg", "raw", "cr2", "cr3",
    "nef", "arw", "dng", "psd", "ico", "icns", "avif", "jxl",
];
const EXT_VIDEO: &[&str] = &[
    "mp4", "mov", "m4v", "mkv", "avi", "webm", "wmv", "flv", "mpg", "mpeg", "3gp", "hevc",
];
const EXT_AUDIO: &[&str] = &[
    "mp3", "m4a", "aac", "wav", "flac", "aiff", "aif", "ogg", "opus", "alac", "caf", "mid", "midi", "m4r",
];
const EXT_DOC: &[&str] = &[
    "pdf", "doc", "docx", "pages", "txt", "md", "rtf", "odt", "key", "ppt", "pptx", "numbers", "xls",
    "xlsx", "csv", "epub", "tex", "typ", "html",
];
const EXT_CODE: &[&str] = &[
    "rs", "c", "h", "cc", "cpp", "hpp", "m", "mm", "swift", "go", "py", "js", "mjs", "cjs", "ts", "tsx",
    "jsx", "java", "kt", "rb", "php", "cs", "sh", "zsh", "bash", "fish", "lua", "sql", "html", "css",
    "scss", "json", "yaml", "yml", "toml", "xml", "vue", "svelte", "zig", "nim", "hs", "ml", "ex", "exs",
    "erl", "clj", "dart", "r", "jl", "metal", "glsl", "wgsl", "proto", "graphql", "nix",
];
const EXT_ARCHIVE: &[&str] = &["zip", "tar", "gz", "tgz", "bz2", "xz", "7z", "rar", "dmg", "pkg", "iso", "zst", "lz4", "xip"];
const EXT_FONT: &[&str] = &["ttf", "otf", "woff", "woff2", "ttc", "dfont"];

fn format_place(segment: &str, loc: Option<f64>, loc_end: Option<f64>, kind: &str) -> Option<String> {
    let val = loc?;
    match segment {
        "page" | "page_image" => Some(format!("p. {}", val.trunc() as i64)),
        "frame" => Some(format_clock(val)),
        "audio" => Some(if kind == "video" {
            format!("♪ {}", format_clock(val))
        } else {
            format_clock(val)
        }),
        "lines" => {
            let first = val.trunc() as i64;
            let last = loc_end.unwrap_or(val).trunc() as i64;
            Some(if first == last {
                format!("L{first}")
            } else {
                format!("L{first}–{last}")
            })
        }
        "cells" => {
            let first = val.trunc() as i64;
            let last = loc_end.unwrap_or(val).trunc() as i64;
            Some(if first == last {
                format!("cell {first}")
            } else {
                format!("cells {first}–{last}")
            })
        }
        _ => None,
    }
}

fn format_clock(seconds: f64) -> String {
    let total = seconds.max(0.0).trunc() as u64;
    if total >= 3600 {
        format!("{}:{:02}:{:02}", total / 3600, (total / 60) % 60, total % 60)
    } else {
        format!("{}:{:02}", total / 60, total % 60)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tilde_path_never_panics_on_multibyte_paths() {
        let home = "C:/Users/ocean";
        // The 15-byte home prefix "C:/Users/ocean/" would cut inside 自 (3 bytes) here.
        let cjk_outside = "C:/自动化测试/报告.docx".to_string();
        assert_eq!(tilde_path_with_home(cjk_outside.clone(), Some(home), true), cjk_outside);
        let cjk_cut = "D:/工作/自动化脚本.txt".to_string();
        assert_eq!(tilde_path_with_home(cjk_cut.clone(), Some(home), true), cjk_cut);
        assert_eq!(
            tilde_path_with_home(r"C:\Users\Ocean\桌面\自动化.pdf".to_string(), Some(home), true),
            "~/桌面/自动化.pdf"
        );
        assert_eq!(tilde_path_with_home("C:/Users/ocean".to_string(), Some(home), true), "~");
        assert_eq!(
            tilde_path_with_home("/home/张三/文档/a.md".to_string(), Some("/home/张三"), false),
            "~/文档/a.md"
        );
        assert_eq!(
            tilde_path_with_home("/home/张/a.md".to_string(), Some("/home/张三"), false),
            "/home/张/a.md"
        );
        for len in 0..40 {
            let probe: String = "自a动化/测试".chars().cycle().take(len).collect();
            let _ = tilde_path_with_home(format!("C:/{probe}"), Some(home), true);
        }
    }

    fn sem_row(path: &str, kind: &str, size: u64, modified: u64) -> SemanticRowInternal {
        SemanticRowInternal {
            path: path.into(),
            weaker: false,
            dto: SemanticHitDto {
                kind: kind.into(),
                excerpt: String::new(),
                place: None,
                segment: "image".into(),
                loc: None,
                loc_end: None,
                focus: None,
                size,
                modified,
                matched_meaning: true,
                matched_words: false,
                open_title: "Open".into(),
                render_args: None,
                info: Value::Null,
            },
        }
    }

    #[test]
    fn rrf_merges_and_dedups_evidence_badges() {
        let s1 = sem_row("/tmp/a.png", "screenshot", 1000, 100);
        let s2 = sem_row("/tmp/b.pdf", "pdf", 2000, 100);
        let f_rows = vec![DiskIndexRowInternal {
            path: "/tmp/b.pdf".into(),
            kind: "file".into(),
            size: Some(2000),
            modified: Some(100),
            git: Some("modified".into()),
            matches: vec![],
            sources: HashSet::from([MatchSource::Name, MatchSource::Content]),
        }];
        let media = MediaRegistry::new();
        let mut cache = HashMap::new();
        let merged = rrf_merge_results(
            &[&s1, &s2],
            &f_rows,
            &DiskIndexFilters::default(),
            200.0,
            &mut cache,
            &media,
        );
        assert_eq!(merged.len(), 2);
        // `/tmp/b.pdf` appears in both engines so its summed RRF rank wins first place.
        assert_eq!(merged[0].name, "b.pdf");
        assert_eq!(merged[0].sources, vec![MatchSource::Meaning, MatchSource::Name, MatchSource::Content]);
        assert_eq!(merged[1].name, "a.png");
        assert_eq!(merged[1].kind, ResultKind::Screenshots);
    }

    #[test]
    fn filters_semantic_only_results_by_size_and_git() {
        let s1 = sem_row("/Users/me/Docs/a.png", "image", 6_000_000, 1000);
        let media = MediaRegistry::new();
        let mut cache = HashMap::new();

        let mut f = DiskIndexFilters::default();
        f.size = ">5mb".into();
        let kept = rrf_merge_results(&[&s1], &[], &f, 2000.0, &mut cache, &media);
        assert_eq!(kept.len(), 1);

        f.size = "<1mb".into();
        let dropped = rrf_merge_results(&[&s1], &[], &f, 2000.0, &mut cache, &media);
        assert!(dropped.is_empty());

        f = DiskIndexFilters::default();
        f.git = "modified".into();
        assert!(rrf_merge_results(&[&s1], &[], &f, 2000.0, &mut cache, &media).is_empty());
    }

    #[test]
    fn classifies_screenshots_and_code() {
        assert_eq!(
            classify_kind(Path::new("/Users/me/Desktop/截屏 2026.png"), None, None),
            ResultKind::Screenshots
        );
        assert_eq!(
            classify_kind(Path::new("/Users/me/Desktop/photo.png"), None, None),
            ResultKind::Images
        );
        assert_eq!(
            classify_kind(Path::new("/Users/me/app/Makefile"), None, None),
            ResultKind::Code
        );
    }

    #[test]
    fn parse_semantic_hit_handles_float_z_and_fractional_modified() {
        let meaning_hit = json!({
            "path": "/tmp/kids.png",
            "kind": "image",
            "segment": "image",
            "z": 2.74,
            "size": 112640,
            "modified": 1757299200.75
        });
        let row = parse_semantic_hit(&meaning_hit, SearchMode::Meaning, false).unwrap();
        assert!(row.dto.matched_meaning);
        assert!(!row.dto.matched_words);
        assert_eq!(row.dto.modified, 1757299200);

        let word_hit = json!({
            "path": "/tmp/notes.md",
            "kind": "doc",
            "segment": "text",
            "z": 1.45,
            "keyword_rank": 1,
            "size": 2048,
            "modified": 1757299200
        });
        assert!(parse_semantic_hit(&word_hit, SearchMode::Meaning, false).is_none());
        let word_row = parse_semantic_hit(&word_hit, SearchMode::Automatic, false).unwrap();
        assert!(!word_row.dto.matched_meaning);
        assert!(word_row.dto.matched_words);

        let media = MediaRegistry::new();
        let mut cache = HashMap::new();
        let merged = rrf_merge_results(
            &[&row, &word_row],
            &[],
            &DiskIndexFilters::default(),
            1757299300.0,
            &mut cache,
            &media,
        );
        let kids = merged.iter().find(|r| r.name == "kids.png").unwrap();
        assert_eq!(kids.sources, vec![MatchSource::Meaning]);
        let notes = merged.iter().find(|r| r.name == "notes.md").unwrap();
        assert_eq!(notes.sources, vec![MatchSource::Content]);
    }

    #[test]
    fn semantic_query_uses_main_index_only() {
        // Empty/whitespace never dispatches semantic search.
        assert_eq!(semantic_query(SearchMode::Automatic, "   ", true), None);
        // Without semantic folders configured, semantic search stays off.
        assert_eq!(semantic_query(SearchMode::Automatic, "sunset beach", false), None);
        assert_eq!(semantic_query(SearchMode::Meaning, "sunset beach", false), None);
        // Exact DiskIndex-only modes never dispatch semantic search.
        assert_eq!(semantic_query(SearchMode::Names, "sunset beach", true), None);
        assert_eq!(semantic_query(SearchMode::Regex, "sunset beach", true), None);
        // Automatic, Meaning, and Content modes query the main semantic index with trimmed query.
        assert_eq!(
            semantic_query(SearchMode::Automatic, "  sunset beach  ", true),
            Some("sunset beach".into())
        );
        assert_eq!(
            semantic_query(SearchMode::Meaning, "retry with backoff", true),
            Some("retry with backoff".into())
        );
        assert_eq!(
            semantic_query(SearchMode::Content, "retry with backoff", true),
            Some("retry with backoff".into())
        );
    }

    #[test]
    fn classifies_java_code_files_for_code_tab_filter() {
        assert_eq!(
            classify_kind(
                Path::new("/Users/me/app/AhhxQympApplication.java"),
                None,
                None,
            ),
            ResultKind::Code
        );
    }

    #[test]
    fn automatic_mode_allows_filter_only_names_search() {
        let default_filters = DiskIndexFilters::default();
        assert!(!SearchSession::can_search_disk_index(SearchMode::Automatic, "", &default_filters));

        let mtime_filters = DiskIndexFilters {
            mtime: "<7d".into(),
            ..Default::default()
        };
        assert!(SearchSession::can_search_disk_index(SearchMode::Automatic, "", &mtime_filters));
        assert_eq!(SearchSession::disk_index_lanes_for(SearchMode::Automatic, ""), vec![DiskIndexLane::Names]);
        assert_eq!(
            SearchSession::disk_index_lanes_for(SearchMode::Automatic, "hello"),
            vec![DiskIndexLane::Names, DiskIndexLane::Content]
        );

        assert!(!SearchSession::can_search_disk_index(SearchMode::Content, "", &mtime_filters));
        assert!(!SearchSession::can_search_disk_index(SearchMode::Regex, "", &mtime_filters));
        assert!(!SearchSession::can_search_disk_index(SearchMode::Symbols, "", &mtime_filters));

        for f in [
            DiskIndexFilters { scope: "/tmp".into(), ..Default::default() },
            DiskIndexFilters { ext: "rs".into(), ..Default::default() },
            DiskIndexFilters { file_type: "image".into(), ..Default::default() },
            DiskIndexFilters { kind: "file".into(), ..Default::default() },
            DiskIndexFilters { size: ">1mb".into(), ..Default::default() },
            DiskIndexFilters { git: "modified".into(), ..Default::default() },
        ] {
            assert!(SearchSession::can_search_disk_index(SearchMode::Automatic, "   ", &f));
        }
    }

    #[test]
    fn recent_query_hygiene_filters_noise_and_keeps_real_queries() {
        for bad in ["", "   ", "a", "...", "line1\nline2", &"x".repeat(121)] {
            assert!(!is_recordable_recent_query(bad), "expected reject for {bad:?}");
        }
        for good in ["Arm", "发票", "（企业名片）启动成功", "findex-promo-4k.mp4"] {
            assert!(is_recordable_recent_query(good), "expected accept for {good:?}");
        }
    }

    #[test]
    fn upsert_recent_replaces_in_session_refinement_without_clobbering_unrelated_queries() {
        let base = vec!["北京".to_string(), "发票".to_string()];

        let (step1, slot1) = upsert_recent_search(&base, "企业名片", None, MAX_RECENT_SEARCHES).unwrap();
        assert_eq!(step1, vec!["企业名片", "北京", "发票"]);
        assert_eq!(slot1, "企业名片");

        let (step2, slot2) =
            upsert_recent_search(&step1, "（企业名片）启动成功", Some(&slot1), MAX_RECENT_SEARCHES).unwrap();
        assert_eq!(step2, vec!["（企业名片）启动成功", "北京", "发票"]);
        assert_eq!(slot2, "（企业名片）启动成功");

        let (step3, _) =
            upsert_recent_search(&step2, "nginx.conf", Some(&slot2), MAX_RECENT_SEARCHES).unwrap();
        assert_eq!(step3, vec!["nginx.conf", "（企业名片）启动成功", "北京", "发票"]);

        let (step4, _) = upsert_recent_search(&step3, "发票", None, MAX_RECENT_SEARCHES).unwrap();
        assert_eq!(step4, vec!["发票", "nginx.conf", "（企业名片）启动成功", "北京"]);

        let many: Vec<String> = (1..=10).map(|i| format!("item-{i}")).collect();
        let (capped, _) = upsert_recent_search(&many, "newest", None, MAX_RECENT_SEARCHES).unwrap();
        assert_eq!(capped.len(), MAX_RECENT_SEARCHES);
        assert_eq!(capped[0], "newest");
    }

    #[test]
    fn backspace_shrink_detection_prevents_partial_clear_pollution() {
        assert!(is_backspace_shrink("测试", "测"));
        assert!(!is_backspace_shrink("测试", "测试1"));
        assert!(!is_backspace_shrink("测试", ""));
    }

    #[test]
    fn canonical_path_key_dedups_windows_verbatim_and_mixed_slashes() {
        let mut cache = HashMap::new();
        let a = canonical_path_key(r"\\?\C:\Users\Alice\docs\Report.pdf", &mut cache);
        let b = canonical_path_key("C:/Users/Alice/docs/Report.pdf", &mut cache);
        let c = canonical_path_key(r"c:\users\alice\docs\report.pdf", &mut cache);
        assert_eq!(a, b);
        assert_eq!(b, c);
        assert_eq!(strip_windows_verbatim_prefix(r"\\?\UNC\server\share\a.txt"), r"\\server\share\a.txt");
    }

    #[test]
    fn rrf_ranks_exact_pdf_content_above_pnpm_cache_filename_noise() {
        let pdf1 = SemanticRowInternal {
            path: "C:/Users/ocean/Desktop/高振悦 商业险.pdf".into(),
            weaker: false,
            dto: SemanticHitDto {
                kind: "pdf".into(),
                excerpt: "证件号码: «321081199805220022»".into(),
                place: Some("p. 1".into()),
                segment: "page".into(),
                loc: Some(1.0),
                loc_end: None,
                focus: None,
                size: 120_000,
                modified: 1757299200,
                matched_meaning: false,
                matched_words: true,
                open_title: "Open".into(),
                render_args: None,
                info: Value::Null,
            },
        };
        let pdf2 = SemanticRowInternal {
            path: "C:/Users/ocean/Desktop/高振悦 交强险.pdf".into(),
            weaker: false,
            dto: SemanticHitDto {
                kind: "pdf".into(),
                excerpt: "身份证:«321081199805220022»".into(),
                place: Some("p. 1".into()),
                segment: "page".into(),
                loc: Some(1.0),
                loc_end: None,
                focus: None,
                size: 110_000,
                modified: 1757299200,
                matched_meaning: false,
                matched_words: true,
                open_title: "Open".into(),
                render_args: None,
                info: Value::Null,
            },
        };
        let f_rows = vec![DiskIndexRowInternal {
            path: "C:/Users/ocean/AppData/Local/pnpm/store/v3/files/69/4491da529235d4aa222bab100a1eb81190".into(),
            kind: "file".into(),
            size: Some(1780),
            modified: Some(1732233600),
            git: None,
            matches: vec![],
            sources: HashSet::from([MatchSource::Name]),
        }];
        let media = MediaRegistry::new();
        let mut cache = HashMap::new();
        let merged = rrf_merge_results(
            &[&pdf1, &pdf2],
            &f_rows,
            &DiskIndexFilters::default(),
            1757299300.0,
            &mut cache,
            &media,
        );
        assert_eq!(merged.len(), 3);
        assert_eq!(merged[0].name, "高振悦 商业险.pdf");
        assert_eq!(merged[1].name, "高振悦 交强险.pdf");
        assert!(merged[2].path.contains("pnpm"));
    }
}
