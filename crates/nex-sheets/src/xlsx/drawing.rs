//! Charts, pictures and other objects over the cells.

use std::fmt::Write as _;
use std::sync::Arc;

use nex_core::opc::{Changes, ContentTypes, Relationships, resolve};
use nex_core::xml::{DECLARATION, Element, Node, escape};
use nex_core::{MediaStore, Package, Result};

use super::styles::Theme;
use crate::chart::{Body, Chart, ChartKind, Corner, Object, Series};
use crate::sheet::Sheet;
use crate::style::Color;
use crate::workbook::Workbook;

const XDR: &str = "http://schemas.openxmlformats.org/drawingml/2006/spreadsheetDrawing";
const A: &str = "http://schemas.openxmlformats.org/drawingml/2006/main";
const C: &str = "http://schemas.openxmlformats.org/drawingml/2006/chart";
const R: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
const EMU_PER_PIXEL: i64 = 9525;

fn corner(e: &Element) -> Corner {
    let n = |name: &str| {
        e.child(name)
            .and_then(|c| c.text_content().trim().parse::<i64>().ok())
            .unwrap_or(0)
    };
    let line = |v: i64, max: u32| v.clamp(0, i64::from(max) - 1) as u32;
    Corner {
        row: line(n("xdr:row"), crate::address::MAX_ROWS),
        col: line(n("xdr:col"), crate::address::MAX_COLS),
        dx: n("xdr:colOff").max(0),
        dy: n("xdr:rowOff").max(0),
    }
}

/// Finds the cell that lies `dx`, `dy` EMU from a corner.
fn offset(sheet: &Sheet, from: Corner, dx: i64, dy: i64) -> Corner {
    let mut at = Corner {
        dx: from.dx + dx.max(0),
        dy: from.dy + dy.max(0),
        ..from
    };
    let width = |col: u32| {
        let info = sheet.col_info(col);
        let chars = info.and_then(|c| c.width).unwrap_or(sheet.default_width);
        if info.is_some_and(|c| c.hidden) {
            0
        } else {
            (chars * 7.0).round() as i64 * EMU_PER_PIXEL
        }
    };
    let height = |row: u32| {
        let info = sheet.row_info.get(&row);
        let points = info.and_then(|r| r.height).unwrap_or(sheet.default_height);
        if info.is_some_and(|r| r.hidden) {
            0
        } else {
            (points * 12_700.0) as i64
        }
    };
    while at.dx >= width(at.col) && at.col + 1 < crate::address::MAX_COLS {
        at.dx -= width(at.col);
        at.col += 1;
    }
    while at.dy >= height(at.row) && at.row + 1 < crate::address::MAX_ROWS {
        at.dy -= height(at.row);
        at.row += 1;
    }
    at
}

pub fn read(
    package: &Package,
    part: &str,
    sheet: &Sheet,
    theme: &Theme,
    media: &mut MediaStore,
    next_id: &mut u32,
) -> Result<Vec<Arc<Object>>> {
    let root = package.read_xml(part)?;
    let rels = package.relationships(part)?;
    let mut out = Vec::new();
    for anchor in root.elements() {
        let from = anchor.child("xdr:from").map(corner).unwrap_or_default();
        let ext = anchor.child("xdr:ext");
        let size = |name: &str| ext.and_then(|e| e.attr_f64(name)).unwrap_or(0.0) as i64;
        let (from, to) = match anchor.name.as_str() {
            "xdr:twoCellAnchor" => (from, anchor.child("xdr:to").map(corner).unwrap_or_default()),
            "xdr:oneCellAnchor" => (from, offset(sheet, from, size("cx"), size("cy"))),
            "xdr:absoluteAnchor" => {
                let pos = |name: &str| {
                    anchor
                        .child("xdr:pos")
                        .and_then(|e| e.attr_f64(name))
                        .unwrap_or(0.0) as i64
                };
                let from = offset(sheet, Corner::default(), pos("x"), pos("y"));
                (from, offset(sheet, from, size("cx"), size("cy")))
            }
            // Alternative content and the like; it has no position of its own.
            _ => (from, from),
        };
        let (body, chart_part) = body(package, part, anchor, &rels, theme, media);
        out.push(Arc::new(Object {
            id: *next_id,
            from,
            to,
            body,
            anchor: Some(Arc::new(anchor.clone())),
            part: chart_part,
            placed: false,
        }));
        *next_id += 1;
    }
    Ok(out)
}

