#![allow(unused_imports)]
// uses of the module
use openecraft_core::symbols::{aliases, iec_equivalent, Alias, Category, SymbolDef};
use openecraft_core::symbols::{builtin, library};

/// The aliases of the national sets (GB, GOST, JIS, CH), from the alias files of the shipped standards.
fn national() -> Vec<&'static Alias> {
    aliases().iter().filter(|a| a.category.is_some()).collect()
}

/// The aliases of the Swiss set.
fn swiss() -> Vec<&'static Alias> {
    national().into_iter().filter(|a| a.category == Some(Category::Ch)).collect()
}

#[test]
fn every_entry_is_drawn_like_its_iec_symbol() {
    let all = national();
    assert_eq!(all.len(), 26 * 3 + 4);
    for a in all {
        let (key, iec) = (a.alias, a.key);
        let d = builtin(key).unwrap_or_else(|| panic!("{key} missing (no IEC symbol {iec})"));
        let base = builtin(iec).unwrap();
        if d.category != Category::Ch {
            assert_eq!(d.prims, base.prims, "{key}");
            assert_eq!((d.letter, d.name, d.category), (a.letter.unwrap(), a.name.unwrap(), a.category.unwrap()), "{key}");
        }
        assert_eq!(d.func, base.func, "{key}");
        assert_eq!(d.pins.len(), base.pins.len(), "{key}");
        assert_eq!(iec_equivalent(key), Some(iec));
        assert_eq!(openecraft_core::parts::kind_of_symbol(key), openecraft_core::parts::kind_of_symbol(iec), "{key}");
    }
}

#[test]
fn each_set_has_the_national_letters() {
    let letters = |cat: Category| library().iter().filter(|d| d.category == cat).map(|d| d.letter).collect::<Vec<_>>();
    for (cat, expected) in [(Category::Gb, ["KM", "QF", "SB", "HL", "FU"]), (Category::Gost, ["KM", "QF", "SB", "HL", "KK"]), (Category::Jis, ["MC", "MCCB", "PBS", "PL", "THR"])] {
        let have = letters(cat);
        assert!(have.len() >= 20, "{}", cat.title());
        for l in expected {
            assert!(have.contains(&l), "{} lacks {l}", cat.title());
        }
    }
}

#[test]
fn placed_national_symbols_are_numbered_with_their_letters() {
    use openecraft_core::model::{Page, PageKind, Project};
    let mut prj = Project { pages: vec![Page::new(1, "1", "", PageKind::Schematic)], next_id: 10, ..Default::default() };
    let ctx = openecraft_core::ops::PlaceCtx::default();
    let place = |prj: &mut Project, key: &str| {
        let s = openecraft_core::ops::new_symbol(prj, 0, &ctx, builtin(key).unwrap(), openecraft_core::geom::p(40.0, 40.0), 0, false);
        prj.pages[0].symbols.push(s.clone());
        s.tag
    };
    assert_eq!(place(&mut prj, "gb_coil_km"), "-KM1");
    assert_eq!(place(&mut prj, "gb_coil_km"), "-KM2");
    assert_eq!(place(&mut prj, "jis_cb3"), "-MCCB1");
    assert_eq!(place(&mut prj, "gost_ol3"), "-KK1");
    assert_eq!(place(&mut prj, "gb_term"), "-XT1");
    assert_eq!(place(&mut prj, "term"), "-X1");
}

