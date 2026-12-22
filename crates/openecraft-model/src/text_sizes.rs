//! Every text size a project stores ([`each`]) and the upgrade of a project made before the
//! sizes of texts were heights of the capitals (ISO 3098, [`crate::text_height`]): such a
//! project has no [`ISO_TEXT_HEIGHTS`] mark, and [`upgrade`] scales its sizes, rounds them or
//! keeps them, and marks it.

use crate::model::forms::FormItem;
use crate::model::ops::Clip;
use crate::model::{Page, Project, SymbolInst, Wire};
use crate::model::options::Item;
use crate::symbols::Prim;
use crate::text_height::HELVETICA_CAP;

/// The mark of a project whose text sizes are heights of the capitals: a project property, set
/// in every new project and by [`upgrade`].
pub use crate::model::ISO_TEXT_HEIGHTS;

/// The font size (em) per text size the outputs drew before ISO 3098 text heights.
pub const OLD_EM: f32 = 1.25;

/// What [`upgrade`] does to the text sizes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Upgrade {
    /// Every size scaled so that the texts print as high as before.
    Scale,
    /// As [`Upgrade::Scale`], rounded to 0.1 mm.
    ScaleRound,
    /// The numbers kept: the texts print larger.
    Keep,
}

impl Upgrade {
    /// The names of the modes, in the order of the variants.
    pub const KEYS: [&'static str; 3] = ["scale", "scale_round", "keep"];

    pub fn parse(s: &str) -> Option<Upgrade> {
        match s.trim() {
            "scale" => Some(Upgrade::Scale),
            "scale_round" => Some(Upgrade::ScaleRound),
            "keep" => Some(Upgrade::Keep),
            _ => None,
        }
    }
}

/// Whether the text sizes of `prj` are heights of the capitals (it is marked).
pub fn is_iso(prj: &Project) -> bool {
    prj.info.properties.get(ISO_TEXT_HEIGHTS).is_some_and(|v| v == "true")
}

/// Marks the text sizes of `prj` as heights of the capitals.
pub fn mark(prj: &mut Project) {
    prj.info.properties.insert(ISO_TEXT_HEIGHTS.into(), "true".into());
}

/// The factor that keeps the printed height of a size from before ([`OLD_EM`] times the size
/// in Helvetica).
pub const KEEP_FACTOR: f32 = OLD_EM * HELVETICA_CAP;

/// Scales, rounds or keeps every text size of `prj` that is set (0 means a size of the program)
/// and marks it.
pub fn upgrade(prj: &mut Project, how: Upgrade) {
    let k = KEEP_FACTOR;
    let new = |s: f32| match how {
        Upgrade::Scale => s * k,
        Upgrade::ScaleRound => ((s * k * 10.0).round() / 10.0).max(0.1),
        Upgrade::Keep => s,
    };
    if how != Upgrade::Keep {
        each(prj, &mut |s| {
            if *s > 0.0 {
                *s = new(*s);
            }
        });
    }
    mark(prj);
}

/// Calls `f` with every text size `prj` stores: the texts, placed properties, arranged texts,
/// tag blocks set by hand and wire labels of the pages (and of the pages and items parked by model options), the frozen
/// report tables, the project's own symbols, title blocks, report forms, plot frames and stamp,
/// the layers, the content of the page templates, the placement schemes and the plot frames and
/// page templates of the standards, the labels of panel items, the texts of the floor plans of
/// rooms and the names of the plant layout set by hand.
pub fn each(prj: &mut Project, f: &mut dyn FnMut(&mut f32)) {
    for pg in &mut prj.pages {
        page(pg, f);
    }
    for o in &mut prj.model_options.options {
        for parked in &mut o.parked {
            match &mut parked.item {
                Item::Page(pg) => page(pg, f),
                Item::Symbol(s) => symbol(s, f),
                Item::Wire(w) => wire(w, f),
                Item::Text(t) => f(&mut t.size),
                _ => {}
            }
        }
    }
    for s in prj.symbols.iter_mut() {
        prims(&mut s.prims, f);
    }
    let forms = &mut prj.forms;
    for form in &mut forms.title_blocks {
        items(&mut form.items, f);
    }
    for report in forms.reports.values_mut().chain(forms.schemes.iter_mut().map(|s| &mut s.form)) {
        f(&mut report.text_size);
        if let Some(layout) = &mut report.layout {
            items(&mut layout.header, f);
            items(&mut layout.row, f);
        }
    }
    for frame in &mut forms.frames {
        prims(&mut frame.artwork, f);
    }
    f(&mut forms.stamp.size);
    for layer in &mut prj.layers {
        f(&mut layer.text_size);
    }
    for t in &mut prj.page_templates {
        clip(&mut t.content, f);
    }
    for s in &mut prj.property_db.schemes {
        s.entries.iter_mut().for_each(|p| f(&mut p.size));
        s.pin_labels.iter_mut().chain(s.contact_image.iter_mut()).for_each(|t| f(&mut t.size));
    }
    for lib in prj.standards.libraries.values_mut() {
        lib.plot_frame.iter_mut().for_each(|fr| prims(&mut fr.artwork, f));
        lib.page_template.iter_mut().for_each(|t| clip(&mut t.content, f));
    }
    for e in &mut prj.layout.enclosures {
        e.items.iter_mut().filter_map(|i| i.label.size.as_mut()).for_each(&mut *f);
        e.plan_texts.iter_mut().filter_map(|t| t.label.size.as_mut()).for_each(&mut *f);
    }
    let fl = &mut prj.field;
    let texts = fl.outlines.iter_mut().map(|o| &mut o.text).chain(fl.segments.iter_mut().map(|s| &mut s.text)).chain(fl.places.iter_mut().map(|p| &mut p.text));
    texts.filter(|t| t.size > 0.0).for_each(|t| f(&mut t.size));
}

fn clip(c: &mut Clip, f: &mut dyn FnMut(&mut f32)) {
    c.texts.iter_mut().for_each(|t| f(&mut t.size));
    c.symbols.iter_mut().for_each(|s| symbol(s, f));
    c.wires.iter_mut().for_each(|w| wire(w, f));
    c.symbol_defs.iter_mut().for_each(|s| prims(&mut s.prims, f));
}

fn page(pg: &mut Page, f: &mut dyn FnMut(&mut f32)) {
    pg.texts.iter_mut().for_each(|t| f(&mut t.size));
    pg.symbols.iter_mut().for_each(|s| symbol(s, f));
    pg.wires.iter_mut().for_each(|w| wire(w, f));
    if let Some(table) = pg.report.as_mut().and_then(|r| r.frozen.as_mut()) {
        f(&mut table.text_size);
    }
}

fn symbol(s: &mut SymbolInst, f: &mut dyn FnMut(&mut f32)) {
    s.props.iter_mut().for_each(|p| f(&mut p.size));
    s.pin_text.iter_mut().chain(s.contact_text.iter_mut()).for_each(|t| f(&mut t.size));
    // 0: the usual height, nothing to scale.
    s.tag_text.iter_mut().filter(|t| t.size > 0.0).for_each(|t| f(&mut t.size));
    s.user_defined.texts.values_mut().filter_map(|t| t.size.as_mut()).for_each(f);
}

fn wire(w: &mut Wire, f: &mut dyn FnMut(&mut f32)) {
    w.labels.iter_mut().for_each(|l| f(&mut l.size));
}

fn prims(prims: &mut [Prim], f: &mut dyn FnMut(&mut f32)) {
    for p in prims {
        match p {
            Prim::Text { size, .. } | Prim::Field { size, .. } => f(size),
            Prim::PropertyBlock(b) => f(&mut b.size),
            _ => {}
        }
    }
}

fn items(items: &mut [FormItem], f: &mut dyn FnMut(&mut f32)) {
    for it in items {
        if let FormItem::Text { size, .. } = it {
            f(size);
        }
    }
}

#[cfg(test)]
mod tests;
