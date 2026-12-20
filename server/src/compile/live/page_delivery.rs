use std::sync::Arc;
use std::time::Duration;

use tokio::time::Instant;

use super::page_feed::{PageBatch, PageFeed, PageList};
use super::pages::{self, Pages};
use super::session::Snapshot;
use super::shared_compiles;
use super::view::{View, Watcher, PAGES_PER_BATCH};
use super::{LiveTarget, Viewer};
use crate::compile::compiler::{run_blocking, CompiledDocument, JobError};

const SETTLE: Duration = Duration::from_millis(400);
const LONGEST_WAIT: Duration = Duration::from_secs(5);
const BUSY_RETRY: Duration = Duration::from_secs(1);

struct Sent {
    pages: Pages,
    compiled: Option<Arc<CompiledDocument>>,
    needs_whole: bool,
}

struct Waiting {
    since: Instant,
    due: Instant,
}

pub struct PageDelivery {
    view: View,
    watcher: Watcher,
    feed: PageFeed,
    sent: Option<Sent>,
    waiting: Option<Waiting>,
    partial: bool,
}

impl Sent {
    async fn draw(&self, viewer: &Viewer, indexes: &[usize]) -> Result<(), JobError> {
        let is_undrawn = |index: &usize| self.pages.get(*index).is_some_and(|page| page.drawing().is_none());
        let undrawn: Vec<usize> = indexes.iter().copied().filter(is_undrawn).collect();
        let Some(compiled) = self.compiled.clone().filter(|_| !undrawn.is_empty()) else {
            return Ok(());
        };
        let pages = self.pages.clone();
        viewer.scoped(run_blocking(move |_| pages::draw(&pages, &compiled, &undrawn))).await
    }
}

impl PageDelivery {
    pub fn new(target: &LiveTarget, partial: bool) -> Self {
        let mut view = View::default();
        view.want_whole(!partial);
        Self {
            view,
            watcher: Watcher::new(shared_compiles::for_target(target).watched_pages()),
            feed: PageFeed::default(),
            sent: None,
            waiting: None,
            partial,
        }
    }

    pub fn remember(&mut self, hashes: Vec<String>) {
        self.feed.remember(hashes);
    }

    pub fn due(&self) -> Option<Instant> {
        self.waiting.as_ref().map(|waiting| waiting.due)
    }

    pub fn forget_sent(&mut self) {
        self.sent = None;
        self.waiting = None;
    }

    pub async fn start<'a>(&mut self, viewer: &Viewer, snapshot: &'a Snapshot) -> PageList<'a> {
        let sent = Sent {
            pages: snapshot.pages.clone(),
            compiled: snapshot.compiled.clone(),
            needs_whole: snapshot.pages.iter().any(|page| page.size.is_none()),
        };
        let mut visible = self.view.visible(sent.pages.len());
        visible.truncate(PAGES_PER_BATCH);
        if self.partial {
            let _ = sent.draw(viewer, &visible).await;
        } else {
            let every_page: Vec<usize> = (0..sent.pages.len()).collect();
            while let Err(JobError::Busy) = sent.draw(viewer, &every_page).await {
                tokio::time::sleep(BUSY_RETRY).await;
            }
        }
        let list = self.feed.start(&snapshot.pages, &visible);
        self.sent = Some(sent);

        let now = Instant::now();
        let since = self.waiting.as_ref().map_or(now, |waiting| waiting.since);
        self.wait_until(since, (now + SETTLE).min(since + LONGEST_WAIT));
        list
    }

    pub async fn look_at(&mut self, viewer: &Viewer, page_numbers: &[usize]) -> PageBatch {
        self.view.look_at(page_numbers);
        let Some(sent) = &self.sent else {
            return PageBatch::default();
        };
        let visible = self.view.visible(sent.pages.len());
        self.watcher.watch(visible.iter().copied().take(PAGES_PER_BATCH).collect());
        self.take(viewer, visible).await
    }

    pub async fn want_whole(&mut self, viewer: &Viewer, whole: bool) -> PageBatch {
        self.view.want_whole(whole || !self.partial);
        self.next(viewer).await
    }

    pub async fn next(&mut self, viewer: &Viewer) -> PageBatch {
        let wanted = self.wanted();
        self.take(viewer, wanted).await
    }

    fn wanted(&self) -> Vec<usize> {
        self.sent.as_ref().map(|sent| self.view.wanted(sent.pages.len(), sent.needs_whole)).unwrap_or_default()
    }

    async fn take(&mut self, viewer: &Viewer, wanted: Vec<usize>) -> PageBatch {
        let Some(sent) = &self.sent else {
            self.waiting = None;
            return PageBatch::default();
        };
        let missing: Vec<usize> = wanted.into_iter().filter(|&index| self.feed.lacks(&sent.pages, index)).take(PAGES_PER_BATCH).collect();
        let drawn = sent.draw(viewer, &missing).await;
        let batch = self.feed.take(&sent.pages, &missing);
        let now = Instant::now();
        match drawn {
            Ok(()) => self.wait_until(now, now),
            Err(JobError::Busy) => self.wait_until(now, now + BUSY_RETRY),
            Err(JobError::TimedOut | JobError::Failed) => self.waiting = None,
        }
        batch
    }

    fn wait_until(&mut self, since: Instant, due: Instant) {
        let lacks_pages = self.sent.as_ref().is_some_and(|sent| self.wanted().into_iter().any(|index| self.feed.lacks(&sent.pages, index)));
        self.waiting = lacks_pages.then_some(Waiting { since, due });
    }
}
