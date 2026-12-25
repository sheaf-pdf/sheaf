//! A page's text as it draws in a document (M18 slice 27): the source
//! page's, for a page that's [`untouched`]; for any other, what its delta
//! draws, read from the delta's objects themselves over the source's
//! ([`assemble::PageObjects`]), before a section is written of them. So
//! text needs no engine and no bytes, and reads what an engine would of
//! the page's realization: the page's own content, and what sheaf draws on
//! it.
//!
//! Which of the two a page is read by is the model's to say, not its
//! view's engine: a source PDFium refuses has its untouched pages drawn
//! from their groups, and their text is the source page's all the same.

use anyhow::{Context as _, Result};

use super::{Realizer, ViewInputs, assemble, render_key, untouched};
use crate::content::{self, Fonts};
use crate::model::{DocState, PageId};
use crate::pdf::Object;
use crate::pdf::gfx::TextPage;

impl Realizer {
    /// Page `page` of `st`'s text as it draws under `inputs`, laid out
    /// ([`content::page_text`](content::page_text())): its source page's,
    /// read with the fonts its source keeps
    /// ([`Source::text_page`](crate::Source::text_page)), when the page is
    /// [`untouched`]; otherwise its delta's, whose fonts are read for it
    /// alone, its objects' numbers being its own. It waits on no engine,
    /// and is read each time it's asked for; the delta is kept, as a
    /// group's engine's is. An error for a page `st` hasn't got, or one
    /// whose content doesn't read.
    ///
    /// The layers `inputs` turn off have their text all the same.
    pub fn page_text(&self, st: &DocState, page: PageId, inputs: &ViewInputs) -> Result<TextPage> {
        if !untouched(st, page, inputs) {
            return self.text_of_delta(st, page, inputs);
        }
        let base = &(st.def(page)).context("a page of the document")?.base;
        Ok(base.src.text_page(base.index)?)
    }

    /// [`page_text`](Realizer::page_text) read from the page's delta,
    /// untouched or not: for the tests that hold the two alike.
    #[cfg(any(test, feature = "fixtures"))]
    pub fn delta_text(&self, st: &DocState, page: PageId, inputs: &ViewInputs) -> Result<TextPage> {
        self.text_of_delta(st, page, inputs)
    }

    /// The text of page `page` of `st` as its delta under `inputs` draws
    /// it, over its source. Its content is put in order as its base page
    /// is turned, as a group's page is.
    fn text_of_delta(&self, st: &DocState, page: PageId, inputs: &ViewInputs) -> Result<TextPage> {
        let def =
            (st.def(page)).with_context(|| format!("{page:?} isn't a page of the document"))?;
        let key = render_key(st, page, inputs).context("a page has a key")?;
        let (src, index) = (&def.base.src, def.base.index);
        let delta = self.delta(st, src, page, key, inputs)?;
        let objects = self.with_numbers(src, |n| assemble::PageObjects::of(src, &delta, n))?;
        let facts = src.page(index).context("a page of its source")?;
        // A page the delta has nothing to write of is the source's own.
        let (contents, resources) = match objects.written(page).and_then(Object::as_dict) {
            Some(dict) => (content::contents(dict), dict.get(b"Resources")),
            None => (facts.contents.to_vec(), facts.resources.as_deref()),
        };
        let (rotation, lim) = (facts.geom.rotate, src.limits());
        let fonts = Fonts::default();
        Ok(content::page_text(
            &objects, &contents, resources, rotation, lim, &fonts,
        )?)
    }
}
