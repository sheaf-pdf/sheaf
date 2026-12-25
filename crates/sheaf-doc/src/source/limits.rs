//! The caps every reader of a source runs under: one value for all of
//! them. The PDF layer's crates take three bounds from a caller
//! ([`Bounds`]: one stream's bytes, a call's memory and its work), and
//! stop at constants of their own for everything else; the three places that
//! give them sheaf's are [`ContentLimits::bounds`], for a page's content
//! as sheaf reads and edits it, [`Limits::reading`], for the rest of a file,
//! and [`Limits::rendering`], for a page drawn by the layer's own engine.
//! Each call into the layer has a budget of its own from them.

use crate::pdf::{Bounds, ReadLimits};

/// The caps on reading a source.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Limits {
    /// The PDF reader's, on reading its objects: what an object stream or a
    /// cross-reference stream may decompress to, object numbers, and the
    /// depth of a resolution path or a chain of references.
    pub reader: ReadLimits,
    pub forms: FormLimits,
    pub content: ContentLimits,
    pub render: RenderLimits,
}

/// The caps on reading a form (`forms::read`): past one, the form is
/// damaged. The form check and the XFA reader read within the same ones,
/// and so do the checks of signatures' digests, past whose caps a
/// signature is one that can't be checked (`forms::sigs::Integrity`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FormLimits {
    /// How deep the field tree may go.
    pub depth: usize,
    /// Field tree nodes read.
    pub nodes: usize,
    /// Entries in `/Fields` and every `/Kids` array the tree reaches. A
    /// field or widget listed twice is read once, but each list is looked
    /// through, so fields that share one `/Kids` array each cost its
    /// length.
    pub entries: usize,
    /// Widgets on pages.
    pub widgets: usize,
    /// The longest full name, in bytes, and all of them together. Real
    /// ones are under 2 KiB, and a parent's name is in each of its kids'.
    pub name: usize,
    pub names: usize,
    /// Items in an `/Opt` or a list box's value.
    pub items: usize,
    /// The longest value, script or other text, and all of them together.
    pub text: usize,
    pub texts: usize,
    /// The longest `/DA` read. Real ones are a few dozen bytes.
    pub da: usize,
    /// Name tree entries, kids and scripts, read for document scripts.
    pub scripts: usize,
    /// The most of an XFA copy read, decompressed.
    pub xfa: usize,
    /// Signatures whose digests a source checks, each a hash of nearly
    /// the whole file: a real file has a few.
    pub signatures: usize,
    /// The longest `/Contents` read as a signature's CMS. Real ones are
    /// tens of KiB, more with revocation data in them.
    pub cms: usize,
}

/// The caps on reading a page's content (`content`): past one, the content
/// can't be read, and an op that needs it fails. How deep content nests,
/// an operator's operands, the states `q` saves and how deep forms are
/// drawn within each other are the PDF layer's own constants, among them
/// PDFium's `kMaxFormLevel` ([`FORM_DEPTH`](crate::pdf::gfx::FORM_DEPTH)).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ContentLimits {
    /// What a page's streams decompress to, together; where content is
    /// interpreted, with the forms and fonts it draws and what the
    /// interpreter keeps of them: the memory of one call into the PDF
    /// layer, and the most one stream of it may come to.
    pub decompressed: usize,
    /// The steps one call into the PDF layer takes over content: an
    /// operator, a glyph shown, a path's segment and a font program's
    /// instruction each one, and 64 bytes scanned one, counted across
    /// every use of the forms a page draws, so a form drawn many times
    /// costs each time.
    pub work: u64,
}

impl ContentLimits {
    /// These caps as the PDF layer takes them. Every call into it that
    /// reads content takes its budget from here.
    #[must_use]
    pub const fn bounds(&self) -> Bounds {
        Bounds::DEFAULT
            .with_stream_bytes(self.decompressed)
            .with_memory(self.decompressed)
            .with_work(self.work)
    }
}

