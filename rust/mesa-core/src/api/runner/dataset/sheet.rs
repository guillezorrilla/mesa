//! The first sheet of an Excel workbook as rows of text. Formulas give the value Excel saved.
use crate::shared::formats::base64url;
use std::collections::HashMap;
use std::io::{Cursor, Read};
use sxd_document::{Package, dom::Element, parser};
use zip::ZipArchive;

const INVALID: &str = "Cannot read this workbook. Save it again as .xlsx, without a password.";
const DATES: &str = "Format date and time columns as text before exporting the workbook.";
const PART: u64 = 16 << 20;

type Zip = ZipArchive<Cursor<Vec<u8>>>;

fn part(zip: &mut Zip, name: &str) -> Result<Option<Package>, &'static str> {
    let Ok(member) = zip.by_name(name) else {
        return Ok(None);
    };
    let mut text = String::new();
    let read = member.take(PART + 1).read_to_string(&mut text);
    if text.len() as u64 > PART {
        return Err("Use a workbook with sheets up to 16 MiB.");
    }
    read.map_err(|_| INVALID)?;
    parser::parse(text.trim_start_matches('\u{feff}'))
        .map(Some)
        .map_err(|_| INVALID)
}

fn each<'a>(package: &'a Package, name: &'a str) -> impl Iterator<Item = Element<'a>> {
    let mut open: Vec<Element<'a>> = package
        .as_document()
        .root()
        .children()
        .into_iter()
        .filter_map(|child| child.element())
        .collect();
    std::iter::from_fn(move || {
        while let Some(element) = open.pop() {
            open.extend(inside(element).collect::<Vec<_>>().into_iter().rev());
            if element.name().local_part() == name {
                return Some(element);
            }
        }
        None
    })
}

fn inside(element: Element<'_>) -> impl Iterator<Item = Element<'_>> {
    element
        .children()
        .into_iter()
        .filter_map(|child| child.element())
}

/// The text of a cell or shared string, without the reading aid some languages add.
fn words(element: Element<'_>) -> String {
    inside(element)
        .map(|child| match child.name().local_part() {
            "t" | "v" => child
                .children()
                .into_iter()
                .filter_map(|c| c.text())
                .map(|text| text.text())
                .collect(),
            "r" | "is" => words(child),
            _ => String::new(),
        })
        .collect()
}

/// Which cell styles show a date. Their cells hold a day count nobody would recognise.
fn dates(styles: Option<&Package>) -> Vec<bool> {
    let Some(styles) = styles else {
        return vec![];
    };
    let custom: HashMap<&str, bool> = each(styles, "numFmt")
        .filter_map(|format| {
            let code = format.attribute_value("formatCode")?;
            // Colours, conditions and quoted words are not part of the pattern.
            let (mut quoted, mut plain) = (false, String::new());
            for c in code.chars() {
                match c {
                    '"' | '[' | ']' => quoted = !quoted,
                    c if !quoted => plain.push(c.to_ascii_lowercase()),
                    _ => {}
                }
            }
            let date = plain != "general" && plain.contains(['d', 'm', 'y', 'h', 's']);
            Some((format.attribute_value("numFmtId")?, date))
        })
        .collect();
    each(styles, "cellXfs")
        .flat_map(inside)
        .map(|style| {
            let id = style.attribute_value("numFmtId").unwrap_or("0");
            custom.get(id).copied().unwrap_or_else(|| {
                id.parse()
                    .is_ok_and(|id: u32| matches!(id, 14..=22 | 45..=47))
            })
        })
        .collect()
}

fn column(cell: &str) -> Option<usize> {
    let letters = cell.bytes().take_while(u8::is_ascii_uppercase);
    let index = letters.fold(0_usize, |n, c| {
        n.saturating_mul(26)
            .saturating_add(usize::from(c - b'A') + 1)
    });
    (1..=16_384).contains(&index).then(|| index - 1)
}

pub(super) fn rows(encoded: &str, most: usize) -> Result<Vec<Vec<String>>, &'static str> {
    let bytes = base64url::from_standard(encoded.trim()).ok_or(INVALID)?;
    let mut zip = ZipArchive::new(Cursor::new(bytes)).map_err(|_| INVALID)?;
    if zip.len() > 1000 {
        return Err(INVALID);
    }
    let book = part(&mut zip, "xl/workbook.xml")?.ok_or(INVALID)?;
    let links = part(&mut zip, "xl/_rels/workbook.xml.rels")?.ok_or(INVALID)?;
    let sheet = each(&book, "sheet")
        .find(|sheet| {
            sheet
                .attribute_value("state")
                .is_none_or(|s| s == "visible")
        })
        .ok_or(INVALID)?;
    let id = sheet
        .attributes()
        .into_iter()
        .find(|a| a.name().local_part() == "id")
        .ok_or(INVALID)?;
    let target = each(&links, "Relationship")
        .find(|link| link.attribute_value("Id") == Some(id.value()))
        .and_then(|link| link.attribute_value("Target"))
        .ok_or(INVALID)?;
    let path = target
        .strip_prefix('/')
        .map_or_else(|| format!("xl/{target}"), str::to_owned);
    let sheet = part(&mut zip, &path)?.ok_or(INVALID)?;
    let shared: Vec<String> = part(&mut zip, "xl/sharedStrings.xml")?
        .map(|strings| each(&strings, "si").map(words).collect())
        .unwrap_or_default();
    let dates = dates(part(&mut zip, "xl/styles.xml")?.as_ref());
    let mut rows = vec![];
    let mut size = 0;
    for row in each(&sheet, "row") {
        let mut cells: Vec<String> = vec![];
        for cell in inside(row).filter(|c| c.name().local_part() == "c") {
            let at = cell
                .attribute_value("r")
                .map_or(Some(cells.len()), column)
                .ok_or(INVALID)?;
            let value = value(cell, &shared, &dates)?;
            if value.is_empty() {
                continue;
            }
            if at >= cells.len() {
                cells.resize(at + 1, String::new());
            }
            size += value.len() + 24;
            cells[at] = value;
        }
        if cells.is_empty() {
            continue;
        }
        size += cells.len() * 24;
        // A shared string is stored once and can be used by every cell.
        if size > 32 << 20 {
            return Err("Use a sheet with up to 32 MiB of text.");
        }
        rows.push(cells);
        if rows.len() == most {
            break;
        }
    }
    Ok(rows)
}

