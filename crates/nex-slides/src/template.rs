//! The package behind a new presentation.

use std::fmt::Write as _;

use nex_core::xml::DECLARATION;
use nex_core::{MediaStore, Package, Result};

use crate::model::Deck;
use crate::read::read_pptx;

const NS: &str = "xmlns:a=\"http://schemas.openxmlformats.org/drawingml/2006/main\" \
                  xmlns:r=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships\" \
                  xmlns:p=\"http://schemas.openxmlformats.org/presentationml/2006/main\"";
const REL: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
const RELS_NS: &str = "http://schemas.openxmlformats.org/package/2006/relationships";
const TYPE: &str = "application/vnd.openxmlformats-officedocument";

/// A new presentation without slides, read through the normal reader so both paths behave alike.
pub fn blank() -> Result<Deck> {
    Ok(read_pptx(&package()?, &mut MediaStore::default())?.0)
}

/// `(name, type, slide background, shapes)`. Positions are points.
type Sketch = (&'static str, &'static str, &'static str, Vec<String>);

pub fn package() -> Result<Package> {
    let layouts = layouts();
    let mut parts: Vec<(String, String)> = Vec::new();
    let mut overrides = String::new();
    let mut add = |name: &str, kind: &str, xml: String| {
        if !kind.is_empty() {
            let _ = write!(
                overrides,
                "<Override PartName=\"/{name}\" ContentType=\"{TYPE}.{kind}+xml\"/>"
            );
        }
        parts.push((name.into(), format!("{DECLARATION}{xml}")));
    };
    add(
        "ppt/presentation.xml",
        "presentationml.presentation.main",
        format!(
            "<p:presentation {NS}><p:sldMasterIdLst><p:sldMasterId id=\"2147483648\" r:id=\"rId1\"/></p:sldMasterIdLst>\
             <p:sldIdLst/><p:sldSz cx=\"12192000\" cy=\"6858000\"/><p:notesSz cx=\"6858000\" cy=\"9144000\"/>\
             <p:defaultTextStyle><a:defPPr><a:defRPr lang=\"en-US\"/></a:defPPr>{}</p:defaultTextStyle></p:presentation>",
            levels(&[18.0; 9], |n| (n * 36, 0), "", "tx1", "+mn", 0)
        ),
    );
    add(
        "ppt/_rels/presentation.xml.rels",
        "",
        rels(&[
            ("slideMaster", "slideMasters/slideMaster1.xml".into()),
            ("theme", "theme/theme1.xml".into()),
            ("presProps", "presProps.xml".into()),
            ("tableStyles", "tableStyles.xml".into()),
        ]),
    );
    add(
        "ppt/presProps.xml",
        "presentationml.presProps",
        format!("<p:presentationPr {NS}/>"),
    );
    add(
        "ppt/tableStyles.xml",
        "presentationml.tableStyles",
        "<a:tblStyleLst xmlns:a=\"http://schemas.openxmlformats.org/drawingml/2006/main\" def=\"{5C22544A-7EE6-4342-B048-85BDC9FD1C3A}\"/>".into(),
    );
    add("ppt/theme/theme1.xml", "theme", theme());
    let ids: String = (0..layouts.len())
        .map(|i| {
            format!(
                "<p:sldLayoutId id=\"{}\" r:id=\"rId{}\"/>",
                2_147_483_649_u32 + i as u32,
                i + 1
            )
        })
        .collect();
    add(
        "ppt/slideMasters/slideMaster1.xml",
        "presentationml.slideMaster",
        master(&ids),
    );
    let mut targets: Vec<(&str, String)> = (1..=layouts.len())
        .map(|i| ("slideLayout", format!("../slideLayouts/slideLayout{i}.xml")))
        .collect();
    targets.push(("theme", "../theme/theme1.xml".into()));
    add(
        "ppt/slideMasters/_rels/slideMaster1.xml.rels",
        "",
        rels(&targets),
    );
    for (i, (name, kind, background, shapes)) in layouts.iter().enumerate() {
        add(
            &format!("ppt/slideLayouts/slideLayout{}.xml", i + 1),
            "presentationml.slideLayout",
            format!(
                "<p:sldLayout {NS} type=\"{kind}\" preserve=\"1\"><p:cSld name=\"{name}\">{background}{}</p:cSld>\
                 <p:clrMapOvr><a:masterClrMapping/></p:clrMapOvr></p:sldLayout>",
                tree(&shapes.concat())
            ),
        );
        add(
            &format!("ppt/slideLayouts/_rels/slideLayout{}.xml.rels", i + 1),
            "",
            rels(&[("slideMaster", "../slideMasters/slideMaster1.xml".into())]),
        );
    }
    let types = format!(
        "{DECLARATION}<Types xmlns=\"http://schemas.openxmlformats.org/package/2006/content-types\">\
         <Default Extension=\"rels\" ContentType=\"application/vnd.openxmlformats-package.relationships+xml\"/>\
         <Default Extension=\"xml\" ContentType=\"application/xml\"/>{overrides}</Types>"
    );
    let main = format!(
        "{DECLARATION}{}",
        rels(&[("officeDocument", "ppt/presentation.xml".into())])
    );
    let mut all: Vec<(&str, &[u8])> = vec![
        ("[Content_Types].xml", types.as_bytes()),
        ("_rels/.rels", main.as_bytes()),
    ];
    all.extend(parts.iter().map(|(n, x)| (n.as_str(), x.as_bytes())));
    Package::from_parts(&all)
}

fn rels(list: &[(&str, String)]) -> String {
    let items: String = list
        .iter()
        .enumerate()
        .map(|(i, (kind, target))| {
            format!(
                "<Relationship Id=\"rId{}\" Type=\"{REL}/{kind}\" Target=\"{target}\"/>",
                i + 1
            )
        })
        .collect();
    format!("<Relationships xmlns=\"{RELS_NS}\">{items}</Relationships>")
}

fn tree(shapes: &str) -> String {
    format!(
        "<p:spTree><p:nvGrpSpPr><p:cNvPr id=\"1\" name=\"\"/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr/>{shapes}</p:spTree>"
    )
}

/// `place` gives margin and hanging indent of each level in points.
fn levels(
    sizes: &[f64; 9],
    place: impl Fn(i32) -> (i32, i32),
    bullet: &str,
    color: &str,
    font: &str,
    before: i32,
) -> String {
    let mut out = String::new();
    for (i, size) in sizes.iter().enumerate() {
        let (margin, indent) = place(i as i32);
        let n = i + 1;
        let _ = write!(
            out,
            "<a:lvl{n}pPr marL=\"{}\" indent=\"{}\" algn=\"l\"><a:lnSpc><a:spcPct val=\"{}\"/></a:lnSpc>\
             <a:spcBef><a:spcPts val=\"{}\"/></a:spcBef>{bullet}\
             <a:defRPr sz=\"{}\" kern=\"1200\"><a:solidFill><a:schemeClr val=\"{color}\"/></a:solidFill>\
             <a:latin typeface=\"{font}-lt\"/><a:ea typeface=\"{font}-ea\"/><a:cs typeface=\"{font}-cs\"/></a:defRPr></a:lvl{n}pPr>",
            margin * 12_700,
            indent * 12_700,
            if before > 0 { 95_000 } else { 100_000 },
            before * 100,
            (size * 100.0) as i32,
        );
    }
    out
}

/// A placeholder. `extra` goes into its list style, and `anchor` is `t`, `ctr` or `b`.
fn holder(
    id: u32,
    name: &str,
    ph: &str,
    place: Option<[i32; 4]>,
    anchor: &str,
    extra: &str,
    text: &str,
) -> String {
    let place = place.map_or_else(String::new, |[x, y, w, h]| {
        format!(
            "<a:xfrm><a:off x=\"{}\" y=\"{}\"/><a:ext cx=\"{}\" cy=\"{}\"/></a:xfrm>",
            x * 12_700,
            y * 12_700,
            w * 12_700,
            h * 12_700
        )
    });
    let anchor = if anchor.is_empty() {
        "<a:bodyPr/>".to_owned()
    } else {
        format!("<a:bodyPr anchor=\"{anchor}\"><a:normAutofit/></a:bodyPr>")
    };
    format!(
        "<p:sp><p:nvSpPr><p:cNvPr id=\"{id}\" name=\"{name}\"/><p:cNvSpPr><a:spLocks noGrp=\"1\"/></p:cNvSpPr>\
         <p:nvPr><p:ph {ph}/></p:nvPr></p:nvSpPr><p:spPr>{place}</p:spPr>\
         <p:txBody>{anchor}<a:lstStyle>{extra}</a:lstStyle>{text}</p:txBody></p:sp>"
    )
}

fn words(text: &str) -> String {
    format!("<a:p><a:r><a:rPr lang=\"en-US\"/><a:t>{text}</a:t></a:r></a:p>")
}

fn footers(first_id: u32, place: bool) -> String {
    let number = "<a:p><a:fld id=\"{B6F15528-21DE-4FAA-801E-634DDDAF4B2B}\" type=\"slidenum\"><a:rPr lang=\"en-US\"/><a:t>‹#›</a:t></a:fld></a:p>";
    let size = |align: &str| {
        if place {
            format!(
                "<a:lvl1pPr algn=\"{align}\"><a:defRPr sz=\"1100\"><a:solidFill><a:schemeClr val=\"tx1\"><a:lumMod val=\"65000\"/><a:lumOff val=\"35000\"/></a:schemeClr></a:solidFill></a:defRPr></a:lvl1pPr>"
            )
        } else {
            String::new()
        }
    };
    let anchor = if place { "ctr" } else { "" };
    [
        (
            "Date",
            "type=\"dt\" sz=\"half\" idx=\"10\"",
            [48, 500, 216, 28],
            "l",
            "<a:p/>",
        ),
        (
            "Footer",
            "type=\"ftr\" sz=\"quarter\" idx=\"11\"",
            [318, 500, 324, 28],
            "ctr",
            "<a:p/>",
        ),
        (
            "Slide number",
            "type=\"sldNum\" sz=\"quarter\" idx=\"12\"",
            [696, 500, 216, 28],
            "r",
            number,
        ),
    ]
    .iter()
    .enumerate()
    .map(|(i, (name, ph, at, align, text))| {
        holder(
            first_id + i as u32,
            name,
            ph,
            place.then_some(*at),
            anchor,
            &size(align),
            text,
        )
    })
    .collect()
}

fn master(ids: &str) -> String {
    let title = holder(
        2,
        "Title",
        "type=\"title\"",
        Some([48, 28, 864, 72]),
        "ctr",
        "",
        &words("Click to add a title"),
    );
    let body = holder(
        3,
        "Text",
        "type=\"body\" idx=\"1\"",
        Some([48, 118, 864, 366]),
        "t",
        "",
        &words("Click to add text"),
    );
    let bullet = "<a:buFont typeface=\"Arial\"/><a:buChar char=\"•\"/>";
    format!(
        "<p:sldMaster {NS}><p:cSld><p:bg><p:bgPr><a:solidFill><a:schemeClr val=\"bg1\"/></a:solidFill><a:effectLst/></p:bgPr></p:bg>{}</p:cSld>\
         <p:clrMap bg1=\"lt1\" tx1=\"dk1\" bg2=\"lt2\" tx2=\"dk2\" accent1=\"accent1\" accent2=\"accent2\" accent3=\"accent3\" accent4=\"accent4\" accent5=\"accent5\" accent6=\"accent6\" hlink=\"hlink\" folHlink=\"folHlink\"/>\
         <p:sldLayoutIdLst>{ids}</p:sldLayoutIdLst>\
         <p:txStyles><p:titleStyle>{}</p:titleStyle><p:bodyStyle>{}</p:bodyStyle><p:otherStyle>{}</p:otherStyle></p:txStyles></p:sldMaster>",
        tree(&(title + &body + &footers(4, true))),
        levels(&[34.0; 9], |_| (0, 0), "<a:buNone/>", "tx1", "+mj", 0),
        levels(
            &[24.0, 20.0, 18.0, 16.0, 16.0, 16.0, 16.0, 16.0, 16.0],
            |n| (18 + n * 32, -18),
            bullet,
            "tx1",
            "+mn",
            9
        ),
        levels(&[18.0; 9], |n| (n * 36, 0), "", "tx1", "+mn", 0),
    )
}

fn layouts() -> Vec<Sketch> {
    let title = || {
        holder(
            2,
            "Title",
            "type=\"title\"",
            None,
            "",
            "",
            &words("Click to add a title"),
        )
    };
    let content = |id: u32, idx: u32, place: Option<[i32; 4]>| {
        holder(
            id,
            "Content",
            &format!("idx=\"{idx}\""),
            place,
            "",
            "",
            &words("Click to add text"),
        )
    };
    let plain = |size: i32, color: &str| {
        format!(
            "<a:lvl1pPr marL=\"0\" indent=\"0\"><a:buNone/><a:defRPr sz=\"{}\"><a:solidFill><a:schemeClr val=\"{color}\"/></a:solidFill></a:defRPr></a:lvl1pPr>",
            size * 100
        )
    };
    let bar = |id: u32, y: i32, color: &str| {
        format!(
            "<p:sp><p:nvSpPr><p:cNvPr id=\"{id}\" name=\"Accent\"/><p:cNvSpPr/><p:nvPr userDrawn=\"1\"/></p:nvSpPr><p:spPr>\
             <a:xfrm><a:off x=\"{}\" y=\"{}\"/><a:ext cx=\"{}\" cy=\"{}\"/></a:xfrm><a:prstGeom prst=\"rect\"><a:avLst/></a:prstGeom>\
             <a:solidFill><a:schemeClr val=\"{color}\"/></a:solidFill><a:ln><a:noFill/></a:ln></p:spPr></p:sp>",
            87 * 12_700,
            y * 12_700,
            64 * 12_700,
            4 * 12_700
        )
    };
    let dark = "<p:bg><p:bgPr><a:solidFill><a:schemeClr val=\"tx2\"/></a:solidFill><a:effectLst/></p:bgPr></p:bg>";
    vec![
        (
            "Title slide",
            "title",
            "",
            vec![
                bar(9, 300, "accent1"),
                holder(
                    2,
                    "Title",
                    "type=\"ctrTitle\"",
                    Some([80, 140, 800, 150]),
                    "b",
                    "<a:lvl1pPr><a:defRPr sz=\"5400\"/></a:lvl1pPr>",
                    &words("Click to add a title"),
                ),
                holder(
                    3,
                    "Subtitle",
                    "type=\"subTitle\" idx=\"1\"",
                    Some([80, 314, 800, 80]),
                    "t",
                    &plain(24, "tx2"),
                    &words("Click to add a subtitle"),
                ),
                footers(4, false),
            ],
        ),
        (
            "Title and content",
            "obj",
            "",
            vec![title(), content(3, 1, None), footers(4, false)],
        ),
        (
            "Section",
            "secHead",
            dark,
            vec![
                bar(9, 300, "accent2"),
                holder(
                    2,
                    "Title",
                    "type=\"title\"",
                    Some([80, 170, 800, 120]),
                    "b",
                    &plain(44, "bg1"),
                    &words("Click to add a title"),
                ),
                holder(
                    3,
                    "Text",
                    "type=\"body\" idx=\"1\"",
                    Some([80, 314, 800, 80]),
                    "t",
                    &plain(20, "bg2"),
                    &words("Click to add text"),
                ),
            ],
        ),
        (
            "Two contents",
            "twoObj",
            "",
            vec![
                title(),
                content(3, 1, Some([48, 118, 420, 366])),
                content(4, 2, Some([492, 118, 420, 366])),
                footers(5, false),
            ],
        ),
        (
            "Title only",
            "titleOnly",
            "",
            vec![title(), footers(4, false)],
        ),
        ("Blank", "blank", "", vec![footers(2, false)]),
    ]
}

fn theme() -> String {
    let colors: String = [
        ("dk1", "1F2430"),
        ("lt1", "FFFFFF"),
        ("dk2", "1E3A5F"),
        ("lt2", "EEF2F7"),
        ("accent1", "257DE0"),
        ("accent2", "F47230"),
        ("accent3", "00B894"),
        ("accent4", "F2A600"),
        ("accent5", "EE7FAC"),
        ("accent6", "6A4CE2"),
        ("hlink", "1D63C4"),
        ("folHlink", "6A4CE2"),
    ]
    .iter()
    .map(|(n, c)| format!("<a:{n}><a:srgbClr val=\"{c}\"/></a:{n}>"))
    .collect();
    let font = |name: &str, font: &str| {
        format!(
            "<a:{name}><a:latin typeface=\"{font}\"/><a:ea typeface=\"\"/><a:cs typeface=\"\"/></a:{name}>"
        )
    };
    let solid = "<a:solidFill><a:schemeClr val=\"phClr\"/></a:solidFill>";
    let line = |w: i32| {
        format!(
            "<a:ln w=\"{w}\" cap=\"flat\" cmpd=\"sng\" algn=\"ctr\">{solid}<a:prstDash val=\"solid\"/><a:miter lim=\"800000\"/></a:ln>"
        )
    };
    let effect = "<a:effectStyle><a:effectLst/></a:effectStyle>";
    format!(
        "<a:theme xmlns:a=\"http://schemas.openxmlformats.org/drawingml/2006/main\" name=\"NexOffice\"><a:themeElements>\
         <a:clrScheme name=\"NexOffice\">{colors}</a:clrScheme>\
         <a:fontScheme name=\"NexOffice\">{}{}</a:fontScheme>\
         <a:fmtScheme name=\"NexOffice\"><a:fillStyleLst>{solid}{solid}{solid}</a:fillStyleLst>\
         <a:lnStyleLst>{}{}{}</a:lnStyleLst><a:effectStyleLst>{effect}{effect}{effect}</a:effectStyleLst>\
         <a:bgFillStyleLst>{solid}{solid}{solid}</a:bgFillStyleLst></a:fmtScheme></a:themeElements></a:theme>",
        font("majorFont", "Segoe UI Semibold"),
        font("minorFont", "Segoe UI"),
        line(6350),
        line(12_700),
        line(19_050),
    )
}
