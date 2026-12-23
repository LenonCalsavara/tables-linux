//! XLSX exchange. Workbooks are snapshots, never backing files for live tables.
use crate::app::{App, now_serial};
use crate::engine::{
    Calc, Cell, Format, HAlign, Pos, Sheet, Style, Value, date,
    functions::FUNCTIONS,
    parse,
    refs::{MAX_COLS, MAX_ROWS},
};
use crate::store::Doc;
use calamine::{DataRef, Reader, SheetType, Xlsx, open_workbook};
use rune::Tx;
use rust_xlsxwriter::{Format as XFormat, FormatAlign, Formula, Workbook};
use std::collections::HashSet;
use std::path::Path;

pub fn is_xlsx(path: &Path) -> bool {
    path.extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("xlsx"))
}

#[derive(Default)]
pub struct Import {
    pub(crate) sheets: Vec<(String, Sheet)>,
    cached: usize,
    missing: usize,
}

impl Import {
    pub fn warning(&self) -> Option<String> {
        (self.cached + self.missing > 0).then(|| format!(
            "Unsupported formulas: {} replaced by saved results (possibly outdated), {} without results kept as text.",
            self.cached, self.missing
        ))
    }

    pub fn insert(self, app: &mut App, tx: &mut Tx) -> Vec<String> {
        let mut ids = Vec::new();
        for (name, sheet) in self.sheets.into_iter().rev() {
            app.new_doc(&name, sheet, tx);
            ids.push(app.doc().id.clone());
        }
        ids.reverse();
        ids
    }
}

fn supported(expr: &parse::Expr) -> bool {
    use parse::Expr::*;
    match expr {
        Call(name, args) => {
            FUNCTIONS.iter().any(|f| f.name.eq_ignore_ascii_case(name))
                && args.iter().all(supported)
        }
        Neg(a) | Plus(a) | Percent(a) => supported(a),
        Binary(_, a, b) => supported(a) && supported(b),
        Err(_) => false,
        _ => true,
    }
}

fn literal(value: DataRef<'_>) -> Cell {
    let (input, format) = match value {
        DataRef::DateTime(d) if d.is_datetime() => {
            let (y, m, day, h, min, s, ms) = d.to_ymd_hms_milli();
            let serial = date::serial(y.into(), m.into(), day.into())
                + (h as f64 * 3600.0 + min as f64 * 60.0 + s as f64 + ms as f64 / 1000.0) / 86400.0;
            (serial.to_string(), Format::Date)
        }
        DataRef::DateTime(d) => (d.as_f64().to_string(), Format::Number),
        DataRef::DateTimeIso(s) => match date::parse(&s) {
            Some(n) => (n.to_string(), Format::Date),
            None => (s, Format::Text),
        },
        DataRef::Int(_) | DataRef::Float(_) | DataRef::Bool(_) => {
            (calamine::Data::from(value).to_string(), Format::Auto)
        }
        _ => (calamine::Data::from(value).to_string(), Format::Text),
    };
    Cell {
        input: input.into(),
        style: Style {
            format,
            ..Default::default()
        },
    }
}

fn apply_style(cell: &mut Cell, source: &calamine::Style) {
    use calamine::HorizontalAlignment as Align;
    if let Some(font) = &source.font {
        cell.style.bold = font.is_bold();
        cell.style.italic = font.is_italic();
    }
    cell.style.align = match source.alignment.as_ref().map(|a| &a.horizontal) {
        Some(Align::Left) => Some(HAlign::Left),
        Some(Align::Center) => Some(HAlign::Center),
        Some(Align::Right) => Some(HAlign::Right),
        _ => None,
    };
    if cell.style.format == Format::Auto
        && let Some(n) = &source.number_format
    {
        let code = n.format_code.split(';').next().unwrap_or_default();
        if matches!(n.format_id, Some(9 | 10)) || code.contains('%') {
            cell.style.format = Format::Percent;
            cell.style.decimals = Some(code.split_once('.').map_or(0, |(_, fraction)| {
                fraction.chars().take_while(|c| *c == '0').count().min(10) as u8
            }));
        }
    }
}

