//! Text fields', check boxes', radio buttons', combo boxes', list boxes' and
//! push buttons' appearances through `pdf-forms` (M10 slices 6 and 8), and a
//! check box or radio group's rules (M10 slice 8).
//!
//! **Making one.** A text field's appearance is made from plain data
//! ([`text_with_fallback`]): what the field shows ([`TextField`]: its text, flags
//! ([`FieldFlags`]), maximum length and justification ([`Quadding`])),
//! the widget's box and what's drawn around it ([`WidgetLook`], its border
//! pdf-gfx's [`BoxBorder`](super::gfx::BoxBorder)), its default
//! appearance string parsed
//! ([`DefaultAppearance`](super::gfx::DefaultAppearance)), and the font
//! that names ([`FieldFont`], read once from the `/DR /Font` of the form
//! a catalog names by [`FieldFont::find_in_catalog`], the walk there the
//! family's, or a standard 14 font where that has none; a direct font
//! that holds references lends its dictionary, [`FieldFont::direct`], for
//! the writer to write as an object), and the fallback font for what
//! that font can't draw ([`FieldFallback`]: its program and the resource
//! content names it by; M10 slice 7), spending a budget and stopping at
//! the family's caps ([`Cap`]). What comes back is the form XObject's parts
//! ([`Appearance`]: its box, its matrix, its content and what that draws
//! with, by what each is) with the fallback's glyphs it draws
//! ([`MadeWithFallback`]), or why none could be made ([`Unmade`]); a font
//! that can't be read is an [`Error`].
//!
//! A check box's or radio button's ([`check_box`], [`radio_button`]) are
//! made from what it shows ([`ToggleButton`]: its caption, which names its
//! mark), the same [`WidgetLook`] and default appearance string, and the
//! resource that names ZapfDingbats, the mark's font: the normal and down
//! appearances of its on state and of `Off`, an `Off` one none where it
//! would paint nothing ([`ToggleAppearances`]).
//!
//! A combo box's ([`combo_box`]) is made from the text it shows
//! ([`ComboBox`]), a list box's ([`list_box`]) from its options' labels,
//! the selected ones and the first shown ([`ListBox`]); each with the same
//! [`WidgetLook`] and default appearance string, and a set of fonts: the
//! field's, then the fallback, a program that records each glyph it draws
//! (pdf-gfx's [`ProgramFont`](super::gfx::ProgramFont) in a
//! [`WithFallback`](super::gfx::WithFallback)). Which options a value
//! selects is the family's rule too ([`selected_options`], over each
//! option's export value, [`FieldOption`]), which sheaf follows over its
//! own options without copying them, and tests set beside its own.
//!
//! A push button's ([`push_button`]) are made from its captions and whether
//! it has rollover and down appearances ([`PushButton`]), the same
//! [`WidgetLook`] and default appearance string, and the same set of fonts
//! a choice is drawn in: its normal appearance, and its rollover and down
//! ones where its `/H` calls for them ([`PushAppearances`]).
//!
//! **A group's rules.** What pressing a check box or radio button, or
//! setting its field's value, does to each widget's state and to the
//! value ([`group`]: [`Group`](group::Group) of
//! [`GroupWidget`](group::GroupWidget)s, by [`GroupKind`](group::GroupKind)),
//! and the name a made on state goes under
//! ([`on_state_name`](group::on_state_name)), are the family's, over plain
//! data sheaf fills from its model (`crate::forms::group`).
//!
//! **A document's kind of form** ([`FormKind`]: none, an AcroForm, XFA
//! beside one or in place of one) is the family's reading of the catalog
//! ([`kind`]), what PDFium's `FPDF_GetFormType` answers.
//!
//! **Reading a form.** The family's own reading of a form's field tree
//! and of a widget for its appearances (`read`, `Form`, `Field`,
//! `FieldKind`, `FieldValue`, `Widget`; a text field's widget,
//! `widget_text`, `WidgetText`; a check box's or radio button's,
//! `widget_toggle`, `WidgetToggle`; a push button's, `widget_push`,
//! `WidgetPush`; what a combo box or list box shows, `field_choice`,
//! `FieldChoice`, and its widget, `widget_choice`, `WidgetChoice`; a
//! check box or radio field's group, `field_group`; each under PDFium's
//! rules) is set beside sheaf's
//! in tests alone: sheaf reads its form itself (`crate::forms::read`), as
//! its model holds widgets the tree doesn't reach, copies of a form and
//! ids of its own, and hands the makers plain data from that model.
//!
//! A font is read from a source's objects through [`Resolve`] and
//! [`Streams`]; `crate::content::Objects` is any of sheaf's sources as
//! both, as for fonts ([`super::fonts`]).
//!
//! [`Resolve`]: super::Resolve
//! [`Streams`]: super::Streams

