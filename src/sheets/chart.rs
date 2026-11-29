use anyhow::{bail, Result};
use serde::Serialize;
use serde_json::{json, Map, Value};

use crate::cli::SheetsChartType;

use super::a1::{A1Cell, A1Range};

pub(crate) const CHART_METADATA_FIELDS: &str =
    "sheets(properties(sheetId,title,sheetType),charts(chartId,spec))";

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct SheetSummary {
    pub sheet_id: i64,
    pub title: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ChartSummary {
    pub chart_id: i64,
    pub sheet_id: i64,
    pub sheet_title: String,
    pub own_sheet: bool,
    pub chart_type: String,
    pub title: Option<String>,
}

pub(crate) enum ChartPlacement<'a> {
    Anchor(Option<&'a A1Cell>),
    NewSheet,
}

pub(crate) struct ChartRequest<'a> {
    pub chart_type: SheetsChartType,
    pub title: Option<&'a str>,
    pub source: &'a A1Range,
    pub header_rows: i64,
    pub placement: ChartPlacement<'a>,
}

pub(crate) fn sheet_summaries(spreadsheet: &Value) -> Vec<SheetSummary> {
    sheets(spreadsheet)
        .filter_map(|sheet| {
            let properties = sheet.get("properties")?;
            Some(SheetSummary {
                sheet_id: properties
                    .get("sheetId")
                    .and_then(Value::as_i64)
                    .unwrap_or(0),
                title: properties.get("title")?.as_str()?.to_string(),
            })
        })
        .collect()
}

pub(crate) fn chart_summaries(spreadsheet: &Value) -> Vec<ChartSummary> {
    sheets(spreadsheet)
        .flat_map(|sheet| {
            let properties = sheet.get("properties");
            let sheet_id = properties
                .and_then(|properties| properties.get("sheetId"))
                .and_then(Value::as_i64)
                .unwrap_or(0);
            let sheet_title = properties
                .and_then(|properties| properties.get("title"))
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_string();
            let own_sheet = properties
                .and_then(|properties| properties.get("sheetType"))
                .and_then(Value::as_str)
                == Some("OBJECT");
            sheet
                .get("charts")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .filter_map(move |chart| {
                    let spec = chart.get("spec");
                    Some(ChartSummary {
                        chart_id: chart.get("chartId")?.as_i64()?,
                        sheet_id,
                        sheet_title: sheet_title.clone(),
                        own_sheet,
                        chart_type: spec.map(chart_type_name).unwrap_or_default(),
                        title: spec
                            .and_then(|spec| spec.get("title"))
                            .and_then(Value::as_str)
                            .map(str::to_string),
                    })
                })
        })
        .collect()
}

pub(crate) fn resolve_sheet<'a>(
    sheets: &'a [SheetSummary],
    title: Option<&str>,
) -> Result<&'a SheetSummary> {
    match title {
        Some(title) => match sheets.iter().find(|sheet| sheet.title == title) {
            Some(sheet) => Ok(sheet),
            None => bail!(
                "Spreadsheet has no Sheet named {title:?}; available Sheets: {}",
                sheet_title_list(sheets)
            ),
        },
        None => match sheets.first() {
            Some(sheet) => Ok(sheet),
            None => bail!("Spreadsheet has no Sheets"),
        },
    }
}

pub(crate) fn add_chart_request_body(
    sheets: &[SheetSummary],
    request: &ChartRequest<'_>,
) -> Result<Value> {
    let source = request.source;
    let data_sheet = resolve_sheet(sheets, source.sheet.as_deref())?;
    let (Some(start_column), Some(end_column)) = (source.start_column, source.end_column) else {
        bail!("--range must name its columns, such as A1:B6");
    };
    let column_count = end_column - start_column;
    if column_count < 2 {
        bail!("--range needs a label column and at least one data column");
    }
    if request.chart_type == SheetsChartType::Pie && column_count != 2 {
        bail!("a pie chart takes exactly two columns: labels and values");
    }

    let position = match request.placement {
        ChartPlacement::NewSheet => json!({ "newSheet": true }),
        ChartPlacement::Anchor(Some(cell)) => {
            let anchor_sheet = match cell.sheet.as_deref() {
                Some(title) => resolve_sheet(sheets, Some(title))?,
                None => data_sheet,
            };
            overlay_position(anchor_sheet.sheet_id, cell.row, cell.column)
        }
        ChartPlacement::Anchor(None) => overlay_position(
            data_sheet.sheet_id,
            source.start_row.unwrap_or(0),
            end_column,
        ),
    };

    let mut spec = match request.chart_type {
        SheetsChartType::Pie => pie_chart_spec(data_sheet.sheet_id, source, request.header_rows)?,
        chart_type => {
            basic_chart_spec(chart_type, data_sheet.sheet_id, source, request.header_rows)
        }
    };
    if let Some(title) = request.title {
        spec["title"] = json!(title);
    }

    Ok(json!({
        "requests": [
            {
                "addChart": {
                    "chart": {
                        "spec": spec,
                        "position": position
                    }
                }
            }
        ]
    }))
}