fn value(cell: Element<'_>, shared: &[String], dates: &[bool]) -> Result<String, &'static str> {
    let text = words(cell);
    Ok(match cell.attribute_value("t").unwrap_or("n") {
        _ if text.is_empty() => text,
        "s" => text
            .parse()
            .ok()
            .and_then(|index: usize| shared.get(index))
            .ok_or(INVALID)?
            .clone(),
        "b" => (text == "1").to_string(),
        "e" => return Err("Fix the cells that show an error, such as #N/A."),
        "d" => return Err(DATES),
        "n" => {
            let style = cell.attribute_value("s").and_then(|s| s.parse().ok());
            if style.is_some_and(|s: usize| dates.get(s) == Some(&true)) {
                return Err(DATES);
            }
            // Excel writes 1E3 and 0.30000000000000004 for what it shows as 1000 and 0.3.
            let number: f64 = text.parse().map_err(|_| INVALID)?;
            let shown: f64 = format!("{number:.14e}").parse().map_err(|_| INVALID)?;
            shown.to_string()
        }
        _ => text,
    })
}

#[cfg(test)]
mod tests {
    use super::super::{Dataset, rows};
    use std::io::{Cursor, Write};

    fn workbook(cells: &str) -> String {
        let mut zip = zip::ZipWriter::new(Cursor::new(vec![]));
        for (name, text) in [
            (
                "xl/workbook.xml",
                r#"<workbook xmlns:r="urn:r"><sheets><sheet name="Old" state="hidden" r:id="a"/><sheet name="Ships" r:id="b"/></sheets></workbook>"#,
            ),
            (
                "xl/_rels/workbook.xml.rels",
                r#"<Relationships><Relationship Id="a" Target="worksheets/none.xml"/><Relationship Id="b" Target="worksheets/sheet2.xml"/></Relationships>"#,
            ),
            (
                "xl/sharedStrings.xml",
                "<sst><si><t>ship</t></si><si><r><t>Ke</t></r><r><t>lp</t></r></si></sst>",
            ),
            (
                "xl/styles.xml",
                r#"<styleSheet><numFmts><numFmt numFmtId="170" formatCode="0.0&quot; days&quot;"/></numFmts><cellXfs><xf numFmtId="0"/><xf numFmtId="14"/><xf numFmtId="170"/></cellXfs></styleSheet>"#,
            ),
            ("xl/worksheets/sheet2.xml", cells),
        ] {
            zip.start_file(name, zip::write::SimpleFileOptions::default())
                .unwrap();
            zip.write_all(text.as_bytes()).unwrap();
        }
        data_encoding::BASE64.encode(&zip.finish().unwrap().into_inner())
    }

    fn read(row: &str) -> Result<Vec<Vec<String>>, &'static str> {
        let head = r#"<row><c r="A1" t="s"><v>0</v></c><c r="B1" t="inlineStr"><is><t>berth</t></is></c><c r="C1" t="str"><v>docked</v></c></row>"#;
        let sheet = format!("<worksheet><sheetData>{head}{row}</sheetData></worksheet>");
        let rows = rows(Some(Dataset::Xlsx(workbook(&sheet))))?;
        Ok(rows
            .into_iter()
            .map(|row| row.into_iter().map(|p| p.value).collect())
            .collect())
    }

    #[test]
    fn a_workbook_gives_the_values_people_see() {
        let row = r#"<row><c r="A2" t="s"><v>1</v></c><c r="B2" s="2"><v>0.30000000000000004</v></c><c r="C2" t="b"><v>1</v></c></row>
            <row><c r="C3" t="b"><v>0</v></c></row><row><c r="A4"/></row>"#;
        assert_eq!(
            read(row).unwrap(),
            [["Kelp", "0.3", "true"], ["", "", "false"]]
        );
        for (cell, reason) in [
            (r#"<c r="A2" s="1"><v>46000</v></c>"#, "date"),
            (r##"<c r="A2" t="e"><v>#N/A</v></c>"##, "error"),
            (r#"<c r="D2"><v>1</v></c>"#, "Name every column"),
        ] {
            let refused = read(&format!("<row>{cell}</row>")).unwrap_err();
            assert!(refused.contains(reason), "{refused}");
        }
        assert!(rows(Some(Dataset::Xlsx("bm90IGEgemlw".into()))).is_err());
    }

    #[test]
    fn saved_query_rows_are_whole_or_refused() {
        let ask = |text: &str| rows(Some(Dataset::Json(text.into())));
        let whole = ask(r#"{"type":"rows","columns":["ship","berth"],"rows":[["Kelp",7]],"truncated":false,"changed":null}"#).unwrap();
        assert_eq!((&*whole[0][1].key, &*whole[0][1].value), ("berth", "7"));
        for text in [
            r#"{"columns":["a"],"rows":[["1"]],"truncated":true}"#,
            r#"{"columns":["password"],"rows":[["[redacted]"]],"truncated":false}"#,
            r#"{"columns":["a"],"rows":[[null]],"truncated":false}"#,
        ] {
            assert!(ask(text).is_err());
        }
    }
}
