//! `--renderer`: which engine draws the pages, for the subcommands that
//! draw them. The command line reads no settings, so what the app's
//! `settings.toml` says isn't asked.

use clap::Args;
use sheaf_ops::RenderEngine;

#[derive(Args)]
pub struct RendererArg {
    /// What draws the pages: pdfium, or rust (the pure-Rust engine, which
    /// doesn't draw everything PDFium does).
    #[arg(long = "renderer", value_name = "ENGINE", default_value_t)]
    pub engine: RenderEngine,
}
