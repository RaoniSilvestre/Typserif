use std::sync::Arc;
use std::time::Instant;

use super::pages::{self, KnownPages, PageEntry, PageSize};
use crate::compile::compiler::{compile_paged, extract_stats, requested_drawings, run_blocking, svg_options, CompileFailure, CompiledDocument, DocumentStats, ProjectInput};
use crate::compile::positions::with_utf16_ranges;
use crate::compile::prepared_files::{PreparedFiles, SourceCache};
use crate::compile::render::{self, RenderFailure};
use crate::compile::speaker_notes::{page_notes, Note};
use crate::compile::world::MemoryWorld;
use crate::metrics::{self, Metric};

pub struct LiveInput {
    pub entrypoint: String,
    pub files: PreparedFiles,
    pub sources: SourceCache,
}

pub struct LivePage {
    pub key: u128,
    pub size: Option<PageSize>,
    pub svg: Option<String>,
}

pub struct LiveCompile {
    pub pages: Vec<Arc<PageEntry>>,
    pub known: KnownPages,
    pub stats: DocumentStats,
    pub notes: Option<Vec<Option<Note>>>,
    pub compiled: Option<Arc<CompiledDocument>>,
    pub drawings: Vec<String>,
}

pub async fn compile_latex(input: ProjectInput, known: KnownPages) -> Result<LiveCompile, RenderFailure> {
    let preview = render::preview(input).await?;
    let assembled = tokio::task::spawn_blocking(move || {
        let pages = preview.svgs.into_iter().map(|svg| LivePage { key: typst::utils::hash128(svg.as_str()), size: None, svg: Some(svg) }).collect();
        pages::assemble(pages, known)
    });
    let (pages, known) = assembled.await.map_err(|_| RenderFailure::Stopped)?;
    Ok(LiveCompile { pages, known, stats: preview.stats, notes: preview.notes, compiled: None, drawings: Vec::new() })
}

pub async fn compile(input: LiveInput, known: KnownPages, watched: Vec<usize>) -> Result<LiveCompile, RenderFailure> {
    match run_blocking(move |_| compile_and_draw(input, known, &watched)).await {
        Ok(result) => result.map_err(RenderFailure::Typst),
        Err(error) => Err(render::job_failure(error)),
    }
}

fn compile_and_draw(input: LiveInput, known: KnownPages, watched: &[usize]) -> Result<LiveCompile, CompileFailure> {
    let world = MemoryWorld::from_prepared(&input.entrypoint, input.files, false, input.sources);
    let compile_started = Instant::now();
    let compiled = compile_paged(&world);
    metrics::record(Metric::TypstCompile, compile_started.elapsed(), compiled.is_err());
    let document = compiled.map_err(|failure| with_utf16_ranges(&world, failure))?;

    let options_key = typst::utils::hash128(&format!("{:?}", svg_options(&document)));
    let pages = document
        .pages()
        .iter()
        .map(|page| {
            let size = page.frame.size();
            LivePage { key: typst::utils::hash128(&(page, options_key)), size: Some([size.x.to_pt(), size.y.to_pt()]), svg: None }
        })
        .collect();

    let stats = extract_stats(&document);
    let notes = page_notes(&world, &document);
    let drawings = requested_drawings(&document);
    let compiled = CompiledDocument { world, document };
    let (pages, known) = pages::assemble(pages, known);
    pages::draw(&pages, &compiled, watched);
    Ok(LiveCompile { pages, known, stats, notes, compiled: Some(Arc::new(compiled)), drawings })
}
