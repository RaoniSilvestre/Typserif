use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::Arc;

use super::pages::{PageEntry, PageSize};
use crate::compile::handlers::{is_page_hash, MAX_KNOWN_PAGES};

#[derive(Default)]
pub struct PageFeed {
    held: HashSet<String>,
    announced: Vec<bool>,
    sizes: Vec<Option<PageSize>>,
}

pub struct PageList<'a> {
    pub hashes: Vec<Option<&'a str>>,
    pub sizes: Option<Vec<Option<PageSize>>>,
    pub svgs: HashMap<&'a str, &'a str>,
}

#[derive(Default)]
pub struct PageBatch {
    pages: Vec<(usize, Arc<PageEntry>, bool)>,
}

impl PageBatch {
    pub fn is_empty(&self) -> bool {
        self.pages.is_empty()
    }

    pub fn hashes(&self) -> BTreeMap<usize, &str> {
        self.pages.iter().filter_map(|(index, page, _)| Some((*index, page.drawing()?.hash.as_str()))).collect()
    }

    pub fn svgs(&self) -> HashMap<&str, &str> {
        let unsent = self.pages.iter().filter(|(_, _, is_held)| !is_held);
        unsent.filter_map(|(_, page, _)| page.drawing()).map(|drawing| (drawing.hash.as_str(), drawing.svg.as_str())).collect()
    }
}

impl PageFeed {
    pub fn remember(&mut self, hashes: Vec<String>) {
        let room = MAX_KNOWN_PAGES.saturating_sub(self.held.len());
        self.held.extend(hashes.into_iter().filter(|hash| is_page_hash(hash)).take(room));
    }

    pub fn start<'a>(&mut self, pages: &'a [Arc<PageEntry>], visible: &[usize]) -> PageList<'a> {
        let hashes: Vec<Option<&str>> = pages.iter().map(|page| page.drawing().map(|drawing| drawing.hash.as_str())).collect();
        let current: HashSet<&str> = hashes.iter().copied().flatten().collect();
        self.held.retain(|hash| current.contains(hash.as_str()));
        self.announced = hashes.iter().map(Option::is_some).collect();

        let mut svgs = HashMap::new();
        for drawing in visible.iter().filter_map(|&index| pages.get(index)?.drawing()) {
            if self.held.insert(drawing.hash.clone()) {
                svgs.insert(drawing.hash.as_str(), drawing.svg.as_str());
            }
        }

        let sizes: Vec<Option<PageSize>> = pages.iter().map(|page| page.size).collect();
        let changed_sizes = (sizes != self.sizes).then(|| sizes.clone());
        self.sizes = sizes;
        PageList { hashes, sizes: changed_sizes, svgs }
    }

    pub fn lacks(&self, pages: &[Arc<PageEntry>], index: usize) -> bool {
        let Some(page) = pages.get(index) else {
            return false;
        };
        let is_announced = self.announced.get(index).copied().unwrap_or(false);
        page.drawing().is_none_or(|drawing| !is_announced || !self.held.contains(&drawing.hash))
    }

    pub fn take(&mut self, pages: &[Arc<PageEntry>], indexes: &[usize]) -> PageBatch {
        let mut batch = PageBatch::default();
        for &index in indexes {
            let Some(page) = pages.get(index) else { continue };
            let Some(drawing) = page.drawing() else { continue };
            let is_held = !self.held.insert(drawing.hash.clone());
            if let Some(announced) = self.announced.get_mut(index) {
                *announced = true;
            }
            batch.pages.push((index, page.clone(), is_held));
        }
        batch
    }
}

#[cfg(test)]
mod tests {
    use super::super::pages::tests::page;
    use super::super::pages::{assemble, KnownPages};
    use super::*;

    #[test]
    fn visible_pages_come_first_and_others_when_taken() {
        let (pages, _) = assemble(vec![page(1, Some("one")), page(2, Some("two")), page(3, None)], KnownPages::new());
        let mut feed = PageFeed::default();
        let list = feed.start(&pages, &[0]);
        assert_eq!(list.svgs.into_values().collect::<Vec<_>>(), vec!["one"]);
        assert_eq!(list.hashes.iter().map(Option::is_some).collect::<Vec<_>>(), vec![true, true, false]);
        assert_eq!(list.sizes.unwrap().len(), 3);
        assert!(!feed.lacks(&pages, 0) && feed.lacks(&pages, 1) && feed.lacks(&pages, 2) && !feed.lacks(&pages, 3));

        let batch = feed.take(&pages, &[1, 2]);
        assert_eq!(batch.svgs().into_values().collect::<Vec<_>>(), vec!["two"]);
        assert_eq!(batch.hashes().into_keys().collect::<Vec<_>>(), vec![1]);
        assert!(!feed.lacks(&pages, 1) && feed.lacks(&pages, 2));
    }

    #[test]
    fn pages_the_browser_still_has_are_not_sent_again() {
        let (pages, known) = assemble(vec![page(1, Some("one")), page(2, Some("two"))], KnownPages::new());
        let mut feed = PageFeed::default();
        feed.start(&pages, &[0, 1]);
        let (changed, _) = assemble(vec![page(1, None), page(3, Some("three"))], known);
        let list = feed.start(&changed, &[0, 1]);
        assert!(list.sizes.is_none());
        assert_eq!(list.svgs.into_values().collect::<Vec<_>>(), vec!["three"]);
    }
}