fn body(
    package: &Package,
    part: &str,
    anchor: &Element,
    rels: &Relationships,
    theme: &Theme,
    media: &mut MediaStore,
) -> (Body, Option<Arc<str>>) {
    let target = |id: Option<&str>| {
        rels.get(id?)
            .filter(|r| !r.external)
            .map(|r| resolve(part, &r.target))
    };
    if let Some(chart) = anchor
        .child("xdr:graphicFrame")
        .and_then(|f| f.find("c:chart"))
        && let Some(name) = target(chart.attr("r:id"))
        && let Ok(root) = package.read_xml(&name)
    {
        return match read_chart(&root, theme) {
            Some(mut chart) => {
                chart.original = Some(Arc::new(root));
                (Body::Chart(chart), Some(name.into()))
            }
            None => (
                Body::Other("Chart of a kind NexOffice cannot show".into()),
                None,
            ),
        };
    }
    if let Some(picture) = anchor.child("xdr:pic") {
        let image = picture
            .find("a:blip")
            .and_then(|b| target(b.attr("r:embed")))
            .and_then(|name| media.add(package.read(&name).ok()?, Some(name)).ok());
        return match image {
            Some(id) => (Body::Image(id), None),
            None => (
                Body::Other("Picture in a format NexOffice cannot show".into()),
                None,
            ),
        };
    }
    let label = match anchor.elements().find(|e| {
        !matches!(
            e.name.as_str(),
            "xdr:from" | "xdr:to" | "xdr:ext" | "xdr:pos"
        )
    }) {
        Some(e) if e.name == "xdr:sp" => match e.child("xdr:txBody").map(Element::text_content) {
            Some(text) if !text.trim().is_empty() => text,
            _ => "Shape".into(),
        },
        Some(e) if e.name == "xdr:grpSp" => "Group of shapes".into(),
        Some(e) if e.name == "xdr:cxnSp" => "Line".into(),
        _ => "Object".into(),
    };
    (Body::Other(label), None)
}