pub use pdf_forms::appearance::{
    Appearance, ComboBox, Fallback as FieldFallback, FieldFont, ListBox, MadeWithFallback,
    PushAppearances, PushButton, TextField, ToggleAppearances, ToggleButton, Unmade, WidgetLook,
    check_box, combo_box, list_box, push_button, radio_button, text_with_fallback,
};
pub use pdf_forms::{COMB_CELLS, Cap, Error, FieldFlags, FormKind, Quadding};
#[cfg(test)]
pub use pdf_forms::{FieldOption, selected_options};

/// A check box or radio group's rules, over plain data: which widgets a
/// press or a value turns on and off, the field's value and export value,
/// and the name each widget's on state goes under. For tests, the
/// family's own reading of a field's group ([`FieldGroup`](group::FieldGroup),
/// by [`field_group`]).
pub mod group {
    #[cfg(test)]
    pub use pdf_forms::group::FieldGroup;
    pub use pdf_forms::group::{Group, GroupKind, GroupWidget, on_state_name};
}

/// The family's reading of a form, which tests set beside sheaf's: its
/// field tree, its fields and their widgets, and a widget of each kind
/// read for its appearances, a choice field's what it shows.
#[cfg(test)]
pub use pdf_forms::appearance::{FieldChoice, WidgetChoice, WidgetPush, WidgetText, WidgetToggle};
#[cfg(test)]
pub use pdf_forms::{Field, FieldKind, FieldValue, Form, Widget};

use super::fonts::Fonts;
use crate::pdf::{Budget, Dictionary, ObjectId, Resolve, Streams};

/// The rules the family reads a form and a field's font under: PDFium's,
/// the page view's engine, as for an annotation ([`super::annots`]).
const RULES: pdf_objects::pdf_tokenizer::Rules = pdf_objects::pdf_tokenizer::Rules::Pdfium;

/// The font a field whose `/DA` names `name` is drawn in: the entry of that
/// name in the form's `/DR /Font`, the form the one `catalog` names, or the
/// standard 14 font the name falls back to where that has none, or there's
/// no catalog ([`FieldFont::find_in_catalog`], [`FieldFont::find`]); read
/// from `objects` under PDFium's rules, spending `budget`.
///
/// # Errors
///
/// An [`Error`]: what it reads can't be read but for the file's damage, or
/// is past the budget.
pub fn font<'o, R: Resolve<'o> + Streams + Copy>(
    objects: R,
    catalog: Option<&'o Dictionary>,
    name: &[u8],
    budget: &mut Budget,
) -> Result<FieldFont, Error> {
    let fonts = Fonts::default();
    match catalog {
        Some(catalog) => {
            FieldFont::find_in_catalog(objects, catalog, name, &fonts, RULES, budget, &mut ())
        }
        None => {
            let none: Option<(&'o Dictionary, Option<ObjectId>)> = None;
            FieldFont::find(objects, none, name, &fonts, RULES, budget, &mut ())
        }
    }
}

/// The kind of form the document whose catalog is `catalog` holds, read
/// from `objects` under PDFium's rules, on purpose: by ISO 32000's a
/// `null` `/XFA` is none and `/NeedsRendering` counts through a reference,
/// where PDFium has it the other way, and sheaf shows a form as its page
/// view's engine takes it.
///
/// # Errors
///
/// An [`Error`]: the form's dictionary is locked, past one of the reader's
/// caps, or behind I/O that failed.
pub fn kind<'o, R: Resolve<'o>>(objects: R, catalog: &'o Dictionary) -> Result<FormKind, Error> {
    FormKind::read(objects, catalog, RULES)
}

/// The form `catalog` names, as the family reads it from `objects` under
/// PDFium's rules, spending `budget`: none where it names none, an error where
/// what it reads is past one of the caps or can't be read.
#[cfg(test)]
pub fn read<'o, R: Resolve<'o>>(
    objects: R,
    catalog: &'o Dictionary,
    budget: &mut Budget,
) -> Result<Option<Form<'o>>, Error> {
    Form::read(objects, catalog, RULES, budget)
}

