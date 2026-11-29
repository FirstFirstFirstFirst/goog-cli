use serde_json::json;

use crate::cli::SheetsChartType;

use super::a1::{parse_a1_cell, parse_a1_range};
use super::chart::{
    add_chart_request_body, chart_summaries, delete_chart_request_body, find_chart,
    sheet_summaries, ChartPlacement, ChartRequest, ChartSummary, SheetSummary,
};

fn sheets() -> Vec<SheetSummary> {
    vec![
        SheetSummary {
            sheet_id: 0,
            title: "Sales".into(),
        },
        SheetSummary {
            sheet_id: 42,
            title: "Summary".into(),
        },
    ]
}

fn column(column: i64, start_row: i64, end_row: i64, sheet_id: i64) -> serde_json::Value {
    json!({
        "sourceRange": {
            "sources": [{
                "sheetId": sheet_id,
                "startRowIndex": start_row,
                "endRowIndex": end_row,
                "startColumnIndex": column,
                "endColumnIndex": column + 1
            }]
        }
    })
}

#[test]
fn column_chart_beside_data_uses_one_series_per_data_column() {
    let source = parse_a1_range("Sales!A1:C6").unwrap();
    let body = add_chart_request_body(
        &sheets(),
        &ChartRequest {
            chart_type: SheetsChartType::Column,
            title: Some("Monthly sales"),
            source: &source,
            header_rows: 1,
            placement: ChartPlacement::Anchor(None),
        },
    )
    .unwrap();

    assert_eq!(
        body,
        json!({
            "requests": [{
                "addChart": {
                    "chart": {
                        "spec": {
                            "title": "Monthly sales",
                            "basicChart": {
                                "chartType": "COLUMN",
                                "legendPosition": "BOTTOM_LEGEND",
                                "headerCount": 1,
                                "domains": [{ "domain": column(0, 0, 6, 0) }],
                                "series": [
                                    { "series": column(1, 0, 6, 0), "targetAxis": "LEFT_AXIS" },
                                    { "series": column(2, 0, 6, 0), "targetAxis": "LEFT_AXIS" }
                                ]
                            }
                        },
                        "position": {
                            "overlayPosition": {
                                "anchorCell": { "sheetId": 0, "rowIndex": 0, "columnIndex": 3 }
                            }
                        }
                    }
                }
            }]
        })
    );
}

#[test]
fn bar_chart_targets_bottom_axis_and_anchors_on_named_sheet() {
    let source = parse_a1_range("Sales!A1:B6").unwrap();
    let anchor = parse_a1_cell("Summary!B2").unwrap();
    let body = add_chart_request_body(
        &sheets(),
        &ChartRequest {
            chart_type: SheetsChartType::Bar,
            title: None,
            source: &source,
            header_rows: 1,
            placement: ChartPlacement::Anchor(Some(&anchor)),
        },
    )
    .unwrap();

    let chart = &body["requests"][0]["addChart"]["chart"];
    assert_eq!(chart["spec"]["basicChart"]["chartType"], "BAR");
    assert_eq!(
        chart["spec"]["basicChart"]["series"][0]["targetAxis"],
        "BOTTOM_AXIS"
    );
    assert!(chart["spec"].get("title").is_none());
    assert_eq!(
        chart["position"]["overlayPosition"]["anchorCell"],
        json!({ "sheetId": 42, "rowIndex": 1, "columnIndex": 1 })
    );
}

#[test]
fn line_chart_on_new_sheet_leaves_open_rows_unbounded() {
    let source = parse_a1_range("A:C").unwrap();
    let body = add_chart_request_body(
        &sheets(),
        &ChartRequest {
            chart_type: SheetsChartType::Line,
            title: Some("Trend"),
            source: &source,
            header_rows: 0,
            placement: ChartPlacement::NewSheet,
        },
    )
    .unwrap();

    let chart = &body["requests"][0]["addChart"]["chart"];
    assert_eq!(chart["position"], json!({ "newSheet": true }));
    assert_eq!(chart["spec"]["basicChart"]["chartType"], "LINE");
    assert_eq!(chart["spec"]["basicChart"]["headerCount"], 0);
    assert_eq!(
        chart["spec"]["basicChart"]["domains"][0]["domain"]["sourceRange"]["sources"][0],
        json!({ "sheetId": 0, "startColumnIndex": 0, "endColumnIndex": 1 })
    );
}