fn read_chart(root: &Element, theme: &Theme) -> Option<Chart> {
    let chart = root.child("c:chart")?;
    let plot = chart.child("c:plotArea")?;
    let mut groups = plot
        .elements()
        .filter(|e| e.name.ends_with("Chart"))
        .peekable();
    let first = groups.peek()?;
    let val =
        |e: &Element, name: &str| e.child(name).and_then(|c| c.attr("val")).map(str::to_owned);
    let kind = match first.name.as_str() {
        "c:barChart" | "c:bar3DChart" if val(first, "c:barDir").as_deref() == Some("bar") => {
            ChartKind::Bar
        }
        "c:barChart" | "c:bar3DChart" => ChartKind::Column,
        "c:lineChart" | "c:line3DChart" => ChartKind::Line,
        "c:areaChart" | "c:area3DChart" => ChartKind::Area,
        "c:pieChart" | "c:pie3DChart" | "c:doughnutChart" | "c:ofPieChart" => ChartKind::Pie,
        "c:scatterChart" => ChartKind::Scatter,
        _ => return None,
    };
    let stacked = matches!(
        val(first, "c:grouping").as_deref(),
        Some("stacked" | "percentStacked")
    );
    let reference = |e: Option<&Element>| -> Option<String> {
        let f = e?.find("c:f")?.text_content();
        (!f.is_empty()).then_some(f)
    };
    let mut series = Vec::new();
    for s in groups.flat_map(|g| {
        g.elements()
            .filter(|e| e.name == "c:ser")
            .collect::<Vec<_>>()
    }) {
        let tx = s.child("c:tx");
        let fill = s.child("c:spPr").and_then(|p| {
            // Lines are colored by their outline.
            p.child("a:solidFill")
                .or_else(|| p.path(&["a:ln", "a:solidFill"]))
        });
        let color = fill
            .and_then(|f| f.elements().next())
            .and_then(|c| match c.name.as_str() {
                "a:srgbClr" => Color::parse(c.attr("val")?),
                "a:schemeClr" => theme.named(c.attr("val")?),
                _ => None,
            });
        series.push(Series {
            name_ref: reference(tx),
            name: tx
                .and_then(|t| t.find("c:v"))
                .map(Element::text_content)
                .unwrap_or_default(),
            categories: reference(s.child("c:cat").or_else(|| s.child("c:xVal"))),
            values: reference(s.child("c:val").or_else(|| s.child("c:yVal"))).unwrap_or_default(),
            color,
        });
    }
    let title = chart.child("c:title").map(|t| {
        let mut text = String::new();
        collect_text(t, &mut text);
        text
    });
    // A single series lends its name to a title without text.
    let title = title.map(|t| {
        if t.is_empty() {
            series.first().map(|s| s.name.clone()).unwrap_or_default()
        } else {
            t
        }
    });
    Some(Chart {
        kind,
        stacked,
        title: title.filter(|t| !t.is_empty()),
        legend: chart.child("c:legend").is_some(),
        series,
        original: None,
    })
}

fn collect_text(e: &Element, out: &mut String) {
    if e.name == "a:t" || e.name == "c:v" {
        out.push_str(&e.text_content());
    }
    e.elements().for_each(|c| collect_text(c, out));
}

pub struct Output<'a> {
    pub package: &'a Package,
    pub changes: &'a mut Changes,
    pub types: &'a mut ContentTypes,
}

impl Output<'_> {
    pub fn free_name(&self, prefix: &str, suffix: &str) -> String {
        (1..)
            .map(|n| format!("{prefix}{n}{suffix}"))
            .find(|n| !self.package.contains(n) && !self.changes.contains_key(n))
            .unwrap_or_default()
    }

    pub fn put(&mut self, part: &str, xml: String) {
        self.changes.insert(part.to_owned(), Some(xml.into_bytes()));
    }
}