/// `field`'s widgets as a group, as the family reads them from `objects`
/// under PDFium's rules, spending `budget`: the kind, the flags, whether it has
/// `/Opt`, each widget's on state and export value by its place among the
/// field's widgets, and each one's state as its `/AS` has it. None for a
/// field that is neither a check box nor a radio field.
#[cfg(test)]
pub fn field_group<'o, R: Resolve<'o>>(
    field: &Field<'o>,
    objects: R,
    budget: &mut Budget,
) -> Result<Option<group::FieldGroup>, Error> {
    field.group(objects, RULES, budget)
}

/// `widget` of `field`, a text field, as the family reads it for its
/// appearance from `objects` under PDFium's rules, spending `budget`: the
/// field's value, flags, maximum length and justification, the widget's
/// box, `/MK` and border, and its effective `/DA` parsed.
#[cfg(test)]
pub fn widget_text<'a, 'o: 'a, R: Resolve<'o> + Streams + Copy>(
    field: &'a Field<'o>,
    widget: &Widget<'o>,
    objects: R,
    budget: &mut Budget,
) -> Result<WidgetText<'a>, Unmade> {
    pdf_forms::appearance::widget_text(objects, field, widget, RULES, None, budget, &mut ())
}

/// `widget` of `field`, a check box or radio field, as the family reads it
/// for its appearances from `objects` under PDFium's rules, spending `budget`:
/// whether it's a radio button's, its `/MK /CA`, the name its on state goes
/// under, the widget's box, `/MK` and border, and its effective `/DA`
/// parsed.
#[cfg(test)]
pub fn widget_toggle<'o, R: Resolve<'o> + Copy>(
    field: &Field<'o>,
    widget: &Widget<'o>,
    objects: R,
    budget: &mut Budget,
) -> Result<WidgetToggle, Unmade> {
    pdf_forms::appearance::widget_toggle(objects, field, widget, RULES, budget, &mut ())
}

/// `widget` of `field`, a push button field, as the family reads it for its
/// appearances from `objects` under PDFium's rules, spending `budget`: its
/// captions, whether its `/H` calls for rollover and down appearances, the
/// widget's box, `/MK` and border, and its effective `/DA` parsed (a size
/// of 12 where it has none at all).
#[cfg(test)]
pub fn widget_push<'o, R: Resolve<'o> + Copy>(
    field: &Field<'o>,
    widget: &Widget<'o>,
    objects: R,
    budget: &mut Budget,
) -> Result<WidgetPush, Unmade> {
    pdf_forms::appearance::widget_push(objects, field, widget, RULES, budget, &mut ())
}

/// What `field`, a combo box or list box field, shows, as the family reads
/// it from `objects` under PDFium's rules, spending `budget`, once for all its
/// widgets: a combo box's text, or a list box's labels, the options
/// selected (by `/I` where it agrees with `/V`) and its top.
#[cfg(test)]
pub fn field_choice<'o, R: Resolve<'o> + Copy>(
    field: &Field<'o>,
    objects: R,
    budget: &mut Budget,
) -> Result<FieldChoice, Unmade> {
    pdf_forms::appearance::field_choice(objects, field, RULES, budget, &mut ())
}

/// `widget` of `field`, a combo box or list box field, as the family reads
/// it for its appearance from `objects` under PDFium's rules, spending `budget`:
/// what the field shows (`choice`, [`field_choice`]'s), the widget's box,
/// `/MK` and border, and its effective `/DA` parsed.
#[cfg(test)]
pub fn widget_choice<'o, 'c, R: Resolve<'o> + Copy>(
    field: &Field<'o>,
    widget: &Widget<'o>,
    choice: &'c FieldChoice,
    objects: R,
    budget: &mut Budget,
) -> Result<WidgetChoice<'c>, Unmade> {
    pdf_forms::appearance::widget_choice(objects, field, widget, RULES, choice, budget, &mut ())
}