// Excel marks newer functions with a prefix that Tables doesn't use.
// Leave string literals (including doubled quotes) unchanged.
fn normalize(raw: &str) -> String {
    let raw = raw.strip_prefix('=').unwrap_or(raw);
    raw.split('"')
        .enumerate()
        .map(|(i, part)| {
            if i % 2 == 0 {
                part.replace("_xlfn.", "").replace("_xlws.", "")
            } else {
                part.to_owned()
            }
        })
        .collect::<Vec<_>>()
        .join("\"")
}

pub fn read(path: &Path) -> Result<Import, String> {
    if !is_xlsx(path) || !path.is_file() {
        return Err("Choose an existing .xlsx file.".into());
    }
    let mut book: Xlsx<_> = open_workbook(path).map_err(|e: calamine::XlsxError| e.to_string())?;
    let names: Vec<_> = book
        .sheets_metadata()
        .iter()
        .filter(|s| s.typ == SheetType::WorkSheet)
        .map(|s| s.name.clone())
        .collect();
    if names.is_empty() {
        return Err("No worksheets found.".into());
    }
    let mut result = Import::default();
    for name in names {
        let mut sheet = Sheet::default();
        let styles = book.worksheet_style(&name).map_err(|e| e.to_string())?;
        let mut reader = book
            .worksheet_cells_reader(&name)
            .map_err(|e| e.to_string())?;
        while let Some(record) = reader.next_cell_with_formula().map_err(|e| e.to_string())? {
            let (row, col) = record.pos;
            if record.formula.is_none() && matches!(record.value, DataRef::Empty) {
                continue;
            }
            if row >= MAX_ROWS || col >= MAX_COLS {
                return Err(format!(
                    "{name} exceeds the Tables limit of {MAX_ROWS} rows and {MAX_COLS} columns."
                ));
            }
            let empty = matches!(record.value, DataRef::Empty);
            let mut cell = literal(record.value);
            if let Some(raw) = record.formula {
                let formula = normalize(&raw);
                if parse::parse(&formula).is_ok_and(|expr| supported(&expr)) {
                    cell.input = format!("={formula}").into();
                    if cell.style.format != Format::Date {
                        cell.style.format = Format::Auto;
                    }
                } else if empty {
                    result.missing += 1;
                    cell.input = format!("={formula}").into();
                    cell.style.format = Format::Text;
                } else {
                    result.cached += 1;
                }
            }
            if let Some(style) = styles.get(record.pos) {
                apply_style(&mut cell, style);
            }
            sheet.put(Pos::new(col, row), cell);
        }
        result.sheets.push((name, sheet));
    }
    Ok(result)
}

fn sheet_name(title: &str, used: &mut HashSet<String>) -> String {
    let clean = title.replace(['[', ']', ':', '*', '?', '/', '\\'], "_");
    let base = clean.trim().trim_matches('\'');
    let base = if base.is_empty() || base.eq_ignore_ascii_case("history") {
        "Table"
    } else {
        base
    };
    for i in 1.. {
        let suffix = if i == 1 {
            String::new()
        } else {
            format!(" ({i})")
        };
        let mut name: String = base.chars().take(31 - suffix.len()).collect();
        name = name.trim_end_matches('\'').to_owned() + &suffix;
        if used.insert(name.to_lowercase()) {
            return name;
        }
    }
    unreachable!()
}

fn format(style: Style) -> XFormat {
    let mut f = XFormat::new();
    if style.bold {
        f = f.set_bold()
    }
    if style.italic {
        f = f.set_italic()
    }
    if let Some(a) = style.align {
        f = f.set_align(match a {
            HAlign::Left => FormatAlign::Left,
            HAlign::Center => FormatAlign::Center,
            HAlign::Right => FormatAlign::Right,
        });
    }
    if let Some(c) = style.color {
        f = f.set_font_color(&crate::theme::theme(false).ink(c).hex()[..7])
    }
    if let Some(c) = style.fill {
        f = f.set_background_color(&crate::theme::theme(false).fill(c).hex()[..7])
    }
    let places = style.decimals.unwrap_or(2);
    let frac = if places == 0 {
        String::new()
    } else {
        format!(".{}", "0".repeat(places as usize))
    };
    match style.format {
        Format::Date => f.set_num_format("yyyy-mm-dd"),
        Format::Number => f.set_num_format(format!("#,##0{frac}")),
        Format::Currency => f.set_num_format(format!("$#,##0{frac}")),
        Format::Percent => f.set_num_format(format!("0{frac}%")),
        Format::Text => f.set_num_format("@"),
        Format::Auto => f,
    }
}