/// Writes a sheet's drawing part and its charts.
pub fn write(
    out: &mut Output,
    part: &str,
    book: &Workbook,
    index: usize,
    media: &MediaStore,
) -> Result<()> {
    let sheet = &book.state.sheets[index];
    let loaded = book.loaded.iter().find(|s| s.id == sheet.id);
    let mut rels = out.package.relationships(part)?;
    let mut root = if out.package.contains(part) {
        let mut root = out.package.read_xml(part)?;
        root.children.clear();
        root
    } else {
        Element::new("xdr:wsDr")
            .with("xmlns:xdr", XDR)
            .with("xmlns:a", A)
            .with("xmlns:r", R)
    };
    for object in &sheet.objects {
        let mut anchor = match (&object.anchor, &object.body) {
            (Some(anchor), _) => (**anchor).clone(),
            (None, Body::Chart(_)) => graphic_frame(object.id),
            (None, Body::Image(id)) => {
                let Some(item) = media.get(id) else { continue };
                let target = match &item.part {
                    Some(part) if out.package.contains(part) => part.clone(),
                    _ => {
                        let name = out.free_name("xl/media/image", &format!(".{}", item.extension));
                        out.types.ensure_default(item.extension, item.mime);
                        out.changes.insert(name.clone(), Some(item.bytes.to_vec()));
                        name
                    }
                };
                picture(
                    object.id,
                    &rels.ensure("image", &format!("/{target}"), false),
                )
            }
            (None, Body::Other(_)) => continue,
        };
        place(&mut anchor, object);
        if let Body::Chart(chart) = &object.body {
            let unchanged = loaded.is_some_and(|l| {
                l.objects
                    .iter()
                    .any(|o| o.id == object.id && o.body == object.body)
            });
            let name = match &object.part {
                Some(name) => name.to_string(),
                None => out.free_name("xl/charts/chart", ".xml"),
            };
            if !unchanged || object.part.is_none() {
                let xml = match &chart.original {
                    Some(original) => format!("{DECLARATION}{}", original.to_xml()),
                    None => {
                        // The style parts of the previous chart do not fit any more.
                        if out.package.contains(&nex_core::opc::rels_name(&name)) {
                            out.changes.insert(nex_core::opc::rels_name(&name), None);
                        }
                        chart_xml(book, chart)
                    }
                };
                out.put(&name, xml);
                out.types.set_override(
                    &name,
                    "application/vnd.openxmlformats-officedocument.drawingml.chart+xml",
                );
            }
            if object.part.is_none() {
                let id = rels.ensure("chart", &format!("/{name}"), false);
                set_chart_id(&mut anchor, &id);
            }
        }
        root.children.push(Node::Element(anchor));
    }
    let xml = root.to_xml();
    rels.items
        .retain(|r| xml.contains(&format!("\"{}\"", r.id)));
    out.put(part, format!("{DECLARATION}{xml}"));
    out.types.set_override(
        part,
        "application/vnd.openxmlformats-officedocument.drawing+xml",
    );
    out.put(&nex_core::opc::rels_name(part), rels.to_xml());
    Ok(())
}

fn set_chart_id(e: &mut Element, id: &str) {
    if e.name == "c:chart" {
        e.set_attr("r:id", id);
    }
    for child in &mut e.children {
        if let Node::Element(c) = child {
            set_chart_id(c, id);
        }
    }
}

fn corner_element(name: &str, c: Corner) -> Element {
    let n = |name: &str, v: String| Element::new(name).text(&v);
    Element::new(name)
        .push(n("xdr:col", c.col.to_string()))
        .push(n("xdr:colOff", c.dx.to_string()))
        .push(n("xdr:row", c.row.to_string()))
        .push(n("xdr:rowOff", c.dy.to_string()))
}

fn place(anchor: &mut Element, object: &Object) {
    if object.placed {
        anchor.name = "xdr:twoCellAnchor".into();
        anchor.children.retain(|n| {
            !matches!(n, Node::Element(e) if matches!(e.name.as_str(), "xdr:from" | "xdr:to" | "xdr:ext" | "xdr:pos"))
        });
        anchor
            .children
            .insert(0, Node::Element(corner_element("xdr:from", object.from)));
        anchor
            .children
            .insert(1, Node::Element(corner_element("xdr:to", object.to)));
        return;
    }
    for (name, value) in [("xdr:from", object.from), ("xdr:to", object.to)] {
        if let Some(e) = anchor.child_mut(name)
            && corner(e) != value
        {
            *e = corner_element(name, value);
        }
    }
}

fn graphic_frame(id: u32) -> Element {
    let zero = |name: &str, a: &str, b: &str| Element::new(name).with(a, 0).with(b, 0);
    Element::new("xdr:twoCellAnchor")
        .push(
            Element::new("xdr:graphicFrame")
                .with("macro", "")
                .push(
                    Element::new("xdr:nvGraphicFramePr")
                        .push(
                            Element::new("xdr:cNvPr")
                                .with("id", id + 1)
                                .with("name", format!("Chart {id}")),
                        )
                        .push(Element::new("xdr:cNvGraphicFramePr")),
                )
                .push(
                    Element::new("xdr:xfrm")
                        .push(zero("a:off", "x", "y"))
                        .push(zero("a:ext", "cx", "cy")),
                )
                .push(
                    Element::new("a:graphic").push(
                        Element::new("a:graphicData").with("uri", C).push(
                            Element::new("c:chart")
                                .with("xmlns:c", C)
                                .with("xmlns:r", R)
                                .with("r:id", ""),
                        ),
                    ),
                ),
        )
        .push(Element::new("xdr:clientData"))
}

