use crate::commands::CommandContext;
use std::io::Write;
use std::path::Path;

use anyhow::{Context, Result};
use serde_json::Value;

use crate::auth::account::AccountStore;
use crate::auth::config::Config;
use crate::cli::SheetsChartCommand;
use crate::sheets::a1::{parse_a1_cell, parse_a1_range};
use crate::sheets::chart::{
    add_chart_request_body, chart_summaries, delete_chart_request_body, find_chart,
    sheet_summaries, ChartPlacement, ChartRequest, ChartSummary, CHART_METADATA_FIELDS,
};
use crate::sheets::SheetsOperation;

use crate::commands::drive::should_emit_json;

use super::{
    batch_update_spreadsheet_options, get_spreadsheet_options, run_spreadsheet_attempt,
    write_json_line,
};

pub(crate) struct SheetsChartTarget<'a, S: AccountStore> {
    pub config: &'a Config,
    pub store: &'a S,
    pub account_override: Option<&'a str>,
    pub spreadsheets_url: Option<&'a str>,
    pub state_path: Option<&'a Path>,
}

pub(crate) async fn run_chart_unified_to<S: AccountStore>(
    target: SheetsChartTarget<'_, S>,
    cmd: SheetsChartCommand,
    output_json_by_default: bool,
    out: &mut impl Write,
) -> Result<()> {
    match cmd {
        SheetsChartCommand::Create {
            spreadsheet_id,
            chart_type,
            range,
            title,
            headers,
            at,
            new_sheet,
            dry_run,
        } => {
            let source = parse_a1_range(&range).context("invalid --range")?;
            let anchor = at
                .as_deref()
                .map(parse_a1_cell)
                .transpose()
                .context("invalid --at")?;
            let placement = if new_sheet {
                ChartPlacement::NewSheet
            } else {
                ChartPlacement::Anchor(anchor.as_ref())
            };
            let spreadsheet = read_chart_metadata(&target, &spreadsheet_id).await?;
            let request_body = add_chart_request_body(
                &sheet_summaries(&spreadsheet),
                &ChartRequest {
                    chart_type,
                    title: title.as_deref(),
                    source: &source,
                    header_rows: headers,
                    placement,
                },
            )?;
            if dry_run {
                return write_json_line(
                    out,
                    &request_body,
                    "failed to serialize Sheets chart request",
                );
            }
            let response = apply(&target, spreadsheet_id, request_body)
                .await
                .context("failed to create Google Sheets chart")?;
            let chart = response
                .pointer("/replies/0/addChart/chart")
                .cloned()
                .unwrap_or(response);
            write_json_line(out, &chart, "failed to serialize Sheets chart")
        }
        SheetsChartCommand::List {
            spreadsheet_id,
            json,
        } => {
            let spreadsheet = read_chart_metadata(&target, &spreadsheet_id).await?;
            write_chart_list(
                out,
                &chart_summaries(&spreadsheet),
                should_emit_json(json, output_json_by_default),
            )
        }
        SheetsChartCommand::Delete {
            spreadsheet_id,
            chart_id,
            dry_run,
        } => {
            let spreadsheet = read_chart_metadata(&target, &spreadsheet_id).await?;
            let charts = chart_summaries(&spreadsheet);
            let request_body = delete_chart_request_body(find_chart(&charts, chart_id)?);
            if dry_run {
                return write_json_line(
                    out,
                    &request_body,
                    "failed to serialize Sheets chart request",
                );
            }
            let response = apply(&target, spreadsheet_id, request_body)
                .await
                .context("failed to delete Google Sheets chart")?;
            write_json_line(
                out,
                &response,
                "failed to serialize Sheets chart delete response",
            )
        }
    }
}

async fn read_chart_metadata<S: AccountStore>(
    target: &SheetsChartTarget<'_, S>,
    spreadsheet_id: &str,
) -> Result<Value> {
    let options = get_spreadsheet_options(
        spreadsheet_id.to_string(),
        Some(CHART_METADATA_FIELDS.to_string()),
        false,
        Vec::new(),
        target.spreadsheets_url,
    );
    run_spreadsheet_attempt(
        &CommandContext::new(
            target.config,
            target.store,
            target.account_override,
            target.state_path,
        ),
        &SheetsOperation::GetSpreadsheet(&options),
    )
    .await
    .context("failed to read Google Sheets charts")
}

async fn apply<S: AccountStore>(
    target: &SheetsChartTarget<'_, S>,
    spreadsheet_id: String,
    request_body: Value,
) -> Result<Value> {
    let options =
        batch_update_spreadsheet_options(spreadsheet_id, request_body, target.spreadsheets_url);
    Ok(run_spreadsheet_attempt(
        &CommandContext::new(
            target.config,
            target.store,
            target.account_override,
            target.state_path,
        ),
        &SheetsOperation::BatchUpdateSpreadsheet(&options),
    )
    .await?)
}

fn write_chart_list(out: &mut impl Write, charts: &[ChartSummary], json: bool) -> Result<()> {
    for chart in charts {
        if json {
            let value = serde_json::to_value(chart).context("failed to serialize Sheets chart")?;
            write_json_line(out, &value, "failed to serialize Sheets chart")?;
            continue;
        }
        writeln!(
            out,
            "{}\t{}\t{}\t{}",
            chart.chart_id,
            chart.sheet_title,
            chart.chart_type,
            chart.title.as_deref().unwrap_or_default()
        )
        .context("failed to write Sheets chart list")?;
    }
    Ok(())
}
