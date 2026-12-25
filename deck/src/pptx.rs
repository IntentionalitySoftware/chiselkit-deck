//! Writes scenes as a PowerPoint package of native text boxes, bullets and line breaks.

use crate::layout::{Frame, Scene};
use crate::text::{INDENT, PAD};
use crate::EMU;
use std::fmt::Write;

const NS: &str = r#"xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships""#;
const OFFICE: &str = "application/vnd.openxmlformats-officedocument";
const DECORATIVE: &str = r#"<a:extLst><a:ext uri="{C183D7F6-B498-43B3-948B-1728B52AA6E4}"><adec:decorative xmlns:adec="http://schemas.microsoft.com/office/drawing/2017/decorative" val="1"/></a:ext></a:extLst>"#;

fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

fn text_box(id: usize, frame: &Frame) -> String {
    let [x, y, right, bottom] = frame.rect;
    let (cx, cy) = (right - x, bottom - y);
    let size = frame.pt * 100;
    // Hundredths of a point.
    let spacing = (cy - 2 * PAD) / frame.lines.len() as i64 / (EMU / 100);
    let run = format!(
        r#"<a:rPr lang="en-US" sz="{size}" b="0" i="0" kern="0"><a:solidFill><a:srgbClr val="{}"/></a:solidFill><a:latin typeface="Roboto"/></a:rPr>"#,
        frame.color.hex()
    );
    let (margin, indent, marker) = if frame.lines[0].marker.is_some() {
        let bullet =
            r#"<a:buSzPct val="100000"/><a:buFont typeface="Roboto"/><a:buChar char="•"/>"#;
        (INDENT, -INDENT, bullet)
    } else {
        (0, 0, "<a:buNone/>")
    };
    let text: Vec<_> = frame
        .lines
        .iter()
        .map(|line| format!("<a:r>{run}<a:t>{}</a:t></a:r>", escape(&line.body.text)))
        .collect();
    let text = text.join(&format!("<a:br>{run}</a:br>"));
    let name = frame.key;
    format!(
        r#"<p:sp><p:nvSpPr><p:cNvPr id="{id}" name="{name}"/><p:cNvSpPr txBox="1"/><p:nvPr/></p:nvSpPr><p:spPr><a:xfrm><a:off x="{x}" y="{y}"/><a:ext cx="{cx}" cy="{cy}"/></a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom><a:noFill/><a:ln><a:noFill/></a:ln></p:spPr><p:txBody><a:bodyPr wrap="none" lIns="50800" tIns="38100" rIns="38100" bIns="38100" anchor="t"><a:noAutofit/></a:bodyPr><a:lstStyle/><a:p><a:pPr marL="{margin}" indent="{indent}" algn="l"><a:lnSpc><a:spcPts val="{spacing}"/></a:lnSpc><a:spcBef><a:spcPts val="0"/></a:spcBef><a:spcAft><a:spcPts val="0"/></a:spcAft>{marker}</a:pPr>{text}</a:p></p:txBody></p:sp>"#
    )
}

