use super::*;
use crate::geom::p;

#[test]
fn a_project_measures_in_millimetres_until_it_adopts_the_us_conventions() {
    let mut prj = Project::default();
    assert!(!inches(&prj));
    assert_eq!(dimension_units(&prj, 1.0), (1.0, "", 0));
    adopt(&mut prj).unwrap();
    assert!(inches(&prj));
    let (per_mm, unit, decimals) = dimension_units(&prj, 1.0);
    assert!((per_mm * INCH - 1.0).abs() < 1e-6);
    assert_eq!((unit, decimals), ("in", 2));
    assert_eq!(prj.standards.order, ["nfpa"]);
    assert_eq!(properties::get(&prj, &Object::Project, "project.standard"), "NFPA");
    adopt(&mut prj).unwrap();
    assert_eq!(prj.standards.order, ["nfpa"], "taken up once");
}

#[test]
fn the_ladder_frame_numbers_its_rungs_after_the_page() {
    let mut prj = Project::default();
    adopt(&mut prj).unwrap();
    prj.pages[0].name = "20".into();
    let f = crate::frame::of_page(&prj, 0);
    assert_eq!((f.paper, f.column_count(), f.row_count()), (crate::frame::Paper::Tabloid, 2, 30));
    let (x0, x1) = (f.column_centre(0), f.column_centre(1));
    let (top, bottom) = (f.row_centre(0), f.row_centre(29));
    assert_eq!(f.rung("20", p(x0, top)).as_deref(), Some("2001"));
    assert_eq!(f.rung("20", p(x0, bottom)).as_deref(), Some("2030"));
    assert_eq!(f.rung("20", p(x1, top)).as_deref(), Some("2031"));
    assert_eq!(f.rung("20", p(x1, bottom)).as_deref(), Some("2060"));
    assert_eq!(crate::frame::column_range(&prj, 0), ("2001".to_string(), "2060".to_string()));
    // A cross reference names the rung alone: it names the page too.
    assert_eq!(crate::frame::reference(&prj, 0, p(x1, top)), format!("{}2031", prj.xref.prefix));
    assert_eq!(crate::frame::column_of(&prj, 0, p(x0, bottom)), "2030");
    let zero = crate::frame::PlotFrame { ladder: Some(crate::frame::Ladder { first: 0, page_prefix: false }), ..f.clone() };
    assert_eq!(zero.rung("20", p(x1, top)).as_deref(), Some("30"));
    assert_eq!(crate::frame::of_page(&Project::default(), 0).rung("1", p(x0, top)), None, "other frames have columns");
}
