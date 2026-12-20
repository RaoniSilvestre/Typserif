use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};

const WHOLE_DOCUMENT_PAGES: usize = 40;
const PAGES_AROUND_VIEW: usize = 10;
const PAGES_BEFORE_FIRST_VIEW: usize = 3;
const MOST_VISIBLE_PAGES: usize = 200;
pub const PAGES_PER_BATCH: usize = 20;

#[derive(Default)]
pub struct View {
    visible: Vec<usize>,
    whole: bool,
}

impl View {
    pub fn look_at(&mut self, page_numbers: &[usize]) {
        self.visible = page_numbers.iter().filter_map(|number| number.checked_sub(1)).take(MOST_VISIBLE_PAGES).collect();
    }

    pub fn want_whole(&mut self, whole: bool) {
        self.whole = whole;
    }

    pub fn visible(&self, page_count: usize) -> Vec<usize> {
        let in_document: Vec<usize> = self.visible.iter().copied().filter(|&index| index < page_count).collect();
        if in_document.is_empty() { (0..page_count.min(PAGES_BEFORE_FIRST_VIEW)).collect() } else { in_document }
    }

    pub fn wanted(&self, page_count: usize, needs_whole: bool) -> Vec<usize> {
        let visible = self.visible(page_count);
        let first = visible.iter().copied().min().unwrap_or(0);
        let last = visible.iter().copied().max().unwrap_or(0);
        let range = if self.whole || needs_whole || page_count <= WHOLE_DOCUMENT_PAGES {
            0..page_count
        } else {
            first.saturating_sub(PAGES_AROUND_VIEW)..(last + PAGES_AROUND_VIEW + 1).min(page_count)
        };
        let mut wanted: Vec<usize> = range.collect();
        wanted.sort_by_key(|&index| first.saturating_sub(index).max(index.saturating_sub(last)));
        wanted
    }
}

#[derive(Default)]
pub struct WatchedPages {
    by_viewer: Mutex<HashMap<u64, Vec<usize>>>,
}

static NEXT_WATCHER: AtomicU64 = AtomicU64::new(0);

pub struct Watcher {
    id: u64,
    pages: Arc<WatchedPages>,
}

impl WatchedPages {
    fn lock(&self) -> MutexGuard<'_, HashMap<u64, Vec<usize>>> {
        self.by_viewer.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    pub fn indexes(&self) -> Vec<usize> {
        let mut indexes: Vec<usize> = self.lock().values().flatten().copied().collect();
        if indexes.is_empty() {
            indexes.extend(1..PAGES_BEFORE_FIRST_VIEW);
        }
        indexes.push(0);
        indexes.sort_unstable();
        indexes.dedup();
        indexes
    }
}

impl Watcher {
    pub fn new(pages: Arc<WatchedPages>) -> Self {
        Self { id: NEXT_WATCHER.fetch_add(1, Ordering::Relaxed), pages }
    }

    pub fn watch(&self, indexes: Vec<usize>) {
        self.pages.lock().insert(self.id, indexes);
    }
}

impl Drop for Watcher {
    fn drop(&mut self) {
        self.pages.lock().remove(&self.id);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn small_documents_are_wanted_whole_and_large_ones_only_near_the_view() {
        let mut view = View::default();
        view.look_at(&[21, 22]);
        assert_eq!(view.wanted(40, false).len(), 40);
        let mut near = view.wanted(300, false);
        assert_eq!(near[..2], [20, 21]);
        near.sort();
        assert_eq!(near, (10..=31).collect::<Vec<_>>());
        assert_eq!(view.wanted(300, true).len(), 300);
        view.want_whole(true);
        assert_eq!(view.wanted(300, false).len(), 300);
    }

    #[test]
    fn a_view_outside_the_document_falls_back_to_its_start() {
        let mut view = View::default();
        assert_eq!(view.visible(300), vec![0, 1, 2]);
        view.look_at(&[0, 250]);
        assert_eq!(view.visible(300), vec![249]);
        assert_eq!(view.visible(2), vec![0, 1]);
        assert!(view.wanted(0, false).is_empty());
    }

    #[test]
    fn watched_pages_are_forgotten_with_their_viewer() {
        let pages = Arc::new(WatchedPages::default());
        let first = Watcher::new(pages.clone());
        let second = Watcher::new(pages.clone());
        first.watch(vec![4, 5]);
        second.watch(vec![5, 9]);
        assert_eq!(pages.indexes(), vec![0, 4, 5, 9]);
        drop(second);
        assert_eq!(pages.indexes(), vec![0, 4, 5]);
        drop(first);
        assert_eq!(pages.indexes(), vec![0, 1, 2]);
    }
}