fn slide(scene: &Scene) -> String {
    let mut shapes = String::new();
    for (i, frame) in scene.frames.iter().enumerate() {
        shapes += &text_box(i + 2, frame);
    }
    for (i, rule) in scene.rules.iter().enumerate() {
        let [x, y, right, bottom] = rule.rect;
        let (cx, cy, fill) = (right - x, bottom - y, rule.color.hex());
        let (id, n) = (scene.frames.len() + i + 2, i + 1);
        write!(shapes, r#"<p:sp><p:nvSpPr><p:cNvPr id="{id}" name="rule/{n}">{DECORATIVE}</p:cNvPr><p:cNvSpPr/><p:nvPr/></p:nvSpPr><p:spPr><a:xfrm><a:off x="{x}" y="{y}"/><a:ext cx="{cx}" cy="{cy}"/></a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom><a:solidFill><a:srgbClr val="{fill}"/></a:solidFill><a:ln><a:noFill/></a:ln></p:spPr></p:sp>"#).unwrap();
    }
    format!(
        r#"<p:sld {NS}><p:cSld><p:spTree><p:nvGrpSpPr><p:cNvPr id="1" name=""/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr/>{shapes}</p:spTree></p:cSld><p:clrMapOvr><a:masterClrMapping/></p:clrMapOvr></p:sld>"#
    )
}

fn relationships(targets: &[(&str, String)]) -> String {
    let mut body = String::new();
    for (i, (kind, target)) in targets.iter().enumerate() {
        write!(body, r#"<Relationship Id="rId{}" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/{kind}" Target="{target}"/>"#, i + 1).unwrap();
    }
    format!(
        r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">{body}</Relationships>"#
    )
}

/// Returns a complete `.pptx` file. The same scenes always give the same bytes.
pub fn write(scenes: &[Scene]) -> Vec<u8> {
    let mut types = String::new();
    for (path, kind) in [
        ("presentation", "presentation.main"),
        ("slideMasters/slideMaster1", "slideMaster"),
        ("slideLayouts/slideLayout1", "slideLayout"),
    ] {
        write!(types, r#"<Override PartName="/ppt/{path}.xml" ContentType="{OFFICE}.presentationml.{kind}+xml"/>"#).unwrap();
    }
    write!(
        types,
        r#"<Override PartName="/ppt/theme/theme1.xml" ContentType="{OFFICE}.theme+xml"/>"#
    )
    .unwrap();
    let mut ids = String::new();
    let mut links = vec![("slideMaster", "slideMasters/slideMaster1.xml".to_owned())];
    for n in 1..=scenes.len() {
        write!(types, r#"<Override PartName="/ppt/slides/slide{n}.xml" ContentType="{OFFICE}.presentationml.slide+xml"/>"#).unwrap();
        write!(ids, r#"<p:sldId id="{}" r:id="rId{}"/>"#, n + 255, n + 1).unwrap();
        links.push(("slide", format!("slides/slide{n}.xml")));
    }
    let types = format!(
        r#"<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/>{types}</Types>"#
    );
    let presentation = format!(
        r#"<p:presentation {NS}><p:sldMasterIdLst><p:sldMasterId id="2147483648" r:id="rId1"/></p:sldMasterIdLst><p:sldIdLst>{ids}</p:sldIdLst><p:sldSz cx="12192000" cy="6858000"/><p:notesSz cx="6858000" cy="9144000"/></p:presentation>"#
    );
    let to_layout = [("slideLayout", "../slideLayouts/slideLayout1.xml".to_owned())];
    let slide_links = relationships(&to_layout);

    let mut zip = Zip::default();
    zip.add("[Content_Types].xml", &types);
    zip.add("_rels/.rels", include_str!("../template/package.rels"));
    zip.add("ppt/_rels/presentation.xml.rels", &relationships(&links));
    zip.add("ppt/presentation.xml", &presentation);
    zip.add(
        "ppt/slideLayouts/_rels/slideLayout1.xml.rels",
        include_str!("../template/slideLayout1.xml.rels"),
    );
    zip.add(
        "ppt/slideLayouts/slideLayout1.xml",
        include_str!("../template/slideLayout1.xml"),
    );
    zip.add(
        "ppt/slideMasters/_rels/slideMaster1.xml.rels",
        include_str!("../template/slideMaster1.xml.rels"),
    );
    zip.add(
        "ppt/slideMasters/slideMaster1.xml",
        include_str!("../template/slideMaster1.xml"),
    );
    for n in 1..=scenes.len() {
        zip.add(&format!("ppt/slides/_rels/slide{n}.xml.rels"), &slide_links);
    }
    zip.add(
        "ppt/theme/theme1.xml",
        include_str!("../template/theme1.xml"),
    );
    for (i, scene) in scenes.iter().enumerate() {
        zip.add(&format!("ppt/slides/slide{}.xml", i + 1), &slide(scene));
    }
    zip.finish()
}

/// An uncompressed ZIP with fixed timestamps.
#[derive(Default)]
struct Zip {
    file: Vec<u8>,
    directory: Vec<u8>,
    count: u16,
}

impl Zip {
    fn add(&mut self, path: &str, data: &str) {
        let mut crc = u32::MAX;
        for &byte in data.as_bytes() {
            crc ^= u32::from(byte);
            for _ in 0..8 {
                crc = (crc >> 1) ^ if crc & 1 != 0 { 0xedb88320 } else { 0 };
            }
        }
        let offset = self.file.len() as u32;
        let size = data.len() as u32;
        let mut record = vec![];
        // Version 2.0, no flags, stored, midnight on 1 January 1980.
        for v in [20u16, 0, 0, 0, 33] {
            record.extend(v.to_le_bytes());
        }
        for v in [!crc, size, size, path.len() as u32] {
            record.extend(v.to_le_bytes());
        }
        self.file.extend(b"PK\x03\x04");
        self.file.extend(&record);
        self.file.extend(path.as_bytes());
        self.file.extend(data.as_bytes());
        self.directory.extend(b"PK\x01\x02\x14\x00");
        self.directory.extend(&record);
        self.directory.extend([0; 10]);
        self.directory.extend(offset.to_le_bytes());
        self.directory.extend(path.as_bytes());
        self.count += 1;
    }

    fn finish(mut self) -> Vec<u8> {
        let start = self.file.len() as u32;
        let size = self.directory.len() as u32;
        self.file.extend(self.directory);
        self.file.extend(b"PK\x05\x06\0\0\0\0");
        for v in [self.count, self.count] {
            self.file.extend(v.to_le_bytes());
        }
        self.file.extend(size.to_le_bytes());
        self.file.extend(start.to_le_bytes());
        self.file.extend([0; 2]);
        self.file
    }
}