/// The caps on drawing a page by the PDF layer's own engine: past one, the
/// render fails. PDFium's memory and time are its own. They are over
/// [`ContentLimits`]' because a page is drawn with its images: a scan of an
/// A4 page at 600 dpi decodes to 104 MB, so three on a page would pass
/// those.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RenderLimits {
    /// What one render may decode and allocate, in bytes; and, apart from
    /// that, what an open document keeps of the streams it decoded.
    pub memory: usize,
    /// The steps one render takes, as [`ContentLimits::work`] counts them.
    pub work: u64,
}

impl Limits {
    /// These caps as the PDF layer reads what isn't content under them (a
    /// name or number tree, an annotation, an XMP packet): its defaults,
    /// with a stream as long as the reader's `max_decompressed`, the most
    /// any stream of a source decodes to.
    #[must_use]
    pub const fn reading(&self) -> Bounds {
        Bounds::DEFAULT.with_stream_bytes(self.reader.max_decompressed)
    }

    /// These caps as the PDF layer's own engine draws under them:
    /// [`RenderLimits`], with a stream as long as any of a source's, as
    /// [`reading`](Self::reading) has it.
    #[must_use]
    pub const fn rendering(&self) -> Bounds {
        Bounds::DEFAULT
            .with_stream_bytes(self.reader.max_decompressed)
            .with_memory(self.render.memory)
            .with_work(self.render.work)
    }

    pub const DEFAULT: Limits = Limits {
        reader: ReadLimits::DEFAULT,
        forms: FormLimits {
            depth: 32,
            nodes: 100_000,
            entries: 200_000,
            widgets: 100_000,
            name: 64 << 10,
            names: 64 << 20,
            items: 10_000,
            text: 1 << 20,
            texts: 64 << 20,
            da: 1024,
            scripts: 100_000,
            xfa: 64 << 20,
            signatures: 256,
            cms: 4 << 20,
        },
        content: ContentLimits {
            decompressed: 256 << 20,
            work: 1 << 28,
        },
        render: RenderLimits {
            memory: 2 << 30,
            work: 1 << 30,
        },
    };
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Each of sheaf's caps reaches the bound it's for, and no other.
    #[test]
    fn the_layer_s_bounds_are_sheaf_s_caps() {
        let lim = Limits::DEFAULT;
        let with = |stream, memory, work| {
            Bounds::DEFAULT
                .with_stream_bytes(stream)
                .with_memory(memory)
                .with_work(work)
        };
        assert_eq!(
            lim.content.bounds(),
            with(256 << 20, 256 << 20, 1 << 28),
            "a page's content"
        );
        assert_eq!(lim.reading(), Bounds::DEFAULT, "the rest of a file");
        assert_eq!(
            lim.rendering(),
            with(256 << 20, 2 << 30, 1 << 30),
            "a page drawn"
        );

        let mut moved = lim;
        moved.content.decompressed = 7;
        assert_eq!(moved.content.bounds(), with(7, 7, 1 << 28));
        assert_eq!(moved.reading(), lim.reading());
        assert_eq!(moved.rendering(), lim.rendering());
        moved.content.work = 9;
        assert_eq!(moved.content.bounds(), with(7, 7, 9));
        moved.reader.max_decompressed = 11;
        assert_eq!(moved.content.bounds(), with(7, 7, 9));
        assert_eq!(moved.reading(), Bounds::DEFAULT.with_stream_bytes(11));
        assert_eq!(moved.rendering(), with(11, 2 << 30, 1 << 30));
        moved.render.memory = 13;
        assert_eq!(moved.rendering(), with(11, 13, 1 << 30));
        moved.render.work = 15;
        assert_eq!(moved.rendering(), with(11, 13, 15));
        assert_eq!(moved.content.bounds(), with(7, 7, 9));
        assert_eq!(moved.reading(), Bounds::DEFAULT.with_stream_bytes(11));
    }
}
