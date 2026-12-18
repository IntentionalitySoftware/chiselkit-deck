use std::fmt::Write;
use std::fs;

struct Row {
    text: &'static str,
    bullet: bool,
    base: i32,
    glyphs: &'static [(u16, i32)],
}
struct Slot {
    key: &'static str,
    rect: [i32; 4],
    pt: i32,
    rows: &'static [Row],
}
type Deck = [&'static [Slot]; 2];
const FONT: &[u8] = include_bytes!("input/Roboto-Regular.ttf");
include!("tmp/scene.rs");

fn color(slot: &Slot) -> [u8; 3] {
    match slot.key.split_once('/').unwrap().1 {
        "value" | "heading" => [13, 112, 104],
        "title" => [17, 42, 60],
        _ => [41, 68, 86],
    }
}
fn slide(slots: &[Slot]) -> String {
    let mut s = format!(
        r#"<p:sld {NS}><p:cSld><p:spTree><p:nvGrpSpPr><p:cNvPr id="1" name=""/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr/>"#
    );
    for (i, slot) in slots.iter().enumerate() {
        let [x, y, r, b] = slot.rect;
        let (cx, cy) = (r - x, b - y);
        let (id, name, sz) = (i + 2, slot.key, slot.pt * 100);
        let step = (cy - 76200) / slot.rows.len() as i32 / 127;
        let [red, green, blue] = color(slot);
        let style = format!(
            r#"<a:rPr lang="en-US" sz="{sz}" b="0" i="0" kern="0"><a:solidFill><a:srgbClr val="{red:02X}{green:02X}{blue:02X}"/></a:solidFill><a:latin typeface="Roboto"/></a:rPr>"#
        );
        let (margin, indent, marker) = if slot.rows[0].bullet {
            (
                304800,
                -304800,
                r#"<a:buSzPct val="100000"/><a:buFont typeface="Roboto"/><a:buChar char="•"/>"#,
            )
        } else {
            (0, 0, "<a:buNone/>")
        };
        write!(s,r#"<p:sp><p:nvSpPr><p:cNvPr id="{id}" name="{name}"/><p:cNvSpPr txBox="1"/><p:nvPr/></p:nvSpPr><p:spPr><a:xfrm><a:off x="{x}" y="{y}"/><a:ext cx="{cx}" cy="{cy}"/></a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom><a:noFill/><a:ln><a:noFill/></a:ln></p:spPr><p:txBody><a:bodyPr wrap="none" lIns="50800" tIns="38100" rIns="38100" bIns="38100" anchor="t"><a:noAutofit/></a:bodyPr><a:lstStyle/><a:p><a:pPr marL="{margin}" indent="{indent}" algn="l"><a:lnSpc><a:spcPts val="{step}"/></a:lnSpc><a:spcBef><a:spcPts val="0"/></a:spcBef><a:spcAft><a:spcPts val="0"/></a:spcAft>{marker}</a:pPr>"#).unwrap();
        for (j, row) in slot.rows.iter().enumerate() {
            if j > 0 {
                write!(s, "<a:br>{style}</a:br>").unwrap();
            }
            let text = row
                .text
                .replace('&', "&amp;")
                .replace('<', "&lt;")
                .replace('>', "&gt;");
            write!(s, "<a:r>{style}<a:t>{text}</a:t></a:r>").unwrap();
        }
        s.push_str("</a:p></p:txBody></p:sp>");
    }
    s.push_str("</p:spTree></p:cSld><p:clrMapOvr><a:masterClrMapping/></p:clrMapOvr></p:sld>");
    s
}

fn pptx(deck: Deck) -> Vec<u8> {
    let slides = [slide(deck[0]), slide(deck[1])];
    let mut file = Vec::new();
    let mut dir = Vec::new();
    let names = [
        ("ppt/slides/slide1.xml", slides[0].as_str()),
        ("ppt/slides/slide2.xml", slides[1].as_str()),
    ];
    for &(path, data) in STATIC.iter().chain(&names) {
        let mut crc = u32::MAX;
        for &byte in data.as_bytes() {
            crc ^= byte as u32;
            for _ in 0..8 {
                crc = (crc >> 1) ^ if crc & 1 != 0 { 0xedb88320 } else { 0 };
            }
        }
        let offset = file.len() as u32;
        let n = data.len() as u32;
        let mut record = Vec::new();
        for v in [20u16, 0, 0, 0, 33] {
            record.extend(v.to_le_bytes());
        }
        for v in [!crc, n, n, path.len() as u32] {
            record.extend(v.to_le_bytes());
        }
        file.extend(b"PK\x03\x04");
        file.extend(&record);
        file.extend(path.as_bytes());
        file.extend(data.as_bytes());
        dir.extend(b"PK\x01\x02\x14\x00");
        dir.extend(&record);
        dir.extend([0; 10]);
        dir.extend(offset.to_le_bytes());
        dir.extend(path.as_bytes());
    }
    let count = (STATIC.len() + 2) as u16;
    let (start, len) = (file.len() as u32, dir.len() as u32);
    file.extend(dir);
    file.extend(b"PK\x05\x06\0\0\0\0");
    for v in [count, count] {
        file.extend(v.to_le_bytes());
    }
    file.extend(len.to_le_bytes());
    file.extend(start.to_le_bytes());
    file.extend([0; 2]);
    file
}

fn stream(data: &[u8], attrs: &str) -> Vec<u8> {
    let mut b = format!("<< /Length {} {attrs} >>\nstream\n", data.len()).into_bytes();
    b.extend(data);
    b.extend(b"\nendstream");
    b
}
fn pdf_width(units: i32) -> i32 {
    (units * 1000 + 1024) / 2048
}
fn content(slots: &[Slot]) -> String {
    let mut s = String::new();
    for slot in slots {
        let pt = slot.pt;
        let [r, g, b] = color(slot).map(|c| f64::from(c) / 255.);
        for row in slot.rows {
            let x = f64::from(row.glyphs[0].1) / 12700.;
            let y = 540. - f64::from(row.base) / 12700.;
            write!(
                s,
                "BT {r:.6} {g:.6} {b:.6} rg /F {pt} Tf 1 0 0 1 {x:.6} {y:.6} Tm ["
            )
            .unwrap();
            for (i, &(gid, origin)) in row.glyphs.iter().enumerate() {
                write!(s, "<{gid:04X}>").unwrap();
                if let Some(&(_, next)) = row.glyphs.get(i + 1) {
                    let nominal =
                        f64::from(pdf_width(MAP.iter().find(|m| m.0 == gid).unwrap().2)) / 1000.;
                    let actual = f64::from(next - origin) / 12700. / f64::from(pt);
                    write!(s, " {:.7} ", 1000. * (nominal - actual)).unwrap();
                }
            }
            s.push_str("] TJ ET\n");
        }
    }
    s
}
fn pdf(deck: Deck) -> Vec<u8> {
    let mut map = String::from(
        "/CIDInit /ProcSet findresource begin\n12 dict begin\nbegincmap\n/CIDSystemInfo << /Registry (Adobe) /Ordering (UCS) /Supplement 0 >> def\n/CMapName /Roboto-UCS def\n/CMapType 2 def\n1 begincodespacerange\n<0000> <FFFF>\nendcodespacerange\n",
    );
    assert!(MAP.len() <= 100);
    writeln!(map, "{} beginbfchar", MAP.len()).unwrap();
    let mut widths = String::new();
    for &(gid, hex, units) in MAP {
        writeln!(map, "<{gid:04X}> <{hex}>").unwrap();
        write!(widths, "{gid} [{}] ", pdf_width(units)).unwrap();
    }
    map.push_str("endbfchar\nendcmap\nCMapName currentdict /CMap defineresource pop\nend\nend");
    let mut objects=vec![
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        b"<< /Type /Pages /Kids [8 0 R 10 0 R] /Count 2 >>".to_vec(),
        b"<< /Type /Font /Subtype /Type0 /BaseFont /Roboto-Regular /Encoding /Identity-H /DescendantFonts [4 0 R] /ToUnicode 7 0 R >>".to_vec(),
        format!("<< /Type /Font /Subtype /CIDFontType2 /BaseFont /Roboto-Regular /CIDSystemInfo << /Registry (Adobe) /Ordering (Identity) /Supplement 0 >> /FontDescriptor 5 0 R /CIDToGIDMap /Identity /W [{widths}] >>").into_bytes(),
        b"<< /Type /FontDescriptor /FontName /Roboto-Regular /Flags 4 /FontBBox [-892 -272 2045 1057] /ItalicAngle 0 /Ascent 1048 /Descent -271 /CapHeight 711 /StemV 80 /FontFile2 6 0 R >>".to_vec(),
        stream(FONT,&format!("/Length1 {}",FONT.len())),
        stream(map.as_bytes(),"")
    ];
    for slots in deck {
        objects.push(format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 960 540] /Resources << /Font << /F 3 0 R >> >> /Contents {} 0 R >>",objects.len()+2).into_bytes());
        objects.push(stream(content(slots).as_bytes(), ""));
    }
    let mut out = b"%PDF-1.7\n%\xE2\xE3\xCF\xD3\n".to_vec();
    let count = objects.len() + 1;
    let mut xref = format!("xref\n0 {count}\n0000000000 65535 f \n");
    for (i, item) in objects.iter().enumerate() {
        writeln!(xref, "{:010} 00000 n ", out.len()).unwrap();
        out.extend(format!("{} 0 obj\n", i + 1).as_bytes());
        out.extend(item);
        out.extend(b"\nendobj\n");
    }
    out.extend(
        format!(
            "{xref}trailer\n<< /Size {count} /Root 1 0 R >>\nstartxref\n{}\n%%EOF\n",
            out.len()
        )
        .as_bytes(),
    );
    out
}
fn main() {
    let dir = std::env::args().nth(1).unwrap();
    fs::create_dir_all(&dir).unwrap();
    for (name, deck) in [("before", BEFORE), ("edited", EDITED)] {
        fs::write(format!("{dir}/{name}.pptx"), pptx(deck)).unwrap();
        fs::write(format!("{dir}/{name}.pdf"), pdf(deck)).unwrap();
    }
}
