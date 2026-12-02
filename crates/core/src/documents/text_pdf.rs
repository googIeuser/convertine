use crate::{Error, Result};
use lopdf::{
    Document, Object, Stream, StringFormat,
    content::{Content, Operation},
    dictionary,
};
use std::{
    collections::BTreeMap,
    fs,
    path::Path,
    sync::atomic::{AtomicBool, Ordering},
};
const FONT: &[u8] = include_bytes!("../../../../assets/fonts/NotoSans-Regular.ttf");
pub fn write(input: &Path, output: &Path, cancel: &AtomicBool) -> Result<()> {
    if fs::metadata(input)?.len() > 8 * 1024 * 1024 {
        return Err(Error::Limit("TXT input 8 MiB".into()));
    }
    // Legacy ANSI (Windows-1254/1252) text files are common on Turkish Windows.
    let text = crate::data::read_text(input)?
        .trim_start_matches('\u{feff}')
        .replace("\r\n", "\n")
        .replace('\r', "\n")
        .replace('\t', "    ");
    let face = ttf_parser::Face::parse(FONT, 0).map_err(|e| Error::Input(e.to_string()))?;
    let scale = 1000.0 / f32::from(face.units_per_em());
    let mut chars = BTreeMap::new();
    for c in text.chars().filter(|c| *c != '\n') {
        if c.is_control() {
            return Err(Error::Unsupported("TXT contains control characters".into()));
        }
        if !chars.contains_key(&c) {
            let glyph = face.glyph_index(c).ok_or_else(|| {
                Error::Unsupported(format!("Noto Sans has no glyph for U+{:04X}", c as u32))
            })?;
            let cid = u16::try_from(chars.len() + 1)
                .map_err(|_| Error::Limit("TXT distinct glyphs".into()))?;
            chars.insert(
                c,
                (
                    cid,
                    glyph,
                    face.glyph_hor_advance(glyph).unwrap_or(face.units_per_em()),
                ),
            );
        }
    }
    let mut lines = Vec::new();
    for original in text.split('\n') {
        let mut line = String::new();
        let mut width = 0f32;
        for c in original.chars() {
            let advance = f32::from(chars[&c].2) * scale * 11.0 / 1000.0;
            if width + advance > 511. && !line.is_empty() {
                lines.push(line);
                line = String::new();
                width = 0.;
            }
            line.push(c);
            width += advance;
        }
        lines.push(line);
    }
    if lines.len() > 47000 {
        return Err(Error::Limit("TXT PDF at most 1000 pages".into()));
    }
    let mut doc = Document::with_version("1.7");
    let pages = doc.new_object_id();
    let font_data = doc.add_object(Stream::new(
        dictionary! {"Length1"=>FONT.len()as i64},
        FONT.to_vec(),
    ));
    let bbox = face.global_bounding_box();
    let descriptor=doc.add_object(dictionary!{"Type"=>"FontDescriptor","FontName"=>"NotoSans","Flags"=>32,"FontBBox"=>vec![Object::Real(f32::from(bbox.x_min)*scale),Object::Real(f32::from(bbox.y_min)*scale),Object::Real(f32::from(bbox.x_max)*scale),Object::Real(f32::from(bbox.y_max)*scale)],"ItalicAngle"=>0,"Ascent"=>f32::from(face.ascender())*scale,"Descent"=>f32::from(face.descender())*scale,"CapHeight"=>f32::from(face.capital_height().unwrap_or(face.ascender()))*scale,"StemV"=>80,"FontFile2"=>font_data});
    let mut mapping = vec![0u8; (chars.len() + 1) * 2];
    let mut widths = Vec::new();
    let mut cmap = String::from(
        "/CIDInit /ProcSet findresource begin 12 dict begin begincmap /CIDSystemInfo << /Registry (Adobe) /Ordering (UCS) /Supplement 0 >> def /CMapName /ConvertineUnicode def /CMapType 2 def 1 begincodespacerange <0000> <FFFF> endcodespacerange\n",
    );
    let entries = chars.iter().collect::<Vec<_>>();
    for chunk in entries.chunks(100) {
        cmap.push_str(&format!("{} beginbfchar\n", chunk.len()));
        for (c, (cid, glyph, width)) in chunk {
            mapping[usize::from(*cid) * 2..usize::from(*cid) * 2 + 2]
                .copy_from_slice(&glyph.0.to_be_bytes());
            widths.push(Object::Integer(i64::from(*cid)));
            widths.push(Object::Array(vec![Object::Real(f32::from(*width) * scale)]));
            let mut utf = [0u16; 2];
            let unicode = c
                .encode_utf16(&mut utf)
                .iter()
                .map(|n| format!("{n:04X}"))
                .collect::<String>();
            cmap.push_str(&format!("<{cid:04X}> <{unicode}>\n"));
        }
        cmap.push_str("endbfchar\n");
    }
    cmap.push_str("endcmap CMapName currentdict /CMap defineresource pop end end");
    let mapping = doc.add_object(Stream::new(dictionary! {}, mapping));
    let unicode = doc.add_object(Stream::new(dictionary! {}, cmap.into_bytes()));
    let descendant=doc.add_object(dictionary!{"Type"=>"Font","Subtype"=>"CIDFontType2","BaseFont"=>"NotoSans","CIDSystemInfo"=>dictionary!{"Registry"=>Object::string_literal("Adobe"),"Ordering"=>Object::string_literal("Identity"),"Supplement"=>0},"FontDescriptor"=>descriptor,"CIDToGIDMap"=>mapping,"W"=>widths,"DW"=>1000});
    let font=doc.add_object(dictionary!{"Type"=>"Font","Subtype"=>"Type0","BaseFont"=>"NotoSans","Encoding"=>"Identity-H","DescendantFonts"=>vec![Object::Reference(descendant)],"ToUnicode"=>unicode});
    let resources = doc.add_object(dictionary! {"Font"=>dictionary!{"F1"=>font}});
    let mut kids = Vec::new();
    for page_lines in lines.chunks(47) {
        if cancel.load(Ordering::Acquire) {
            return Err(Error::Cancelled);
        }
        let mut ops = vec![
            Operation::new("BT", vec![]),
            Operation::new("Tf", vec![Object::Name(b"F1".to_vec()), 11.into()]),
        ];
        for (index, line) in page_lines.iter().enumerate() {
            ops.push(Operation::new(
                "Tm",
                vec![
                    1.into(),
                    0.into(),
                    0.into(),
                    1.into(),
                    42.into(),
                    Object::Real(800. - index as f32 * 16.),
                ],
            ));
            let bytes = line
                .chars()
                .flat_map(|c| chars[&c].0.to_be_bytes())
                .collect();
            ops.push(Operation::new(
                "Tj",
                vec![Object::String(bytes, StringFormat::Hexadecimal)],
            ));
        }
        ops.push(Operation::new("ET", vec![]));
        let content = doc.add_object(Stream::new(
            dictionary! {},
            Content { operations: ops }
                .encode()
                .map_err(|e| Error::Input(e.to_string()))?,
        ));
        let page=doc.add_object(dictionary!{"Type"=>"Page","Parent"=>pages,"MediaBox"=>vec![0.into(),0.into(),595.into(),842.into()],"Resources"=>resources,"Contents"=>content});
        kids.push(Object::Reference(page));
    }
    let count = kids.len();
    doc.objects.insert(
        pages,
        Object::Dictionary(dictionary! {"Type"=>"Pages","Kids"=>kids,"Count"=>count as i64}),
    );
    let catalog = doc.add_object(dictionary! {"Type"=>"Catalog","Pages"=>pages});
    doc.trailer.set("Root", catalog);
    doc.compress();
    doc.save(output)?;
    let reopened = crate::pdf::load(output)?;
    let actual = reopened
        .extract_text(&(1..=count as u32).collect::<Vec<_>>())
        .map_err(|e| Error::Verification(e.to_string()))?;
    let compact = |s: &str| s.chars().filter(|c| !c.is_whitespace()).collect::<String>();
    if reopened.get_pages().len() != count || compact(&actual) != compact(&text) {
        return Err(Error::Verification("TXT→PDF Unicode text equality".into()));
    }
    Ok(())
}
