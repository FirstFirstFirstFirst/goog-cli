use anyhow::{bail, Context, Result};

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct A1Range {
    pub sheet: Option<String>,
    pub start_row: Option<i64>,
    pub end_row: Option<i64>,
    pub start_column: Option<i64>,
    pub end_column: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct A1Cell {
    pub sheet: Option<String>,
    pub row: i64,
    pub column: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct CellRef {
    row: Option<i64>,
    column: Option<i64>,
}

pub(crate) fn parse_a1_range(input: &str) -> Result<A1Range> {
    let (sheet, cells) = split_sheet(input)?;
    let (start, end) = match cells.split_once(':') {
        Some((start, end)) => (parse_cell_ref(start)?, parse_cell_ref(end)?),
        None => {
            let cell = parse_cell_ref(cells)?;
            if cell.row.is_none() || cell.column.is_none() {
                bail!("Range {input:?} must name a cell such as A1 or a span such as A1:B6");
            }
            (cell, cell)
        }
    };
    if start.row.is_none() && start.column.is_none() {
        bail!("Range {input:?} has an empty start cell");
    }
    if end.row.is_none() && end.column.is_none() {
        bail!("Range {input:?} has an empty end cell");
    }
    let range = A1Range {
        sheet,
        start_row: start.row,
        end_row: end.row.map(|row| row + 1),
        start_column: start.column,
        end_column: end.column.map(|column| column + 1),
    };
    if let (Some(start), Some(end)) = (range.start_row, range.end_row) {
        if end <= start {
            bail!("Range {input:?} ends above its start row");
        }
    }
    if let (Some(start), Some(end)) = (range.start_column, range.end_column) {
        if end <= start {
            bail!("Range {input:?} ends left of its start column");
        }
    }
    Ok(range)
}

pub(crate) fn parse_a1_cell(input: &str) -> Result<A1Cell> {
    let (sheet, cell) = split_sheet(input)?;
    let parsed = parse_cell_ref(cell)?;
    let (Some(row), Some(column)) = (parsed.row, parsed.column) else {
        bail!("Cell {input:?} must name one cell such as E2 or Summary!E2");
    };
    Ok(A1Cell { sheet, row, column })
}

fn split_sheet(input: &str) -> Result<(Option<String>, &str)> {
    let input = input.trim();
    if input.is_empty() {
        bail!("A1 notation cannot be empty");
    }
    if let Some(quoted) = input.strip_prefix('\'') {
        let mut title = String::new();
        let mut chars = quoted.char_indices();
        while let Some((index, character)) = chars.next() {
            if character != '\'' {
                title.push(character);
                continue;
            }
            if quoted[index + 1..].starts_with('\'') {
                title.push('\'');
                chars.next();
                continue;
            }
            let rest = quoted[index + 1..]
                .strip_prefix('!')
                .with_context(|| format!("expected ! after the quoted Sheet name in {input:?}"))?;
            return Ok((Some(title), rest));
        }
        bail!("unterminated quoted Sheet name in {input:?}");
    }
    match input.rsplit_once('!') {
        Some((sheet, cells)) if !sheet.is_empty() => Ok((Some(sheet.to_string()), cells)),
        Some(_) => bail!("empty Sheet name in {input:?}"),
        None => Ok((None, input)),
    }
}

fn parse_cell_ref(input: &str) -> Result<CellRef> {
    let cleaned: String = input.chars().filter(|c| *c != '$').collect();
    let letters_end = cleaned
        .find(|c: char| !c.is_ascii_alphabetic())
        .unwrap_or(cleaned.len());
    let (letters, digits) = cleaned.split_at(letters_end);
    if !digits.chars().all(|c| c.is_ascii_digit()) {
        bail!("invalid cell reference {input:?}");
    }
    let column = if letters.is_empty() {
        None
    } else {
        Some(column_index(letters))
    };
    let row = if digits.is_empty() {
        None
    } else {
        let number: i64 = digits
            .parse()
            .with_context(|| format!("invalid row number in {input:?}"))?;
        if number < 1 {
            bail!("row numbers start at 1 in {input:?}");
        }
        Some(number - 1)
    };
    Ok(CellRef { row, column })
}

fn column_index(letters: &str) -> i64 {
    letters.chars().fold(0_i64, |index, letter| {
        index * 26 + i64::from(letter.to_ascii_uppercase() as u8 - b'A' + 1)
    }) - 1
}
