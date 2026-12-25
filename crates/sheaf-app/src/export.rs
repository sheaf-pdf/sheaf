//! File > Export Pages: the dialog's choices run as `sheaf_ops::export`,
//! a background job (see jobs.rs).

use std::path::PathBuf;

use sheaf_doc::PageId;
use sheaf_ops::export::{ExportJob, existing, run, stem_of};

impl crate::docview::DocView {
    /// What File > Export Pages needs from the view.
    pub(crate) fn export_context(&self) -> Option<crate::export_dialog::ExportContext> {
        let crate::docview::State::Ready(doc) = &self.state else {
            return None;
        };
        let st = doc.model.state();
        Some(crate::export_dialog::ExportContext {
            page_count: st.page_count(),
            current: doc.current_page(),
            selected: st
                .order()
                .iter()
                .enumerate()
                .filter(|(_, p)| doc.selection.contains(p))
                .map(|(i, _)| i)
                .collect(),
        })
    }

    /// What `spec`, the dialog's choices, asks for, in the engine the app
    /// draws in: a job with no folder yet.
    pub(crate) fn export_job(&self, spec: &crate::export_dialog::ExportSpec) -> Option<ExportJob> {
        let crate::docview::State::Ready(doc) = &self.state else {
            return None;
        };
        let st = doc.model.state();
        let pages: Vec<PageId> = spec.pages.iter().filter_map(|&i| st.page_at(i)).collect();
        Some(ExportJob {
            pages,
            markup: spec.markup,
            dpi: spec.dpi,
            format: spec.format,
            engine: crate::prefs::render_engine(),
            dir: PathBuf::new(),
            stem: self.stem(),
        })
    }

    /// Ask for a folder, then export there.
    pub(crate) fn export_pages(
        &mut self,
        spec: crate::export_dialog::ExportSpec,
        window: &mut gpui::Window,
        cx: &mut gpui::Context<Self>,
    ) {
        let Some(job) = self.export_job(&spec) else {
            return;
        };
        let window_handle = window.window_handle();
        if job.format.single_file() {
            // One file: ask for its name (the picker confirms replacing).
            let suggested = format!("{}.{}", job.stem, job.format.extension());
            let rx = crate::file_dialog::save(cx, &self.folder(), Some(&suggested));
            cx.spawn(async move |this, cx| {
                let Ok(Ok(Some(path))) = rx.await else {
                    return;
                };
                let job = ExportJob {
                    dir: path.parent().map(|p| p.to_path_buf()).unwrap_or_default(),
                    stem: stem_of(&path),
                    ..job
                };
                this.update(cx, |v, cx| v.run_export(job, cx)).ok();
            })
            .detach();
            return;
        }
        let rx = crate::file_dialog::open(
            cx,
            gpui::PathPromptOptions {
                files: false,
                directories: true,
                multiple: false,
                prompt: Some("Export Here".into()),
            },
        );
        cx.spawn(async move |this, cx| {
            let Ok(Ok(Some(mut dirs))) = rx.await else {
                return;
            };
            let Some(dir) = dirs.pop() else { return };
            let job = ExportJob { dir, ..job };
            let clash = existing(&job);
            if !clash.is_empty() {
                let answer = window_handle
                    .update(cx, |_, window, cx| {
                        sheaf_ui::prompts::ask(
                            window,
                            cx,
                            gpui::PromptLevel::Warning,
                            &format!(
                                "Replace {} existing file{}?",
                                clash.len(),
                                if clash.len() == 1 { "" } else { "s" }
                            ),
                            Some(&format!(
                                "{} already has {}.",
                                job.dir.display(),
                                clash
                                    .iter()
                                    .take(3)
                                    .filter_map(|p| p.file_name().and_then(|n| n.to_str()))
                                    .collect::<Vec<_>>()
                                    .join(", ")
                                    + if clash.len() > 3 { ", …" } else { "" }
                            )),
                            &[
                                gpui::PromptButton::ok("Replace"),
                                gpui::PromptButton::cancel("Cancel"),
                            ],
                        )
                    })
                    .ok();
                match answer {
                    Some(rx) => {
                        if rx.await != Ok(0) {
                            return;
                        }
                    }
                    None => return,
                }
            }
            this.update(cx, |v, cx| v.run_export(job, cx)).ok();
        })
        .detach();
    }

    pub(crate) fn run_export(&mut self, job: ExportJob, cx: &mut gpui::Context<Self>) {
        if self.still_opening(cx) {
            return;
        }
        let crate::docview::State::Ready(doc) = &self.state else {
            return;
        };
        let from = doc.model.export_from(sheaf_doc::Actor::User);
        let dir = job.dir.clone();
        self.run_job(
            "Export",
            move |p| run(&from, &job, p),
            |s| Some(format!("Exporting page {} of {}…", s.done, s.total?)),
            move |files| {
                format!(
                    "Exported {} file{} to {}",
                    files.len(),
                    if files.len() == 1 { "" } else { "s" },
                    dir.display()
                )
            },
            cx,
        );
    }
}