fn picture(id: u32, rel: &str) -> Element {
    let zero = |name: &str, a: &str, b: &str| Element::new(name).with(a, 0).with(b, 0);
    Element::new("xdr:twoCellAnchor")
        .push(
            Element::new("xdr:pic")
                .push(
                    Element::new("xdr:nvPicPr")
                        .push(
                            Element::new("xdr:cNvPr")
                                .with("id", id + 1)
                                .with("name", format!("Picture {id}")),
                        )
                        .push(Element::new("xdr:cNvPicPr")),
                )
                .push(
                    Element::new("xdr:blipFill")
                        .push(
                            Element::new("a:blip")
                                .with("xmlns:r", R)
                                .with("r:embed", rel),
                        )
                        .push(Element::new("a:stretch").push(Element::new("a:fillRect"))),
                )
                .push(
                    Element::new("xdr:spPr")
                        .push(
                            Element::new("a:xfrm")
                                .push(zero("a:off", "x", "y"))
                                .push(zero("a:ext", "cx", "cy")),
                        )
                        .push(
                            Element::new("a:prstGeom")
                                .with("prst", "rect")
                                .push(Element::new("a:avLst")),
                        ),
                ),
        )
        .push(Element::new("xdr:clientData"))
}

/// Colors for series without their own.
pub const SERIES_COLORS: [u32; 8] = [
    0x257DE0, 0xF47230, 0x00B894, 0xF2A600, 0xEE7FAC, 0x008A17, 0x6A4CE2, 0xEC4647,
];

