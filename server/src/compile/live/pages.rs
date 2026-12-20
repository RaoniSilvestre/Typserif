use std::collections::{HashMap, HashSet};
use std::sync::{Arc, OnceLock};
use std::time::Instant;

use super::drawing::LivePage;
use crate::compile::compiler::{export_svg_pages, svg_options, CompiledDocument};
use crate::compile::handlers::page_hash;
use crate::metrics::{self, Metric};

pub type PageSize = [f64; 2];

pub struct DrawnPage {
    pub hash: String,
    pub svg: String,
}

pub struct PageEntry {
    key: u128,
    pub size: Option<PageSize>,
    drawing: OnceLock<DrawnPage>,
}

impl PageEntry {
    fn new(key: u128, size: Option<PageSize>) -> Self {
        Self { key, size, drawing: OnceLock::new() }
    }

    pub fn drawing(&self) -> Option<&DrawnPage> {
        self.drawing.get()
    }

    fn set_svg(&self, svg: String) {
        self.drawing.get_or_init(|| DrawnPage { hash: page_hash(&svg), svg });
    }
}

pub type Pages = Arc<Vec<Arc<PageEntry>>>;

pub type KnownPages = HashMap<u128, Arc<PageEntry>>;

pub fn assemble(pages: Vec<LivePage>, mut known: KnownPages) -> (Vec<Arc<PageEntry>>, KnownPages) {
    let mut entries = Vec::with_capacity(pages.len());
    for page in pages {
        let entry = known.entry(page.key).or_insert_with(|| Arc::new(PageEntry::new(page.key, page.size)));
        if let Some(svg) = page.svg {
            entry.set_svg(svg);
        }
        entries.push(entry.clone());
    }
    let current: HashSet<u128> = entries.iter().map(|entry| entry.key).collect();
    known.retain(|key, _| current.contains(key));
    (entries, known)
}

pub fn same_pages(first: &[Arc<PageEntry>], second: &[Arc<PageEntry>]) -> bool {
    first.len() == second.len() && first.iter().zip(second).all(|(left, right)| left.key == right.key)
}

pub fn draw(pages: &[Arc<PageEntry>], compiled: &CompiledDocument, indexes: &[usize]) {
    let document_pages = compiled.document.pages();
    let mut queued = HashSet::new();
    let undrawn: Vec<usize> = indexes
        .iter()
        .copied()
        .filter(|&index| index < document_pages.len())
        .filter(|&index| pages.get(index).is_some_and(|page| page.drawing().is_none() && queued.insert(page.key)))
        .collect();
    if undrawn.is_empty() {
        return;
    }
    let started = Instant::now();
    let to_draw: Vec<_> = undrawn.iter().map(|&index| &document_pages[index]).collect();
    let svgs = export_svg_pages(&to_draw, &svg_options(&compiled.document));
    for (index, svg) in undrawn.into_iter().zip(svgs) {
        pages[index].set_svg(svg);
    }
    metrics::record(Metric::LivePreviewDraw, started.elapsed(), false);
}

#[cfg(test)]
pub mod tests {
    use super::*;

    pub fn page(key: u128, svg: Option<&str>) -> LivePage {
        LivePage { key, size: Some([100.0, 200.0]), svg: svg.map(str::to_string) }
    }

    #[test]
    fn unchanged_pages_are_reused_and_removed_pages_are_forgotten() {
        let (_, known) = assemble(vec![page(1, Some("one")), page(2, Some("two"))], KnownPages::new());
        let (entries, known) = assemble(vec![page(3, None), page(2, None), page(3, None)], known);
        let svgs: Vec<Option<&str>> = entries.iter().map(|entry| entry.drawing().map(|drawing| drawing.svg.as_str())).collect();
        assert_eq!(svgs, vec![None, Some("two"), None]);
        assert!(!known.contains_key(&1));

        entries[0].set_svg("three".to_string());
        assert_eq!(entries[2].drawing().unwrap().svg, "three");
    }
}