fn workbook(docs: &[&Doc]) -> Result<Workbook, rust_xlsxwriter::XlsxError> {
    let mut book = Workbook::new();
    let mut names = HashSet::new();
    for doc in docs {
        let ws = book.add_worksheet();
        ws.set_name(sheet_name(&doc.title, &mut names))?;
        if doc.sheet.header {
            ws.set_freeze_panes(1, 0)?;
        }
        for (&col, &width) in doc.sheet.widths() {
            ws.set_column_width_pixels(col as u16, width as u32)?;
        }
        let mut calc = Calc::default();
        calc.run(&doc.sheet, now_serial());
        for (&p, cell) in doc.sheet.cells() {
            let (r, c) = (p.row, p.col as u16);
            let f = format(cell.style);
            let v = calc.value(p);
            if cell.is_formula()
                && parse::parse(&cell.input[1..]).is_ok_and(|expr| supported(&expr))
            {
                let cached = match v {
                    Value::Num(n) => n.to_string(),
                    Value::Bool(b) => b.to_string().to_uppercase(),
                    Value::Text(s) => s.to_string(),
                    Value::Err(e) => e.text().to_owned(),
                    Value::Empty => String::new(),
                };
                ws.write_formula_with_format(
                    r,
                    c,
                    Formula::new(&*cell.input).set_result(cached),
                    &f,
                )?;
            } else {
                match v {
                    Value::Num(n) => ws.write_number_with_format(r, c, n, &f)?,
                    Value::Bool(b) => ws.write_boolean_with_format(r, c, b, &f)?,
                    Value::Text(s) => ws.write_string_with_format(r, c, &*s, &f)?,
                    Value::Err(_) => ws.write_string_with_format(r, c, &*cell.input, &f)?,
                    Value::Empty => ws.write_blank(r, c, &f)?,
                };
            }
        }
    }
    Ok(book)
}

pub fn write(path: &Path, docs: &[&Doc], overwrite: bool) -> Result<(), String> {
    if !is_xlsx(path) || docs.is_empty() {
        return Err("Choose tables and an .xlsx destination.".into());
    }
    let mut tmp = tempfile::NamedTempFile::new_in(path.parent().unwrap_or(Path::new(".")))
        .map_err(|e| e.to_string())?;
    workbook(docs)
        .map_err(|e| e.to_string())?
        .save_to_writer(tmp.as_file_mut())
        .map_err(|e| e.to_string())?;
    if overwrite {
        tmp.persist(path)
    } else {
        tmp.persist_noclobber(path)
    }
    .map_err(|e| e.to_string())?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_fit_excel_and_do_not_collide() {
        let mut names = HashSet::new();
        assert_eq!(sheet_name("A/B", &mut names), "A_B");
        assert_eq!(sheet_name("a:b", &mut names), "a_b (2)");
        let long = "á".repeat(45);
        assert_eq!(sheet_name(&long, &mut names).chars().count(), 31);
        let second = sheet_name(&long, &mut names);
        assert_eq!(second.chars().count(), 31);
        assert!(second.ends_with(" (2)"));
    }

    #[test]
    fn excel_function_prefixes_do_not_change_quoted_strings() {
        let formula = normalize(r#"=_xlfn.XLOOKUP("_xlfn.",A1:A2,B1:B2)"#);
        assert_eq!(formula, r#"XLOOKUP("_xlfn.",A1:A2,B1:B2)"#);
        assert!(supported(&parse::parse(&formula).unwrap()));
    }
}