fn chart_xml(book: &Workbook, chart: &Chart) -> String {
    let data = book.chart_data(chart);
    let mut out = format!(
        "{DECLARATION}<c:chartSpace xmlns:c=\"{C}\" xmlns:a=\"{A}\" xmlns:r=\"{R}\"><c:roundedCorners val=\"0\"/><c:chart>"
    );
    match &chart.title {
        Some(title) => {
            let _ = write!(
                out,
                "<c:title><c:tx><c:rich><a:bodyPr/><a:p><a:pPr><a:defRPr sz=\"1400\" b=\"0\"/></a:pPr><a:r><a:rPr lang=\"en-US\" sz=\"1400\" b=\"0\"/><a:t>{}</a:t></a:r></a:p></c:rich></c:tx><c:overlay val=\"0\"/></c:title><c:autoTitleDeleted val=\"0\"/>",
                escape(title)
            );
        }
        None => out.push_str("<c:autoTitleDeleted val=\"1\"/>"),
    }
    out.push_str("<c:plotArea><c:layout/>");
    let grouping = |plain: &str| if chart.stacked { "stacked" } else { plain }.to_owned();
    let element = match chart.kind {
        ChartKind::Column | ChartKind::Bar => {
            let dir = if chart.kind == ChartKind::Bar {
                "bar"
            } else {
                "col"
            };
            let _ = write!(
                out,
                "<c:barChart><c:barDir val=\"{dir}\"/><c:grouping val=\"{}\"/><c:varyColors val=\"0\"/>",
                grouping("clustered")
            );
            "barChart"
        }
        ChartKind::Line => {
            let _ = write!(
                out,
                "<c:lineChart><c:grouping val=\"{}\"/><c:varyColors val=\"0\"/>",
                grouping("standard")
            );
            "lineChart"
        }
        ChartKind::Area => {
            let _ = write!(
                out,
                "<c:areaChart><c:grouping val=\"{}\"/><c:varyColors val=\"0\"/>",
                grouping("standard")
            );
            "areaChart"
        }
        ChartKind::Pie => {
            out.push_str("<c:pieChart><c:varyColors val=\"1\"/>");
            "pieChart"
        }
        ChartKind::Scatter => {
            out.push_str(
                "<c:scatterChart><c:scatterStyle val=\"lineMarker\"/><c:varyColors val=\"0\"/>",
            );
            "scatterChart"
        }
    };
    let strings = |out: &mut String, reference: &str, texts: &[String]| {
        let _ = write!(
            out,
            "<c:strRef><c:f>{}</c:f><c:strCache><c:ptCount val=\"{}\"/>",
            escape(reference),
            texts.len()
        );
        for (i, t) in texts.iter().enumerate().filter(|t| !t.1.is_empty()) {
            let _ = write!(out, "<c:pt idx=\"{i}\"><c:v>{}</c:v></c:pt>", escape(t));
        }
        out.push_str("</c:strCache></c:strRef>");
    };
    let numbers = |out: &mut String, reference: &str, values: &[Option<f64>]| {
        let _ = write!(
            out,
            "<c:numRef><c:f>{}</c:f><c:numCache><c:formatCode>General</c:formatCode><c:ptCount val=\"{}\"/>",
            escape(reference),
            values.len()
        );
        for (i, v) in values.iter().enumerate() {
            if let Some(v) = v {
                let _ = write!(out, "<c:pt idx=\"{i}\"><c:v>{v}</c:v></c:pt>");
            }
        }
        out.push_str("</c:numCache></c:numRef>");
    };
    let shown = if chart.kind == ChartKind::Pie {
        1
    } else {
        chart.series.len()
    };
    for (i, (series, data)) in chart.series.iter().zip(&data).take(shown).enumerate() {
        let color = series
            .color
            .map_or(SERIES_COLORS[i % SERIES_COLORS.len()], |c| c.0);
        let _ = write!(out, "<c:ser><c:idx val=\"{i}\"/><c:order val=\"{i}\"/>");
        if let Some(reference) = &series.name_ref {
            out.push_str("<c:tx>");
            strings(&mut out, reference, std::slice::from_ref(&data.name));
            out.push_str("</c:tx>");
        } else if !series.name.is_empty() {
            let _ = write!(out, "<c:tx><c:v>{}</c:v></c:tx>", escape(&series.name));
        }
        let fill = format!("<a:solidFill><a:srgbClr val=\"{color:06X}\"/></a:solidFill>");
        match chart.kind {
            ChartKind::Line => {
                let _ = write!(
                    out,
                    "<c:spPr><a:ln w=\"28575\" cap=\"rnd\">{fill}<a:round/></a:ln></c:spPr><c:marker><c:symbol val=\"none\"/></c:marker>"
                );
            }
            ChartKind::Scatter => {
                let _ = write!(
                    out,
                    "<c:spPr><a:ln w=\"19050\"><a:noFill/></a:ln></c:spPr><c:marker><c:symbol val=\"circle\"/><c:size val=\"6\"/><c:spPr>{fill}</c:spPr></c:marker>"
                );
            }
            ChartKind::Pie => {
                for p in 0..data.values.len().min(200) {
                    let _ = write!(
                        out,
                        "<c:dPt><c:idx val=\"{p}\"/><c:bubble3D val=\"0\"/><c:spPr><a:solidFill><a:srgbClr val=\"{:06X}\"/></a:solidFill></c:spPr></c:dPt>",
                        SERIES_COLORS[p % SERIES_COLORS.len()]
                    );
                }
            }
            ChartKind::Column | ChartKind::Bar => {
                let _ = write!(
                    out,
                    "<c:spPr>{fill}</c:spPr><c:invertIfNegative val=\"0\"/>"
                );
            }
            ChartKind::Area => {
                let _ = write!(out, "<c:spPr>{fill}</c:spPr>");
            }
        }
        let scatter = chart.kind == ChartKind::Scatter;
        if let Some(reference) = &series.categories {
            out.push_str(if scatter { "<c:xVal>" } else { "<c:cat>" });
            if scatter {
                numbers(&mut out, reference, &data.x);
            } else {
                strings(&mut out, reference, &data.categories);
            }
            out.push_str(if scatter { "</c:xVal>" } else { "</c:cat>" });
        }
        out.push_str(if scatter { "<c:yVal>" } else { "<c:val>" });
        numbers(&mut out, &series.values, &data.values);
        out.push_str(if scatter { "</c:yVal>" } else { "</c:val>" });
        if matches!(chart.kind, ChartKind::Line | ChartKind::Scatter) {
            out.push_str("<c:smooth val=\"0\"/>");
        }
        out.push_str("</c:ser>");
    }
    match chart.kind {
        ChartKind::Column | ChartKind::Bar => {
            out.push_str("<c:gapWidth val=\"80\"/>");
            if chart.stacked {
                out.push_str("<c:overlap val=\"100\"/>");
            }
        }
        ChartKind::Line => out.push_str("<c:marker val=\"1\"/>"),
        ChartKind::Pie => out.push_str("<c:firstSliceAng val=\"0\"/>"),
        ChartKind::Area | ChartKind::Scatter => {}
    }
    if chart.kind != ChartKind::Pie {
        out.push_str("<c:axId val=\"111111111\"/><c:axId val=\"222222222\"/>");
    }
    let _ = write!(out, "</c:{element}>");
    if chart.kind != ChartKind::Pie {
        let (across, up) = if chart.kind == ChartKind::Bar {
            ("l", "b")
        } else {
            ("b", "l")
        };
        let line = "<c:spPr><a:ln w=\"9525\"><a:solidFill><a:srgbClr val=\"BFBFBF\"/></a:solidFill></a:ln></c:spPr>";
        let first = if chart.kind == ChartKind::Scatter {
            "valAx"
        } else {
            "catAx"
        };
        let _ = write!(
            out,
            "<c:{first}><c:axId val=\"111111111\"/><c:scaling><c:orientation val=\"minMax\"/></c:scaling><c:delete val=\"0\"/><c:axPos val=\"{across}\"/><c:numFmt formatCode=\"General\" sourceLinked=\"1\"/><c:majorTickMark val=\"none\"/><c:minorTickMark val=\"none\"/><c:tickLblPos val=\"nextTo\"/>{line}<c:crossAx val=\"222222222\"/><c:crosses val=\"autoZero\"/>"
        );
        if first == "catAx" {
            out.push_str("<c:auto val=\"1\"/><c:lblAlgn val=\"ctr\"/><c:lblOffset val=\"100\"/><c:noMultiLvlLbl val=\"0\"/>");
        }
        let _ = write!(
            out,
            "</c:{first}><c:valAx><c:axId val=\"222222222\"/><c:scaling><c:orientation val=\"minMax\"/></c:scaling><c:delete val=\"0\"/><c:axPos val=\"{up}\"/><c:majorGridlines><c:spPr><a:ln w=\"9525\"><a:solidFill><a:srgbClr val=\"D9D9D9\"/></a:solidFill></a:ln></c:spPr></c:majorGridlines><c:numFmt formatCode=\"General\" sourceLinked=\"1\"/><c:majorTickMark val=\"none\"/><c:minorTickMark val=\"none\"/><c:tickLblPos val=\"nextTo\"/><c:crossAx val=\"111111111\"/><c:crosses val=\"autoZero\"/></c:valAx>"
        );
    }
    out.push_str("</c:plotArea>");
    if chart.legend {
        out.push_str("<c:legend><c:legendPos val=\"b\"/><c:overlay val=\"0\"/></c:legend>");
    }
    out.push_str(
        "<c:plotVisOnly val=\"1\"/><c:dispBlanksAs val=\"gap\"/></c:chart></c:chartSpace>",
    );
    out
}