/// The Swiss terminals are the IEC terminals with a square of the circle's size: the same
/// connection points, bridges, fields and labels, no circle, and nothing drawn into the
/// square but the bar of the N terminal.
#[test]
fn swiss_terminals_are_the_iec_terminals_drawn_square() {
    use openecraft_core::symbols::{Func, Prim};
    assert_eq!(swiss().len(), 4);
    for &&Alias { alias: key, key: iec, .. } in &swiss() {
        let (d, base) = (builtin(key).unwrap(), builtin(iec).unwrap());
        assert_eq!((d.category, d.func, d.letter), (Category::Ch, Func::Terminal, "X"), "{key}");
        let pins = |d: &SymbolDef| d.pins.iter().map(|q| (q.pos, q.label, q.internal)).collect::<Vec<_>>();
        assert_eq!(pins(d), pins(base), "{key}");
        assert_eq!(d.bridges, base.bridges, "{key}");
        assert_eq!((d.default_label, d.show_tag, d.auto_number), (base.default_label, base.show_tag, base.auto_number), "{key}");
        assert_eq!(d.prims.len(), base.prims.len(), "{key}");
        assert!(!d.prims.iter().any(|q| matches!(q, Prim::Circle { .. })), "{key} still has a circle");
        let square = d.prims.iter().find_map(|q| match q {
            Prim::Poly { pts, closed: true, fill: false } if pts.len() == 4 => Some(pts.clone()),
            _ => None,
        });
        let square = square.unwrap_or_else(|| panic!("{key} has no square"));
        let (lo, hi) = (square[0], square[2]);
        assert_eq!((hi.x - lo.x, hi.y - lo.y), (2.0, 2.0), "{key}: the circle's diameter");
        let inside = |q: openecraft_core::geom::P| q.x > lo.x + 1e-3 && q.x < hi.x - 1e-3 && q.y > lo.y + 1e-3 && q.y < hi.y - 1e-3;
        for q in &d.prims {
            if let Prim::Line { a, b, .. } = q {
                assert!(inside(*a) == inside(*b), "{key}: a line from outside reaches into the square: {a:?} {b:?}");
            }
        }
        assert_eq!(openecraft_core::parts::kind_of_symbol(key), openecraft_core::parts::kind_of_symbol(iec), "{key}");
    }
    // The strokes of the PE terminal end at the corners of the square.
    let pe = builtin("ch_term_pe").unwrap();
    let ends: Vec<_> = pe.prims.iter().filter_map(|q| match q { Prim::Line { b, .. } if b.x < 0.0 => Some((b.x, b.y)), _ => None }).collect();
    assert!(ends.contains(&(-1.0, -1.0)) && ends.contains(&(-1.0, 1.0)), "{ends:?}");
}

/// A Swiss terminal counts as the IEC terminal it is drawn like wherever code asks for a
/// terminal by its symbol: the function definition, the PE terminal of strips and the
/// class of parts.
#[test]
fn swiss_terminals_stand_for_their_iec_terminals() {
    let prj = openecraft_core::model::Project::default();
    for &&Alias { alias: key, key: iec, .. } in &swiss() {
        assert_eq!(openecraft_core::functions::default_for_symbol(&prj, key).key, openecraft_core::functions::default_for_symbol(&prj, iec).key, "{key}");
        assert_eq!(openecraft_core::letter_codes::class_of_symbol(builtin(key).unwrap()), Some("terminal"), "{key}");
    }
    assert_eq!(openecraft_core::functions::default_for_symbol(&prj, "ch_term_pe").key, "fn.terminal_pe");
    assert!(openecraft_core::strips::is_pe_symbol("ch_term_pe") && openecraft_core::strips::is_pe_symbol("term_pe"));
    assert!(!openecraft_core::strips::is_pe_symbol("ch_term") && !openecraft_core::strips::is_pe_symbol("ch_term_n"));
    assert_eq!(openecraft_core::item_schemes::symbol_set(Category::Ch), "ch");
}

/// Square and round terminals placed one after the other number one strip.
#[test]
fn swiss_terminals_number_the_strip_with_the_iec_ones() {
    use openecraft_core::model::{Page, PageKind, Project};
    let mut prj = Project { pages: vec![Page::new(1, "1", "", PageKind::Schematic)], next_id: 10, ..Default::default() };
    // The strip placed last goes on counting, as in the editor (#743).
    let mut ctx = openecraft_core::ops::PlaceCtx::default();
    let mut place = |key: &str| {
        let s = openecraft_core::ops::new_symbol(&mut prj, 0, &ctx, builtin(key).unwrap(), openecraft_core::geom::p(40.0, 40.0), 0, false);
        ctx.remember(&prj, &s);
        prj.pages[0].symbols.push(s.clone());
        (s.tag, s.label)
    };
    assert_eq!(place("term"), ("-X1".to_string(), "1".to_string()));
    assert_eq!(place("ch_term"), ("-X1".to_string(), "2".to_string()));
    assert_eq!(place("ch_term_4"), ("-X1".to_string(), "3".to_string()));
    assert_eq!(place("ch_term_pe").1, "PE");
    assert_eq!(place("ch_term_n").1, "N");
}
