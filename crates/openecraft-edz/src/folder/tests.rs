use super::*;

#[test]
fn references_only_select_indexed_macros_and_ambiguity_is_reported() {
    let folder = Folder { macros: vec!["catalog/a/test.ema".into(), "catalog/b/test.ema".into()], xml: Vec::new(), pictures: Vec::new(), documents: Vec::new() };
    assert_eq!(folder.resolve("$(MD_MACROS)\\b\\TEST.ema", Path::new("catalog/db.xml")).unwrap(), Path::new("catalog/b/test.ema"));
    assert!(folder.resolve("test.ema", Path::new("catalog/db.xml")).is_err());
    assert!(folder.resolve("../missing.ema", Path::new("catalog/db.xml")).is_err());
}

/// An unpacked EDZ file in a new temporary folder.
fn unpacked(name: &str) -> PathBuf {
    let root = std::env::temp_dir().join(format!("openecraft-edz-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let write = |path: &str, data: &[u8]| {
        let file = root.join(path);
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(file, data).unwrap();
    };
    write(
        "items/partxml/SIE.HMI.part.xml",
        br#"<partsmanagement><part P_ARTICLE_PARTNR="SIE.HMI" P_ARTICLE_HEIGHT="158" P_ARTICLE_WIDTH="214"
            P_ARTICLE_PICTUREFILE="$(MD_IMG)\Siemens\HMI\hmi.png" P_ARTICLE_MACRO="$(MD_MACROS)\Siemens\HMI\hmi_3D.ema" P_ARTICLE_REF_TERMINAL_NAME="SIE.HMI" P_ARTICLE_REF_CONSTRUCTION_NAME="SIE.HMI"/></partsmanagement>"#,
    );
    // Its 3D macro: one body of 214 × 158 × 40 mm.
    let stream = "#,1,1{20,2,16,1>{}{}9,4,0/0/-36,214/0/-36,214/158/4,0/158/4,0,1,84,2,16842751,*,2,0,3,1,4,2,5,0,3,2,5,3,6,2,0,0,0,0,0,0,0,0,0,0,0,0,0}";
    let ema = format!(r#"<EplanPxfRoot><MacroVariant MacroFuncType="10" VariantId="0"><O161 A1="161/1"><Stream Id="62491">{stream}</Stream></O161><O180 A1="180/2" R9="161/1" A2482="0/0/0" A2483="1/0/0" A2484="0/1/0"/></MacroVariant></EplanPxfRoot>"#);
    write("items/macro/Siemens/HMI/hmi_3D.ema", ema.as_bytes());
    write(
        "items/partxml/SIE.HMI.connectionpoints.xml",
        br#"<partsmanagement><terminal P_PART_TERMINAL_NAME="SIE.HMI"><terminalPosition devicetag="X80" name="1" maxcrosssection="1.5" maxwirecount="1" mincrosssection="0.2" xpos="147" ypos="8" ydir="-1"/></terminal></partsmanagement>"#,
    );
    write(
        "items/partxml/SIE.HMI.construction.xml",
        br#"<partsmanagement><construction P_PART_CONSTRUCTION_NAME="SIE.HMI"><drillingPosition dimension1="141" dimension2="197" type="3" xpos="107" ypos="85.5"/></construction></partsmanagement>"#,
    );
    // Another part next to it is not read with the selected one.
    write("items/partxml/SIE.HMI2.part.xml", br#"<partsmanagement><part P_ARTICLE_PARTNR="SIE.HMI2"/></partsmanagement>"#);
    let mut png = std::io::Cursor::new(Vec::new());
    image::RgbaImage::from_pixel(600, 300, image::Rgba([0, 90, 160, 255])).write_to(&mut png, image::ImageFormat::Png).unwrap();
    write("items/picture/Siemens/HMI/hmi.png", &png.into_inner());
    root
}

#[test]
fn a_part_file_of_an_unpacked_edz_is_read_with_its_points_drilling_and_picture() {
    let root = unpacked("read");
    let path = std::path::absolute(root.join("items/partxml/SIE.HMI.part.xml")).unwrap();
    let edz = read_file(&path, &std::fs::read(&path).unwrap()).unwrap();
    assert_eq!(edz.parts.len(), 1);
    let p = &edz.parts[0];
    let x80 = &p.connection_points[0];
    assert_eq!((x80.pin.as_str(), x80.min_cross_section, x80.max_cross_section, x80.max_wires), ("X80.1", 0.2, 1.5, 1));
    assert_eq!(p.mounting_data.cutouts[0].shape, openecraft_parts::Cutout::Rect { w: 197.0, h: 141.0 });
    assert!(!p.picture.is_empty(), "a small copy of the picture");
    assert_eq!(p.model_3d.as_ref().map(|m| m.size()), Some([214.0, 158.0, 40.0]), "from the 3D macro");
    assert_eq!(edz.files.iter().map(|f| (f.name.as_str(), f.kind)).collect::<Vec<_>>(), [("hmi.png", AttachmentKind::Image), ("hmi_3D.ema", AttachmentKind::Other)], "the picture and the 3D macro, as an EDZ file attaches them");
    // The same when the article is picked from the indexed folder.
    let single = index(&root).unwrap().part("SIE.HMI").unwrap();
    assert_eq!(single.parts[0].connection_points, p.connection_points);
    assert_eq!(single.parts[0].mounting_data, p.mounting_data);
    assert_eq!(single.parts[0].picture, p.picture);
    assert_eq!(single.parts[0].model_3d, p.model_3d);
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn further_drilling_patterns_are_found_by_their_names() {
    // A breaker part whose further patterns are in files named after them.
    let root = std::env::temp_dir().join(format!("openecraft-edz-patterns-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    let write = |name: &str, text: &str| std::fs::write(root.join(name), text).unwrap();
    write(
        "ACME.CB.part.xml",
        r#"<partsmanagement><part P_ARTICLE_PARTNR="ACME.CB" P_ARTICLE_WIDTH="90" P_ARTICLE_HEIGHT="150" P_ARTICLE_REF_CONSTRUCTION_NAME="ACME.CB">
            <constructionPosition offsetx="0" offsety="0" pos="1"/><constructionPosition name="CB TURNED" offsetx="0" offsety="0" pos="2"/>
            <constructionPosition name="CB FRONT" offsetx="0" offsety="0" pos="3"/></part></partsmanagement>"#,
    );
    write("ACME.CB.construction.xml", r#"<partsmanagement><construction P_PART_CONSTRUCTION_NAME="ACME.CB"><drillingPosition dimension1="5" type="1" xpos="10" ypos="10"/></construction></partsmanagement>"#);
    write("CB TURNED.xml", r#"<partsmanagement><construction P_PART_CONSTRUCTION_NAME="CB TURNED"><drillingPosition dimension1="5" type="1" xpos="140" ypos="10"/></construction></partsmanagement>"#);
    write("CB FRONT.xml", r#"<partsmanagement><construction P_PART_CONSTRUCTION_NAME="CB FRONT"><drillingPosition dimension1="40" dimension2="50" type="3" xpos="45" ypos="75"/></construction></partsmanagement>"#);
    let path = std::path::absolute(root.join("ACME.CB.part.xml")).unwrap();
    let edz = read_file(&path, &std::fs::read(&path).unwrap()).unwrap();
    let md = &edz.parts[0].mounting_data;
    assert_eq!(md.holes, [[10.0, 140.0]]);
    assert_eq!(md.patterns.iter().map(|p| (p.name.as_str(), p.holes.clone())).collect::<Vec<_>>(), [("CB TURNED", vec![[140.0, 140.0]])]);
    assert_eq!(md.front_cutouts.len(), 1);
    assert_eq!(pattern_refs(r#"<a><constructionPosition name="X 1" pos="2"/><b filename="y"/><constructionPosition pos="1"/><constructionPosition name="" pos="3"/></a>"#), ["X 1"]);
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn a_3d_macro_that_is_not_found_is_reported() {
    let root = std::env::temp_dir().join(format!("openecraft-edz-missing-3d-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    let ema = r#"<EplanPxfRoot Name="Relay" Type="WindowMacro"><MacroVariant MacroFuncType="1" VariantId="0" ReferencePoint="0/0/0"><O4><O26><S31x5 A532="4/0"/></O26></O4></MacroVariant></EplanPxfRoot>"#;
    std::fs::write(root.join("relay.ema"), ema).unwrap();
    let path = std::path::absolute(root.join("parts.xml")).unwrap();
    std::fs::write(
        &path,
        r#"<partsmanagement><part P_ARTICLE_PARTNR="ACME.RELAY" P_ARTICLE_GROUPSYMBOLMACRO="$(MD_MACROS)\ACME\relay.ema" P_ARTICLE_MACRO="$(MD_MACROS)\ACME\Relays\relay_3D.ema"/></partsmanagement>"#,
    )
    .unwrap();
    let missing = serde_json::json!({"source": r"$(MD_MACROS)\ACME\Relays\relay_3D.ema", "error": r"Missing EMA $(MD_MACROS)\ACME\Relays\relay_3D.ema"});
    let edz = read_file(&path, &std::fs::read(&path).unwrap()).unwrap();
    let variants = &edz.parts[0].eplan_variants;
    assert!(variants[0]["symbol"].is_object(), "the 2D macro is read: {variants:?}");
    assert_eq!(variants.last().map(|v| v.as_ref()), Some(&missing));
    let none: openecraft_core::symlib::FrontViews = Box::new(|_| None);
    let facts = crate::report::PartFacts::of(&edz.parts[0], crate::report::Kind::EplanXml, &none);
    assert!(facts.problems.iter().any(|p| matches!(p, crate::report::Problem::Macro { error, .. } if error.contains("relay_3D.ema"))), "{:?}", facts.problems);
    // The same when the part is picked from the indexed folder.
    let single = index(&root).unwrap().part("ACME.RELAY").unwrap();
    assert_eq!(single.parts[0].eplan_variants.last().map(|v| v.as_ref()), Some(&missing));
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn a_part_with_only_a_missing_3d_macro_has_no_representations() {
    let root = std::env::temp_dir().join(format!("openecraft-edz-only-3d-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    let path = std::path::absolute(root.join("parts.xml")).unwrap();
    std::fs::write(&path, r#"<partsmanagement><part P_ARTICLE_PARTNR="ACME.BOX" P_ARTICLE_MACRO="$(MD_MACROS)\ACME\box_3D.ema"/></partsmanagement>"#).unwrap();
    let edz = read_file(&path, &std::fs::read(&path).unwrap()).unwrap();
    let part = &edz.parts[0];
    assert_eq!(part.eplan_variants.len(), 1, "the missing 3D macro is noted: {:?}", part.eplan_variants);
    assert!(!part.has_eplan_representations());
    // A project copy with representations of an earlier import keeps them.
    let mut prj = openecraft_core::model::Project::default();
    let symbol = serde_json::json!({"symbol": {"key": "user:ema:acme:1:0"}});
    let mut old = openecraft_parts::Part { number: "ACME.BOX".into(), ..Default::default() };
    old.eplan_variants.push(symbol.into());
    prj.parts.push(old);
    assert!(openecraft_core::parts::refresh_in_project(&mut prj, part));
    assert!(prj.parts[0].has_eplan_representations());
    assert_eq!(prj.parts[0].eplan_variants.len(), 2);
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn a_catalog_above_the_macros_finds_them_by_their_path() {
    let root = std::env::temp_dir().join(format!("openecraft-edz-above-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let group = root.join("Vendor/Embedded PC");
    std::fs::create_dir_all(group.join("CX2xxx")).unwrap();
    let ema = r#"<EplanPxfRoot Name="CX2033" Type="WindowMacro"><MacroVariant MacroFuncType="1" VariantId="0" ReferencePoint="0/0/0"><ESymLib ID="0" Name="SPECIAL"/><O4><O26>
        <O17 A1261="0" A1262="13" A1263="0" A1381="300" A1382="1" A1383="4" A185="1" A186="U1+"><S61x183 A1061="1"/><P11 P20405="INT" P20407="Value"/></O17></O26></O4></MacroVariant></EplanPxfRoot>"#;
    std::fs::write(group.join("CX2xxx/CX2033.ema"), ema).unwrap();
    std::fs::write(group.join("CX2xxx/cx2033.png"), b"PNG").unwrap();
    // A catalog of the whole group next to the folder of the macro; letter case differs.
    let path = group.join("CX_Article_Data.xml");
    std::fs::write(
        &path,
        r#"<partsmanagement><part P_ARTICLE_PARTNR="V.CX2033" P_ARTICLE_GROUPSYMBOLMACRO="$(MD_MACROS)\Vendor\Embedded PC\cx2XXX\CX2033.ema" P_ARTICLE_PICTUREFILE="$(MD_IMG)\Vendor\Embedded PC\CX2xxx\cx2033.png"/></partsmanagement>"#,
    )
    .unwrap();
    let path = std::path::absolute(path).unwrap();
    let article = Article::new(&path, &std::fs::read(&path).unwrap()).unwrap();
    let edz = article.load(&[0], &[]).unwrap();
    let part = &edz.parts[0];
    assert!(part.eplan_variants.iter().all(|v| v.get("error").is_none()), "{:?}", part.eplan_variants);
    assert!(!part.eplan_variants.is_empty(), "the macro is decoded");
    let mut names: Vec<_> = edz.files.iter().map(|f| f.name.as_str()).collect();
    names.sort();
    assert_eq!(names, ["CX2033.ema", "cx2033.png"]);
    // A reference out of the folders is not followed.
    assert_eq!(below(&group, r"$(MD_MACROS)\..\CX2xxx\CX2033.ema", "$(md_macros)/", &["ema"], &mut Listings::default()), None);
    assert_eq!(below(&group, r"$(MD_MACROS)\Vendor\Embedded PC\CX2xxx\cx2033.png", "$(md_macros)/", &["ema"], &mut Listings::default()), None);
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn macros_of_the_same_name_in_folders_below_stay_apart() {
    let root = std::env::temp_dir().join(format!("openecraft-edz-same-name-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let group = root.join("Vendor/Group");
    let ema = |pin: &str| {
        format!(
            r#"<EplanPxfRoot Name="Foo" Type="WindowMacro"><MacroVariant MacroFuncType="1" VariantId="0" ReferencePoint="0/0/0"><ESymLib ID="0" Name="SPECIAL"/><O4><O26>
        <O17 A1261="0" A1262="13" A1263="0" A1381="300" A1382="1" A1383="4" A185="1" A186="{pin}"><S61x183 A1061="1"/><P11 P20405="INT" P20407="Value"/></O17></O26></O4></MacroVariant></EplanPxfRoot>"#
        )
    };
    for (folder, pin) in [("A", "PIN_A"), ("B", "PIN_B")] {
        std::fs::create_dir_all(group.join(folder)).unwrap();
        std::fs::write(group.join(folder).join("Foo.ema"), ema(pin)).unwrap();
    }
    let path = group.join("Group_Article_Data.xml");
    std::fs::write(
        &path,
        r#"<partsmanagement><part P_ARTICLE_PARTNR="P.A" P_ARTICLE_GROUPSYMBOLMACRO="$(MD_MACROS)\Vendor\Group\A\Foo.ema"/><part P_ARTICLE_PARTNR="P.B" P_ARTICLE_GROUPSYMBOLMACRO="$(MD_MACROS)\Vendor\Group\B\Foo.ema"/></partsmanagement>"#,
    )
    .unwrap();
    let path = std::path::absolute(path).unwrap();
    let article = Article::new(&path, &std::fs::read(&path).unwrap()).unwrap();
    let edz = article.load(&[0, 1], &[]).unwrap();
    for (part, pin) in edz.parts.iter().zip(["PIN_A", "PIN_B"]) {
        let variants = serde_json::to_string(&part.eplan_variants).unwrap();
        assert!(variants.contains(pin), "{}: {variants}", part.number);
    }
    let data: Vec<_> = edz.files.iter().map(|f| String::from_utf8_lossy(&f.data).contains("PIN_A")).collect();
    assert_eq!(data, [true, false]);
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn a_reference_beside_or_above_the_catalog_is_not_followed() {
    let root = std::env::temp_dir().join(format!("openecraft-edz-outside-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let group = root.join("Vendor/Group");
    std::fs::create_dir_all(&group).unwrap();
    std::fs::create_dir_all(root.join("Pictures")).unwrap();
    std::fs::create_dir_all(root.join("Vendor/Other")).unwrap();
    std::fs::write(root.join("Pictures/private.png"), b"PNG").unwrap();
    std::fs::write(root.join("Vendor/Other/x.ema"), b"<EplanPxfRoot/>").unwrap();
    assert_eq!(below(&group, r"$(MD_IMG)\Pictures\private.png", "$(md_img)/", &["png"], &mut Listings::default()), None);
    assert_eq!(below(&group, r"$(MD_MACROS)\Vendor\Other\x.ema", "$(md_macros)/", &["ema"], &mut Listings::default()), None);
    // An absolute path in the reference, with a drive letter on Windows.
    let absolute = std::path::absolute(root.join("Pictures/private.png")).unwrap().to_string_lossy().replace('/', r"\");
    let reference = format!(r"$(MD_IMG)\{}", absolute.trim_start_matches('\\'));
    assert_eq!(below(&group, &reference, "$(md_img)/", &["png"], &mut Listings::default()), None, "{reference}");
    // Whether a drive escapes depends on the current folder of the drive, so the rule is
    // checked by itself too.
    for name in ["", ".", "..", "/"] {
        assert!(!plain(name), "{name:?}");
    }
    if cfg!(windows) {
        for name in ["C:", "c:", r"\\?\C:", "C:Users"] {
            assert!(!plain(name), "{name:?}");
        }
    }
    assert!(plain("CX2xxx") && plain("Embedded PC") && plain("CX2033.ema"));
    let path = group.join("Group_Article_Data.xml");
    let xml = format!(
        r#"<partsmanagement><part P_ARTICLE_PARTNR="P.1" P_ARTICLE_PICTUREFILE="$(MD_IMG)\Pictures\private.png"/><part P_ARTICLE_PARTNR="P.2" P_ARTICLE_PICTUREFILE="{reference}"/></partsmanagement>"#
    );
    std::fs::write(&path, xml).unwrap();
    let path = std::path::absolute(path).unwrap();
    let edz = read_file(&path, &std::fs::read(&path).unwrap()).unwrap();
    assert!(edz.files.is_empty(), "{:?}", edz.files.iter().map(|f| &f.name).collect::<Vec<_>>());
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn a_macro_shared_by_several_numbers_is_read_once_across_loads() {
    let root = std::env::temp_dir().join(format!("openecraft-edz-shared-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    let ema = r#"<EplanPxfRoot Name="Family" Type="WindowMacro"><MacroVariant MacroFuncType="1" VariantId="0" ReferencePoint="0/0/0"><ESymLib ID="0" Name="SPECIAL"/><O4><O26>
        <O17 A1261="0" A1262="13" A1263="0" A1381="300" A1382="1" A1383="4" A185="1" A186="U1+"><S61x183 A1061="1"/><P11 P20405="INT" P20407="Value"/></O17></O26></O4></MacroVariant></EplanPxfRoot>"#;
    std::fs::write(root.join("Family.ema"), ema).unwrap();
    let path = root.join("Family_Article_Data.xml");
    std::fs::write(
        &path,
        r#"<partsmanagement><part P_ARTICLE_PARTNR="F.1" P_ARTICLE_GROUPSYMBOLMACRO="$(MD_MACROS)\Family.ema"/><part P_ARTICLE_PARTNR="F.2" P_ARTICLE_GROUPSYMBOLMACRO="$(MD_MACROS)\Family.ema"/></partsmanagement>"#,
    )
    .unwrap();
    let path = std::path::absolute(path).unwrap();
    let article = Article::new(&path, &std::fs::read(&path).unwrap()).unwrap();
    let first = article.load(&[0], &[]).unwrap();
    // The second number gets the macro decoded for the first, not read again.
    std::fs::remove_file(root.join("Family.ema")).unwrap();
    let second = article.load(&[1], &[]).unwrap();
    assert!(!second.parts[0].eplan_variants.is_empty());
    assert_eq!(second.parts[0].eplan_variants, first.parts[0].eplan_variants);
    assert_eq!(second.files[0].data, first.files[0].data);
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn each_folder_is_listed_once_for_many_references() {
    let root = std::env::temp_dir().join(format!("openecraft-edz-listings-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let group = root.join("Vendor/Group");
    for folder in ["A", "B"] {
        std::fs::create_dir_all(group.join(folder)).unwrap();
    }
    std::fs::write(group.join("A/Foo.ema"), b"<EplanPxfRoot/>").unwrap();
    let mut listings = Listings::default();
    // Many references through the same folders, most to files that are not there.
    for i in 0..200 {
        let folder = if i % 2 == 0 { "A" } else { "B" };
        assert_eq!(below(&group, &format!(r"$(MD_MACROS)\Vendor\Group\{folder}\missing{i}.ema"), "$(md_macros)/", &["ema"], &mut listings), None);
    }
    // Found by its path in another case, with the names it has.
    let found = below(&group, r"$(MD_MACROS)\Vendor\Group\a\FOO.EMA", "$(md_macros)/", &["ema"], &mut listings);
    assert_eq!(found, Some(group.join("A").join("Foo.ema")));
    assert_eq!(below(&group, r"$(MD_MACROS)\A\Foo.ema", "$(md_macros)/", &["ema"], &mut listings), found);
    // The catalog's folder and A and B, once each.
    assert_eq!(listings.listed, 3);
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn a_folder_is_found_in_another_case_beyond_ascii() {
    let root = std::env::temp_dir().join(format!("openecraft-edz-case-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join("Würth")).unwrap();
    std::fs::write(root.join("Würth").join("Klemme.ema"), b"<EplanPxfRoot/>").unwrap();
    let found = below(&root, r"$(MD_MACROS)\WÜRTH\KLEMME.ema", "$(md_macros)/", &["ema"], &mut Listings::default());
    assert_eq!(found, Some(root.join("Würth").join("Klemme.ema")));
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn the_kept_macros_follow_the_reference_and_the_mappings() {
    let root = std::env::temp_dir().join(format!("openecraft-edz-identity-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    let ema = r#"<EplanPxfRoot Name="Family" Type="WindowMacro"><MacroVariant MacroFuncType="1" VariantId="0" ReferencePoint="0/0/0"><ESymLib ID="0" Name="SPECIAL"/><O4><O26>
        <O17 A1261="0" A1262="13" A1263="0" A1381="300" A1382="1" A1383="4" A185="1" A186="U1+"><S61x183 A1061="1"/><P11 P20405="INT" P20407="Value"/></O17></O26></O4></MacroVariant></EplanPxfRoot>"#;
    std::fs::write(root.join("Family.ema"), ema).unwrap();
    let path = root.join("Family_Article_Data.xml");
    // Two references to the one file.
    std::fs::write(
        &path,
        r#"<partsmanagement><part P_ARTICLE_PARTNR="F.1" P_ARTICLE_GROUPSYMBOLMACRO="$(MD_MACROS)\Family.ema"/><part P_ARTICLE_PARTNR="F.2" P_ARTICLE_GROUPSYMBOLMACRO="$(MD_MACROS)\Vendor\Family.ema"/><part P_ARTICLE_PARTNR="F.3" P_ARTICLE_GROUPSYMBOLMACRO="$(MD_MACROS)\Family.ema"/></partsmanagement>"#,
    )
    .unwrap();
    let path = std::path::absolute(path).unwrap();
    let article = Article::new(&path, &std::fs::read(&path).unwrap()).unwrap();
    let key = |edz: &Edz| edz.parts[0].eplan_variants[0]["symbol"]["key"].as_str().unwrap().to_owned();
    let first = key(&article.load(&[0], &[]).unwrap());
    let second = key(&article.load(&[1], &[]).unwrap());
    assert!(first.starts_with("user:ema:$(md_macros)/family.ema:"), "{first}");
    assert!(second.starts_with("user:ema:$(md_macros)/vendor/family.ema:"), "{second}");
    // Other mappings decode the macro again instead of taking the kept one.
    std::fs::remove_file(root.join("Family.ema")).unwrap();
    assert_eq!(key(&article.load(&[2], &[]).unwrap()), first);
    let mapping = openecraft_core::symlib::UserSymbol { key: "mapped".into(), ..Default::default() };
    // The macro is gone: the part notes it, the others of a catalog are still read.
    let again = article.load(&[2], &[mapping]).unwrap();
    assert!(again.parts[0].eplan_variants[0]["error"].as_str().is_some_and(|e| !e.is_empty()));
    assert!(again.files.is_empty());
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn a_window_macro_named_ems_is_found_in_an_unpacked_edz() {
    let root = std::env::temp_dir().join(format!("openecraft-edz-ems-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let part = root.join("items/partxml/FES.8143163.part.xml");
    let ems = root.join("items/macro/Festo/CMMT-AS-C2-3A-MP-S1.ems");
    for dir in [part.parent().unwrap(), ems.parent().unwrap()] {
        std::fs::create_dir_all(dir).unwrap();
    }
    std::fs::write(&part, br#"<partsmanagement><part P_ARTICLE_PARTNR="FES.8143163" P_ARTICLE_GROUPSYMBOLMACRO="$(MD_MACROS)\Festo\CMMT-AS-C2-3A-MP-S1.ems"/></partsmanagement>"#).unwrap();
    std::fs::write(
        &ems,
        br#"<EplanPxfRoot Name="CMMT-AS-C2-3A-MP-S1" Type="WindowMacro"><MacroVariant MacroFuncType="1" VariantId="0" ReferencePoint="0/0/0"><ESymLib ID="0" Name="SPECIAL"/><O4><O26>
        <O17 A1261="0" A1262="13" A1263="0" A1381="300" A1382="1" A1383="1" A185="1" A194="X9A"><S61x183 A1061="1"/></O17></O26></O4></MacroVariant></EplanPxfRoot>"#,
    )
    .unwrap();
    let path = std::path::absolute(&part).unwrap();
    let edz = read_file(&path, &std::fs::read(&path).unwrap()).unwrap();
    assert!(edz.parts[0].eplan_variants.iter().any(|v| v["symbol"].is_object()), "{:?}", edz.parts[0].eplan_variants);
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn a_further_variant_is_picked_by_its_number_whole_with_its_picture_and_accessory_list() {
    let root = std::env::temp_dir().join(format!("openecraft-edz-variants-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    let write = |name: &str, data: &[u8]| std::fs::write(root.join(name), data).unwrap();
    write(
        "ACME.K1.part.xml",
        br#"<partsmanagement><part P_ARTICLE_PARTNR="ACME.K1" P_ARTICLE_DESCR1="Contactor" P_ARTICLE_MANUFACTURER="ACME" P_ARTICLE_WIDTH="45">
            <accessoryposition partnr="ACME.SET" necessary="1" pos="1"/>
            <variant P_ARTICLE_VARIANT="1" P_ARTICLE_PICTUREFILE="$(MD_IMG)\k1.png"/>
            <variant P_ARTICLE_VARIANT="2" P_ARTICLE_VOLTAGE="230 V" P_ARTICLE_PICTUREFILE="$(MD_IMG)\k1-v2.png"/></part></partsmanagement>"#,
    );
    // The accessory list in a file of its own, named after it.
    write("ACME.SET.xml", br#"<partsmanagement><accessorylist P_PART_ACCESSORYLIST_NAME="ACME.SET" P_ARTICLEACCESSORYLIST_INSERT_COMPLETE="1"><accessorylistposition partnr="ACME.CLIP" pos="1"/></accessorylist></partsmanagement>"#);
    for (name, colour) in [("k1.png", [0, 90, 160, 255]), ("k1-v2.png", [200, 20, 20, 255])] {
        let mut png = std::io::Cursor::new(Vec::new());
        image::RgbaImage::from_pixel(60, 30, image::Rgba(colour)).write_to(&mut png, image::ImageFormat::Png).unwrap();
        write(name, &png.into_inner());
    }
    let path = std::path::absolute(root.join("ACME.K1.part.xml")).unwrap();
    let edz = read_file(&path, &std::fs::read(&path).unwrap()).unwrap();
    assert_eq!(edz.parts.iter().map(|p| p.number.as_str()).collect::<Vec<_>>(), ["ACME.K1", "ACME.K1-V2"]);
    assert_eq!(edz.parts[0].required_accessories, ["ACME.CLIP"], "the list, not its name as a part number");
    let single = index(&root).unwrap().part("ACME.K1-V2").unwrap();
    let v2 = &single.parts[0];
    // Picked alone, the variant is whole: it needs no base part.
    assert_eq!((v2.number.as_str(), v2.description.as_str(), v2.manufacturer.as_str(), v2.width, v2.voltage.as_str(), v2.variant_of.as_str()), ("ACME.K1-V2", "Contactor", "ACME", 45.0, "230 V", ""));
    assert_eq!(v2.required_accessories, ["ACME.CLIP"]);
    assert!(!v2.picture.is_empty() && v2.picture != edz.parts[0].picture, "its own picture");
    assert_eq!(edz.parts[1].picture, v2.picture);
    std::fs::remove_dir_all(root).unwrap();
}