#[test]
fn pie_chart_skips_header_rows() {
    let source = parse_a1_range("Sales!A1:B6").unwrap();
    let body = add_chart_request_body(
        &sheets(),
        &ChartRequest {
            chart_type: SheetsChartType::Pie,
            title: Some("Share"),
            source: &source,
            header_rows: 1,
            placement: ChartPlacement::Anchor(None),
        },
    )
    .unwrap();

    assert_eq!(
        body["requests"][0]["addChart"]["chart"]["spec"],
        json!({
            "title": "Share",
            "pieChart": {
                "legendPosition": "RIGHT_LEGEND",
                "domain": column(0, 1, 6, 0),
                "series": column(1, 1, 6, 0)
            }
        })
    );
}

#[test]
fn rejects_shapes_the_chart_cannot_use() {
    let request = |range: &str, chart_type: SheetsChartType| {
        let source = parse_a1_range(range).unwrap();
        add_chart_request_body(
            &sheets(),
            &ChartRequest {
                chart_type,
                title: None,
                source: &source,
                header_rows: 1,
                placement: ChartPlacement::Anchor(None),
            },
        )
        .map(|_| ())
    };

    assert!(request("Sales!A1:A6", SheetsChartType::Column).is_err());
    assert!(request("Sales!A1:C6", SheetsChartType::Pie).is_err());
    assert!(request("Sales!A1:B1", SheetsChartType::Pie).is_err());
    assert!(request("Sales!2:5", SheetsChartType::Column).is_err());
    let message = request("Missing!A1:B6", SheetsChartType::Column)
        .unwrap_err()
        .to_string();
    assert!(message.contains("\"Missing\""));
    assert!(message.contains("\"Summary\""));
}

#[test]
fn summarizes_charts_across_sheets() {
    let spreadsheet = json!({
        "sheets": [
            {
                "properties": { "sheetId": 0, "title": "Sales" },
                "charts": [
                    { "chartId": 11, "spec": { "title": "Monthly", "basicChart": { "chartType": "COLUMN" } } },
                    { "chartId": 12, "spec": { "pieChart": {} } }
                ]
            },
            { "properties": { "sheetId": 42, "title": "Summary" } },
            {
                "properties": { "sheetId": 77, "title": "Chart1", "sheetType": "OBJECT" },
                "charts": [{ "chartId": 13, "spec": { "title": "Spread", "histogramChart": {} } }]
            }
        ]
    });

    assert_eq!(sheet_summaries(&spreadsheet).len(), 3);
    assert_eq!(
        chart_summaries(&spreadsheet),
        vec![
            ChartSummary {
                chart_id: 11,
                sheet_id: 0,
                sheet_title: "Sales".into(),
                own_sheet: false,
                chart_type: "column".into(),
                title: Some("Monthly".into()),
            },
            ChartSummary {
                chart_id: 12,
                sheet_id: 0,
                sheet_title: "Sales".into(),
                own_sheet: false,
                chart_type: "pie".into(),
                title: None,
            },
            ChartSummary {
                chart_id: 13,
                sheet_id: 77,
                sheet_title: "Chart1".into(),
                own_sheet: true,
                chart_type: "histogram".into(),
                title: Some("Spread".into()),
            },
        ]
    );
}

#[test]
fn delete_removes_overlay_chart_or_its_own_chart_sheet() {
    let chart = |chart_id, sheet_id, own_sheet| ChartSummary {
        chart_id,
        sheet_id,
        sheet_title: "Sales".into(),
        own_sheet,
        chart_type: "column".into(),
        title: None,
    };
    let charts = vec![chart(11, 0, false), chart(13, 77, true)];

    assert!(find_chart(&charts, 99)
        .unwrap_err()
        .to_string()
        .contains("goog sheets chart list"));
    assert_eq!(
        delete_chart_request_body(find_chart(&charts, 11).unwrap()),
        json!({ "requests": [{ "deleteEmbeddedObject": { "objectId": 11 } }] })
    );
    assert_eq!(
        delete_chart_request_body(find_chart(&charts, 13).unwrap()),
        json!({ "requests": [{ "deleteSheet": { "sheetId": 77 } }] })
    );
}
