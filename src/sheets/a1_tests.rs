use super::a1::{parse_a1_cell, parse_a1_range, A1Cell, A1Range};

fn range(
    sheet: Option<&str>,
    start_row: Option<i64>,
    end_row: Option<i64>,
    start_column: Option<i64>,
    end_column: Option<i64>,
) -> A1Range {
    A1Range {
        sheet: sheet.map(str::to_string),
        start_row,
        end_row,
        start_column,
        end_column,
    }
}

#[test]
fn parses_bounded_range_with_sheet_name() {
    assert_eq!(
        parse_a1_range("Sales!A1:C13").unwrap(),
        range(Some("Sales"), Some(0), Some(13), Some(0), Some(3))
    );
}

#[test]
fn parses_quoted_sheet_name_with_escaped_quote() {
    assert_eq!(
        parse_a1_range("'Bob''s data'!$B$2:$D$5").unwrap(),
        range(Some("Bob's data"), Some(1), Some(5), Some(1), Some(4))
    );
}

#[test]
fn parses_whole_columns_and_multi_letter_columns() {
    assert_eq!(
        parse_a1_range("A:B").unwrap(),
        range(None, None, None, Some(0), Some(2))
    );
    assert_eq!(
        parse_a1_range("Z1:AB2").unwrap(),
        range(None, Some(0), Some(2), Some(25), Some(28))
    );
}

#[test]
fn parses_single_cell_as_one_cell_range() {
    assert_eq!(
        parse_a1_range("B2").unwrap(),
        range(None, Some(1), Some(2), Some(1), Some(2))
    );
}

#[test]
fn rejects_reversed_and_malformed_ranges() {
    assert!(parse_a1_range("C5:A1").is_err());
    assert!(parse_a1_range("A1:").is_err());
    assert!(parse_a1_range("A0:B2").is_err());
    assert!(parse_a1_range("'Open!A1:B2").is_err());
    assert!(parse_a1_range("1A:B2").is_err());
    assert!(parse_a1_range("").is_err());
}

#[test]
fn parses_cell_with_and_without_sheet() {
    assert_eq!(
        parse_a1_cell("Summary!E2").unwrap(),
        A1Cell {
            sheet: Some("Summary".into()),
            row: 1,
            column: 4
        }
    );
    assert_eq!(
        parse_a1_cell("a1").unwrap(),
        A1Cell {
            sheet: None,
            row: 0,
            column: 0
        }
    );
    assert!(parse_a1_cell("E").is_err());
}