pub(crate) fn delete_chart_request_body(chart: &ChartSummary) -> Value {
    let request = if chart.own_sheet {
        json!({ "deleteSheet": { "sheetId": chart.sheet_id } })
    } else {
        json!({ "deleteEmbeddedObject": { "objectId": chart.chart_id } })
    };
    json!({ "requests": [request] })
}

pub(crate) fn find_chart(charts: &[ChartSummary], chart_id: i64) -> Result<&ChartSummary> {
    match charts.iter().find(|chart| chart.chart_id == chart_id) {
        Some(chart) => Ok(chart),
        None => bail!(
            "Spreadsheet has no chart with ID {chart_id}; run `goog sheets chart list SPREADSHEET_ID` to see chart IDs"
        ),
    }
}

fn sheets(spreadsheet: &Value) -> impl Iterator<Item = &Value> {
    spreadsheet
        .get("sheets")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
}

fn sheet_title_list(sheets: &[SheetSummary]) -> String {
    sheets
        .iter()
        .map(|sheet| format!("{:?}", sheet.title))
        .collect::<Vec<_>>()
        .join(", ")
}

fn chart_type_name(spec: &Value) -> String {
    if let Some(chart_type) = spec
        .get("basicChart")
        .and_then(|basic| basic.get("chartType"))
        .and_then(Value::as_str)
    {
        return chart_type.to_ascii_lowercase();
    }
    spec.as_object()
        .and_then(|spec| {
            spec.keys()
                .find_map(|key| key.strip_suffix("Chart").map(str::to_string))
        })
        .unwrap_or_default()
}

fn overlay_position(sheet_id: i64, row: i64, column: i64) -> Value {
    json!({
        "overlayPosition": {
            "anchorCell": {
                "sheetId": sheet_id,
                "rowIndex": row,
                "columnIndex": column
            }
        }
    })
}

fn column_source(
    sheet_id: i64,
    start_row: Option<i64>,
    end_row: Option<i64>,
    column: i64,
) -> Value {
    let mut range = Map::new();
    range.insert("sheetId".into(), json!(sheet_id));
    if let Some(start_row) = start_row {
        range.insert("startRowIndex".into(), json!(start_row));
    }
    if let Some(end_row) = end_row {
        range.insert("endRowIndex".into(), json!(end_row));
    }
    range.insert("startColumnIndex".into(), json!(column));
    range.insert("endColumnIndex".into(), json!(column + 1));
    json!({ "sourceRange": { "sources": [Value::Object(range)] } })
}

fn basic_chart_spec(
    chart_type: SheetsChartType,
    sheet_id: i64,
    source: &A1Range,
    header_rows: i64,
) -> Value {
    let (api_type, target_axis) = match chart_type {
        SheetsChartType::Bar => ("BAR", "BOTTOM_AXIS"),
        SheetsChartType::Line => ("LINE", "LEFT_AXIS"),
        SheetsChartType::Column | SheetsChartType::Pie => ("COLUMN", "LEFT_AXIS"),
    };
    let start_column = source.start_column.unwrap_or(0);
    let end_column = source.end_column.unwrap_or(start_column + 1);
    let series: Vec<Value> = (start_column + 1..end_column)
        .map(|column| {
            json!({
                "series": column_source(sheet_id, source.start_row, source.end_row, column),
                "targetAxis": target_axis
            })
        })
        .collect();
    json!({
        "basicChart": {
            "chartType": api_type,
            "legendPosition": "BOTTOM_LEGEND",
            "headerCount": header_rows,
            "domains": [
                {
                    "domain": column_source(sheet_id, source.start_row, source.end_row, start_column)
                }
            ],
            "series": series
        }
    })
}

fn pie_chart_spec(sheet_id: i64, source: &A1Range, header_rows: i64) -> Result<Value> {
    let start_row = source.start_row.unwrap_or(0) + header_rows;
    if source.end_row.is_some_and(|end_row| end_row <= start_row) {
        bail!("--range has no data rows below its {header_rows} header row(s)");
    }
    let start_column = source.start_column.unwrap_or(0);
    Ok(json!({
        "pieChart": {
            "legendPosition": "RIGHT_LEGEND",
            "domain": column_source(sheet_id, Some(start_row), source.end_row, start_column),
            "series": column_source(sheet_id, Some(start_row), source.end_row, start_column + 1)
        }
    }))
}
