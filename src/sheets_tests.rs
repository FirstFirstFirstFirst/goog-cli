use chrono::{Duration, Utc};
use url::Url;
use wiremock::matchers::{body_json, header, method, path, query_param};
use wiremock::{Mock, MockServer, ResponseTemplate};

use crate::auth::account::{AccountStore, Token};
use crate::auth::client::AuthClient;
use crate::auth::config::{Config, OAuthAppConfig, OAuthAppType, SettingsConfig};
use crate::auth::testing::MemoryStore;
use crate::drive::DRIVE_SCOPE;
use crate::sheets::*;

const SPREADSHEET_RESPONSE: &str = r#"{
  "spreadsheetId": "spreadsheet-123",
  "properties": {
    "title": "Roadmap"
  },
  "sheets": [
    {
      "properties": {
        "sheetId": 0,
        "title": "Sheet1"
      }
    }
  ]
}"#;

fn test_config() -> Config {
    Config {
        oauth_app: Some(OAuthAppConfig {
            client_id: "client-123".into(),
            client_secret: "secret-456".into(),
            app_type: OAuthAppType::Desktop,
        }),
        settings: Some(SettingsConfig {
            active_account: Some("alice@example.com".into()),
            output: None,
            telemetry: None,
            send_mail: None,
        }),
        accounts: vec!["alice@example.com".into()],
    }
}

fn sheets_token() -> Token {
    Token {
        access_token: "sheets-access".into(),
        refresh_token: "refresh-123".into(),
        expiry: Utc::now() + Duration::hours(1),
        scopes: vec![SHEETS_SCOPE.into()],
    }
}

fn sheets_write_token() -> Token {
    Token {
        access_token: "sheets-write-access".into(),
        refresh_token: "refresh-123".into(),
        expiry: Utc::now() + Duration::hours(1),
        scopes: vec![SHEETS_SCOPE.into()],
    }
}

fn sheets_and_drive_token() -> Token {
    Token {
        scopes: vec![SHEETS_SCOPE.into(), DRIVE_SCOPE.into()],
        ..sheets_token()
    }
}

fn profile_token() -> Token {
    Token {
        access_token: "profile-access".into(),
        refresh_token: "refresh-123".into(),
        expiry: Utc::now() + Duration::hours(1),
        scopes: vec!["openid".into()],
    }
}

fn test_client(store: &MemoryStore) -> AuthClient<'_, MemoryStore> {
    store
        .save_token("alice@example.com", &sheets_token())
        .unwrap();
    AuthClient::from_config(test_config(), store, None).unwrap()
}

fn sheets_and_drive_test_client(store: &MemoryStore) -> AuthClient<'_, MemoryStore> {
    store
        .save_token("alice@example.com", &sheets_and_drive_token())
        .unwrap();
    AuthClient::from_config(test_config(), store, None).unwrap()
}

fn write_test_client(store: &MemoryStore) -> AuthClient<'_, MemoryStore> {
    store
        .save_token("alice@example.com", &sheets_write_token())
        .unwrap();
    AuthClient::from_config(test_config(), store, None).unwrap()
}

fn spreadsheets_url(server: &MockServer) -> String {
    format!("{}/sheets/v4/spreadsheets", server.uri())
}

fn drive_files_url(server: &MockServer) -> String {
    format!("{}/drive/v3/files", server.uri())
}

fn spreadsheet_options(server: &MockServer, spreadsheet_id: &str) -> GetSpreadsheetOptions {
    GetSpreadsheetOptions::new(spreadsheet_id).with_spreadsheets_url(spreadsheets_url(server))
}

fn values_body() -> serde_json::Value {
    serde_json::json!({
        "range": "Ignored!A1:B2",
        "majorDimension": "ROWS",
        "values": [["Name", "Score"], ["Ada", 42]]
    })
}

#[tokio::test]
async fn create_spreadsheet_posts_title_with_write_scope() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/sheets/v4/spreadsheets"))
        .and(header("authorization", "Bearer sheets-write-access"))
        .and(body_json(serde_json::json!({
            "properties": { "title": "Roadmap" }
        })))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "spreadsheetId": "spreadsheet-123",
            "properties": { "title": "Roadmap" }
        })))
        .expect(1)
        .mount(&server)
        .await;

    let store = MemoryStore::default();
    let client = write_test_client(&store);
    let options =
        CreateSpreadsheetOptions::new("Roadmap").with_spreadsheets_url(spreadsheets_url(&server));

    let response = create_spreadsheet(&client, &options).await.unwrap();

    assert_eq!(response["spreadsheetId"], "spreadsheet-123");
}

fn office_file_precondition_response() -> ResponseTemplate {
    ResponseTemplate::new(400).set_body_json(serde_json::json!({
        "error": {
            "code": 400,
            "status": "FAILED_PRECONDITION",
            "message": "This operation is not supported for this document. The document must not be an Office file."
        }
    }))
}

async fn mount_temporary_sheet_copy(server: &MockServer) {
    Mock::given(method("POST"))
        .and(path("/drive/v3/files/office-file-123/copy"))
        .and(query_param("fields", "id"))
        .and(body_json(serde_json::json!({
            "mimeType": "application/vnd.google-apps.spreadsheet",
            "name": "goog temporary Sheets conversion"
        })))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "id": "converted-spreadsheet-456"
        })))
        .expect(1)
        .mount(server)
        .await;
}

async fn mount_temporary_sheet_delete(server: &MockServer) {
    Mock::given(method("DELETE"))
        .and(path("/drive/v3/files/converted-spreadsheet-456"))
        .respond_with(ResponseTemplate::new(204))
        .expect(1)
        .mount(server)
        .await;
}

async fn received_url(server: &MockServer) -> Url {
    server
        .received_requests()
        .await
        .unwrap()
        .into_iter()
        .next()
        .unwrap()
        .url
}

async fn received_body(server: &MockServer) -> serde_json::Value {
    let requests = server.received_requests().await.unwrap();
    serde_json::from_slice(&requests[0].body).unwrap()
}

fn query_value(url: &Url, name: &str) -> Option<String> {
    url.query_pairs()
        .find(|(query_name, _)| query_name == name)
        .map(|(_, value)| value.into_owned())
}

fn query_values(url: &Url, name: &str) -> Vec<String> {
    url.query_pairs()
        .filter(|(query_name, _)| query_name == name)
        .map(|(_, value)| value.into_owned())
        .collect()
}

#[test]
fn sheets_operation_owns_target_spreadsheet_id_for_each_variant() {
    let body = serde_json::json!({ "values": [["Ada"]] });
    let get_spreadsheet = GetSpreadsheetOptions::new("metadata-sheet");
    let get_values = GetValuesOptions::new("values-sheet", "Sheet1!A1");
    let batch_get_values = BatchGetValuesOptions::new("batch-get-sheet", vec!["Sheet1!A1".into()]);
    let update_values = UpdateValuesOptions::new("update-sheet", "Sheet1!A1", body.clone());
    let batch_update_values =
        BatchUpdateValuesOptions::new("batch-update-values-sheet", body.clone());
    let append_values = AppendValuesOptions::new("append-sheet", "Sheet1!A:A", body.clone());
    let clear_values = ClearValuesOptions::new("clear-sheet", "Sheet1!A1");
    let batch_clear_values =
        BatchClearValuesOptions::new("batch-clear-sheet", vec!["Sheet1!A1".into()]);
    let batch_update_spreadsheet = BatchUpdateSpreadsheetOptions::new(
        "structural-sheet",
        serde_json::json!({ "requests": [] }),
    );
    let copy_sheet_to_options = CopySheetToOptions::new("copy-source-sheet", 42, "destination");

    let operations = [
        (
            SheetsOperation::GetSpreadsheet(&get_spreadsheet),
            "metadata-sheet",
        ),
        (SheetsOperation::GetValues(&get_values), "values-sheet"),
        (
            SheetsOperation::BatchGetValues(&batch_get_values),
            "batch-get-sheet",
        ),
        (
            SheetsOperation::UpdateValues(&update_values),
            "update-sheet",
        ),
        (
            SheetsOperation::BatchUpdateValues(&batch_update_values),
            "batch-update-values-sheet",
        ),
        (
            SheetsOperation::AppendValues(&append_values),
            "append-sheet",
        ),
        (SheetsOperation::ClearValues(&clear_values), "clear-sheet"),
        (
            SheetsOperation::BatchClearValues(&batch_clear_values),
            "batch-clear-sheet",
        ),
        (
            SheetsOperation::BatchUpdateSpreadsheet(&batch_update_spreadsheet),
            "structural-sheet",
        ),
        (
            SheetsOperation::CopySheetTo(&copy_sheet_to_options),
            "copy-source-sheet",
        ),
    ];

    for (operation, spreadsheet_id) in operations {
        assert_eq!(operation.spreadsheet_id(), spreadsheet_id);
    }
}

#[tokio::test]
async fn sheets_operation_executes_value_range_and_structural_batch_update_distinctly() {
    let server = MockServer::start().await;
    let value_body = serde_json::json!({
        "valueInputOption": "RAW",
        "data": [{ "range": "Sheet1!A1", "values": [["Ada"]] }]
    });
    let structural_body = serde_json::json!({
        "requests": [{ "addSheet": { "properties": { "title": "Raw" } } }]
    });
    Mock::given(method("POST"))
        .and(path(
            "/sheets/v4/spreadsheets/spreadsheet-123/values/:batchUpdate",
        ))
        .and(header("authorization", "Bearer sheets-write-access"))
        .and(body_json(&value_body))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "totalUpdatedCells": 1
        })))
        .expect(1)
        .mount(&server)
        .await;
    Mock::given(method("POST"))
        .and(path("/sheets/v4/spreadsheets/spreadsheet-123:batchUpdate"))
        .and(header("authorization", "Bearer sheets-write-access"))
        .and(body_json(&structural_body))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "replies": [{}]
        })))
        .expect(1)
        .mount(&server)
        .await;

    let store = MemoryStore::default();
    let client = write_test_client(&store);
    let batch_values = BatchUpdateValuesOptions::new("spreadsheet-123", value_body)
        .with_spreadsheets_url(spreadsheets_url(&server));
    let structural = BatchUpdateSpreadsheetOptions::new("spreadsheet-123", structural_body)
        .with_spreadsheets_url(spreadsheets_url(&server));

    let value_response = SheetsOperation::BatchUpdateValues(&batch_values)
        .execute(&client)
        .await
        .unwrap();
    let structural_response = SheetsOperation::BatchUpdateSpreadsheet(&structural)
        .execute(&client)
        .await
        .unwrap();

    assert_eq!(value_response["totalUpdatedCells"], 1);
    assert!(structural_response["replies"].is_array());
}

#[tokio::test]
async fn get_spreadsheet_fetches_raw_google_sheets_spreadsheet() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/sheets/v4/spreadsheets/spreadsheet-123"))
        .and(header("authorization", "Bearer sheets-access"))
        .respond_with(ResponseTemplate::new(200).set_body_string(SPREADSHEET_RESPONSE))
        .expect(1)
        .mount(&server)
        .await;

    let store = MemoryStore::default();
    let client = test_client(&store);
    let options = spreadsheet_options(&server, "spreadsheet-123");

    let spreadsheet = get_spreadsheet(&client, &options).await.unwrap();

    assert_eq!(spreadsheet["spreadsheetId"], "spreadsheet-123");
    assert_eq!(spreadsheet["properties"]["title"], "Roadmap");
    assert!(spreadsheet["sheets"].is_array());
}

#[tokio::test]
async fn get_spreadsheet_passes_google_query_options() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/sheets/v4/spreadsheets/spreadsheet-123"))
        .and(header("authorization", "Bearer sheets-access"))
        .respond_with(ResponseTemplate::new(200).set_body_string(SPREADSHEET_RESPONSE))
        .expect(1)
        .mount(&server)
        .await;

    let store = MemoryStore::default();
    let client = test_client(&store);
    let options = spreadsheet_options(&server, "spreadsheet-123")
        .with_fields("spreadsheetId,properties.title")
        .with_include_grid_data(true)
        .with_ranges(vec!["Sheet1!A1:B2".into(), "Summary!A:A".into()]);

    get_spreadsheet(&client, &options).await.unwrap();

    let url = received_url(&server).await;
    assert_eq!(
        query_value(&url, "fields").as_deref(),
        Some("spreadsheetId,properties.title")
    );
    assert_eq!(
        query_value(&url, "includeGridData").as_deref(),
        Some("true")
    );
    assert_eq!(
        query_values(&url, "ranges"),
        vec!["Sheet1!A1:B2".to_string(), "Summary!A:A".to_string()]
    );
}

#[tokio::test]
async fn get_spreadsheet_excludes_grid_data_by_default() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/sheets/v4/spreadsheets/spreadsheet-123"))
        .and(header("authorization", "Bearer sheets-access"))
        .respond_with(ResponseTemplate::new(200).set_body_string(SPREADSHEET_RESPONSE))
        .expect(1)
        .mount(&server)
        .await;

    let store = MemoryStore::default();
    let client = test_client(&store);
    let options = spreadsheet_options(&server, "spreadsheet-123");

    get_spreadsheet(&client, &options).await.unwrap();

    let url = received_url(&server).await;
    assert_eq!(query_value(&url, "includeGridData"), None);
}

#[tokio::test]
async fn get_spreadsheet_requests_full_sheets_scope_when_missing() {
    let server = MockServer::start().await;
    let store = MemoryStore::default();
    store
        .save_token("alice@example.com", &profile_token())
        .unwrap();
    let client = AuthClient::from_config(test_config(), &store, None).unwrap();
    let options = spreadsheet_options(&server, "spreadsheet-123");

    let error = get_spreadsheet(&client, &options).await.unwrap_err();

    assert!(matches!(
        error,
        SheetsError::Auth(crate::auth::error::AuthError::MissingScopes { scopes, .. })
            if scopes == SHEETS_SCOPE
    ));
}

#[tokio::test]
async fn update_values_requests_write_sheets_scope_when_missing() {
    let server = MockServer::start().await;
    let store = MemoryStore::default();
    store
        .save_token("alice@example.com", &profile_token())
        .unwrap();
    let client = AuthClient::from_config(test_config(), &store, None).unwrap();
    let options = UpdateValuesOptions::new(
        "spreadsheet-123",
        "Sheet1!A1:B2",
        serde_json::json!({ "values": [["Ada", 42]] }),
    )
    .with_spreadsheets_url(spreadsheets_url(&server));

    let error = update_values(&client, &options).await.unwrap_err();

    assert!(matches!(
        error,
        SheetsError::Auth(crate::auth::error::AuthError::MissingScopes { scopes, .. })
            if scopes == SHEETS_SCOPE
    ));
}

#[tokio::test]
async fn get_spreadsheet_returns_sheets_error_for_not_found_response() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/sheets/v4/spreadsheets/missing-spreadsheet"))
        .respond_with(ResponseTemplate::new(404).set_body_string("not found"))
        .expect(1)
        .mount(&server)
        .await;

    let store = MemoryStore::default();
    let client = test_client(&store);
    let options = spreadsheet_options(&server, "missing-spreadsheet");

    let err = get_spreadsheet(&client, &options).await.unwrap_err();

    assert!(matches!(err, SheetsError::NotFound));
}

#[tokio::test]
async fn get_spreadsheet_returns_sheets_error_for_permission_denied_response() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/sheets/v4/spreadsheets/private-spreadsheet"))
        .respond_with(ResponseTemplate::new(403).set_body_string("forbidden"))
        .expect(1)
        .mount(&server)
        .await;

    let store = MemoryStore::default();
    let client = test_client(&store);
    let options = spreadsheet_options(&server, "private-spreadsheet");

    let err = get_spreadsheet(&client, &options).await.unwrap_err();

    assert!(matches!(err, SheetsError::PermissionDenied));
}

#[tokio::test]
async fn get_spreadsheet_converts_office_file_then_reads_temporary_spreadsheet() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/sheets/v4/spreadsheets/office-file-123"))
        .respond_with(office_file_precondition_response())
        .expect(1)
        .mount(&server)
        .await;
    mount_temporary_sheet_copy(&server).await;
    Mock::given(method("GET"))
        .and(path("/sheets/v4/spreadsheets/converted-spreadsheet-456"))
        .respond_with(ResponseTemplate::new(200).set_body_string(SPREADSHEET_RESPONSE))
        .expect(1)
        .mount(&server)
        .await;
    mount_temporary_sheet_delete(&server).await;

    let store = MemoryStore::default();
    let client = sheets_and_drive_test_client(&store);
    let options = GetSpreadsheetOptions::new("office-file-123")
        .with_spreadsheets_url(spreadsheets_url(&server))
        .with_drive_files_url(drive_files_url(&server));

    let spreadsheet = get_spreadsheet(&client, &options).await.unwrap();

    assert_eq!(spreadsheet["spreadsheetId"], "spreadsheet-123");
}

#[tokio::test]
async fn create_temporary_google_sheet_requests_supports_all_drives() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/sheets/v4/spreadsheets/shared-drive-file"))
        .respond_with(office_file_precondition_response())
        .expect(1)
        .mount(&server)
        .await;
    Mock::given(method("POST"))
        .and(path("/drive/v3/files/shared-drive-file/copy"))
        .and(query_param("supportsAllDrives", "true"))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "id": "converted-shared-456"
        })))
        .expect(1)
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/sheets/v4/spreadsheets/converted-shared-456"))
        .respond_with(ResponseTemplate::new(200).set_body_string(SPREADSHEET_RESPONSE))
        .expect(1)
        .mount(&server)
        .await;
    Mock::given(method("DELETE"))
        .and(path("/drive/v3/files/converted-shared-456"))
        .and(query_param("supportsAllDrives", "true"))
        .respond_with(ResponseTemplate::new(204))
        .expect(1)
        .mount(&server)
        .await;

    let store = MemoryStore::default();
    let client = sheets_and_drive_test_client(&store);
    let options = GetSpreadsheetOptions::new("shared-drive-file")
        .with_spreadsheets_url(spreadsheets_url(&server))
        .with_drive_files_url(drive_files_url(&server));

    get_spreadsheet(&client, &options).await.unwrap();
}

#[tokio::test]
async fn get_spreadsheet_returns_invalid_url_error_for_malformed_api_url() {
    let store = MemoryStore::default();
    let client = test_client(&store);
    let options = GetSpreadsheetOptions::new("spreadsheet-123").with_spreadsheets_url("://bad-url");

    let err = get_spreadsheet(&client, &options).await.unwrap_err();

    assert!(matches!(err, SheetsError::InvalidUrl(_)));
}

#[tokio::test]
async fn get_spreadsheet_returns_invalid_response_error_for_malformed_json() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/sheets/v4/spreadsheets/spreadsheet-123"))
        .respond_with(ResponseTemplate::new(200).set_body_string("{not json"))
        .expect(1)
        .mount(&server)
        .await;

    let store = MemoryStore::default();
    let client = test_client(&store);
    let options = spreadsheet_options(&server, "spreadsheet-123");

    let err = get_spreadsheet(&client, &options).await.unwrap_err();

    assert!(matches!(err, SheetsError::InvalidResponse(_)));
}

#[tokio::test]
async fn get_values_fetches_value_range_with_default_formatted_values() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(header("authorization", "Bearer sheets-access"))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "range": "Sheet1!A1:B2",
            "values": [["Name", "Score"], ["Ada", "42"]]
        })))
        .expect(1)
        .mount(&server)
        .await;

    let store = MemoryStore::default();
    let client = test_client(&store);
    let options = GetValuesOptions::new("spreadsheet-123", "Sheet1!A1:B2")
        .with_spreadsheets_url(spreadsheets_url(&server));

    let response = get_values(&client, &options).await.unwrap();

    assert_eq!(response["range"], "Sheet1!A1:B2");
    let url = received_url(&server).await;
    assert!(url.path().contains("/spreadsheets/spreadsheet-123/values/"));
    assert!(url.path().contains("Sheet1"));
    assert_eq!(
        query_value(&url, "valueRenderOption").as_deref(),
        Some("FORMATTED_VALUE")
    );
}

#[tokio::test]
async fn get_values_converts_office_file_then_reads_temporary_spreadsheet() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path(
            "/sheets/v4/spreadsheets/office-file-123/values/Sheet1!A1:B2",
        ))
        .respond_with(office_file_precondition_response())
        .expect(1)
        .mount(&server)
        .await;
    mount_temporary_sheet_copy(&server).await;
    Mock::given(method("GET"))
        .and(path(
            "/sheets/v4/spreadsheets/converted-spreadsheet-456/values/Sheet1!A1:B2",
        ))
        .and(query_param("valueRenderOption", "FORMATTED_VALUE"))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "range": "Sheet1!A1:B2",
            "values": [["Name", "Score"], ["Ada", "42"]]
        })))
        .expect(1)
        .mount(&server)
        .await;
    mount_temporary_sheet_delete(&server).await;

    let store = MemoryStore::default();
    let client = sheets_and_drive_test_client(&store);
    let options = GetValuesOptions::new("office-file-123", "Sheet1!A1:B2")
        .with_spreadsheets_url(spreadsheets_url(&server))
        .with_drive_files_url(drive_files_url(&server));

    let response = get_values(&client, &options).await.unwrap();

    assert_eq!(response["range"], "Sheet1!A1:B2");
    assert_eq!(response["values"][1][1], "42");
}

#[tokio::test]
async fn batch_get_values_uses_repeated_ranges_and_full_scope() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(header("authorization", "Bearer sheets-access"))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "spreadsheetId": "spreadsheet-123",
            "valueRanges": []
        })))
        .expect(1)
        .mount(&server)
        .await;

    let store = MemoryStore::default();
    let client = test_client(&store);
    let options = BatchGetValuesOptions::new(
        "spreadsheet-123",
        vec!["Sheet1!A1:B2".into(), "Summary!A:A".into()],
    )
    .with_value_render_option(ValueRenderOption::UnformattedValue)
    .with_spreadsheets_url(spreadsheets_url(&server));

    batch_get_values(&client, &options).await.unwrap();

    let url = received_url(&server).await;
    assert!(url
        .path()
        .ends_with("/spreadsheets/spreadsheet-123/values/:batchGet"));
    assert_eq!(
        query_values(&url, "ranges"),
        vec!["Sheet1!A1:B2".to_string(), "Summary!A:A".to_string()]
    );
    assert_eq!(
        query_value(&url, "valueRenderOption").as_deref(),
        Some("UNFORMATTED_VALUE")
    );
}

#[tokio::test]
async fn batch_get_values_converts_office_file_then_reads_temporary_spreadsheet() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path(
            "/sheets/v4/spreadsheets/office-file-123/values/:batchGet",
        ))
        .respond_with(office_file_precondition_response())
        .expect(1)
        .mount(&server)
        .await;
    mount_temporary_sheet_copy(&server).await;
    Mock::given(method("GET"))
        .and(path(
            "/sheets/v4/spreadsheets/converted-spreadsheet-456/values/:batchGet",
        ))
        .and(query_param("ranges", "Sheet1!A1:B2"))
        .and(query_param("ranges", "Summary!A:A"))
        .and(query_param("valueRenderOption", "FORMULA"))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "spreadsheetId": "converted-spreadsheet-456",
            "valueRanges": [
                {
                    "range": "Sheet1!A1:B2",
                    "values": [["Name", "Score"], ["Ada", "=40+2"]]
                },
                {
                    "range": "Summary!A:A",
                    "values": [["Total"], ["=SUM(Sheet1!B:B)"]]
                }
            ]
        })))
        .expect(1)
        .mount(&server)
        .await;
    mount_temporary_sheet_delete(&server).await;

    let store = MemoryStore::default();
    let client = sheets_and_drive_test_client(&store);
    let options = BatchGetValuesOptions::new(
        "office-file-123",
        vec!["Sheet1!A1:B2".into(), "Summary!A:A".into()],
    )
    .with_value_render_option(ValueRenderOption::Formula)
    .with_spreadsheets_url(spreadsheets_url(&server))
    .with_drive_files_url(drive_files_url(&server));

    let response = batch_get_values(&client, &options).await.unwrap();

    assert_eq!(response["valueRanges"][0]["range"], "Sheet1!A1:B2");
    assert_eq!(
        response["valueRanges"][1]["values"][1][0],
        "=SUM(Sheet1!B:B)"
    );
}

#[tokio::test]
async fn update_values_puts_value_range_body_with_write_scope() {
    let server = MockServer::start().await;
    let request_body = values_body();
    Mock::given(method("PUT"))
        .and(header("authorization", "Bearer sheets-write-access"))
        .and(body_json(&request_body))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "spreadsheetId": "spreadsheet-123",
            "updatedRange": "Sheet1!A1:B2"
        })))
        .expect(1)
        .mount(&server)
        .await;

    let store = MemoryStore::default();
    let client = write_test_client(&store);
    let options = UpdateValuesOptions::new("spreadsheet-123", "Sheet1!A1:B2", request_body)
        .with_value_input_option(ValueInputOption::Raw)
        .with_spreadsheets_url(spreadsheets_url(&server));

    let response = update_values(&client, &options).await.unwrap();

    assert_eq!(response["updatedRange"], "Sheet1!A1:B2");
    let url = received_url(&server).await;
    assert!(url.path().contains("/spreadsheets/spreadsheet-123/values/"));
    assert_eq!(
        query_value(&url, "valueInputOption").as_deref(),
        Some("RAW")
    );
}

#[tokio::test]
async fn batch_update_values_passes_native_body_through() {
    let server = MockServer::start().await;
    let request_body = serde_json::json!({
        "valueInputOption": "USER_ENTERED",
        "data": [
            {
                "range": "Sheet1!A1:B2",
                "values": [["Ada", 42]]
            }
        ]
    });
    Mock::given(method("POST"))
        .and(header("authorization", "Bearer sheets-write-access"))
        .and(body_json(&request_body))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "totalUpdatedCells": 2
        })))
        .expect(1)
        .mount(&server)
        .await;

    let store = MemoryStore::default();
    let client = write_test_client(&store);
    let options = BatchUpdateValuesOptions::new("spreadsheet-123", request_body)
        .with_spreadsheets_url(spreadsheets_url(&server));

    let response = batch_update_values(&client, &options).await.unwrap();

    assert_eq!(response["totalUpdatedCells"], 2);
    assert!(received_url(&server)
        .await
        .path()
        .ends_with("/spreadsheets/spreadsheet-123/values/:batchUpdate"));
}

#[tokio::test]
async fn append_values_sends_append_options_and_body() {
    let server = MockServer::start().await;
    let request_body = values_body();
    Mock::given(method("POST"))
        .and(header("authorization", "Bearer sheets-write-access"))
        .and(body_json(&request_body))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "spreadsheetId": "spreadsheet-123",
            "tableRange": "Sheet1!A1:B2"
        })))
        .expect(1)
        .mount(&server)
        .await;

    let store = MemoryStore::default();
    let client = write_test_client(&store);
    let options = AppendValuesOptions::new("spreadsheet-123", "Sheet1!A:B", request_body)
        .with_value_input_option(ValueInputOption::UserEntered)
        .with_insert_data_option(InsertDataOption::Overwrite)
        .with_spreadsheets_url(spreadsheets_url(&server));

    append_values(&client, &options).await.unwrap();

    let url = received_url(&server).await;
    assert!(url.path().contains("/spreadsheets/spreadsheet-123/values/"));
    assert!(url.path().ends_with(":append"));
    assert_eq!(
        query_value(&url, "valueInputOption").as_deref(),
        Some("USER_ENTERED")
    );
    assert_eq!(
        query_value(&url, "insertDataOption").as_deref(),
        Some("OVERWRITE")
    );
}

#[tokio::test]
async fn clear_values_posts_empty_body_to_clear_endpoint() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(header("authorization", "Bearer sheets-write-access"))
        .and(body_json(serde_json::json!({})))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "clearedRange": "Sheet1!A1:B2"
        })))
        .expect(1)
        .mount(&server)
        .await;

    let store = MemoryStore::default();
    let client = write_test_client(&store);
    let options = ClearValuesOptions::new("spreadsheet-123", "Sheet1!A1:B2")
        .with_spreadsheets_url(spreadsheets_url(&server));

    clear_values(&client, &options).await.unwrap();

    assert!(received_url(&server).await.path().ends_with(":clear"));
}

#[tokio::test]
async fn batch_clear_values_builds_ranges_body() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(header("authorization", "Bearer sheets-write-access"))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "clearedRanges": ["Sheet1!A1:B2", "Summary!A:A"]
        })))
        .expect(1)
        .mount(&server)
        .await;

    let store = MemoryStore::default();
    let client = write_test_client(&store);
    let options = BatchClearValuesOptions::new(
        "spreadsheet-123",
        vec!["Sheet1!A1:B2".into(), "Summary!A:A".into()],
    )
    .with_spreadsheets_url(spreadsheets_url(&server));

    batch_clear_values(&client, &options).await.unwrap();

    assert!(received_url(&server)
        .await
        .path()
        .ends_with("/spreadsheets/spreadsheet-123/values/:batchClear"));
    assert_eq!(
        received_body(&server).await,
        serde_json::json!({ "ranges": ["Sheet1!A1:B2", "Summary!A:A"] })
    );
}

#[tokio::test]
async fn batch_update_spreadsheet_passes_structural_body_through() {
    let server = MockServer::start().await;
    let request_body = serde_json::json!({
        "requests": [
            {
                "addSheet": {
                    "properties": {
                        "title": "New sheet"
                    }
                }
            }
        ],
        "includeSpreadsheetInResponse": true
    });
    Mock::given(method("POST"))
        .and(header("authorization", "Bearer sheets-write-access"))
        .and(body_json(&request_body))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "spreadsheetId": "spreadsheet-123",
            "replies": [{}]
        })))
        .expect(1)
        .mount(&server)
        .await;

    let store = MemoryStore::default();
    let client = write_test_client(&store);
    let options = BatchUpdateSpreadsheetOptions::new("spreadsheet-123", request_body)
        .with_spreadsheets_url(spreadsheets_url(&server));

    batch_update_spreadsheet(&client, &options).await.unwrap();

    assert!(received_url(&server)
        .await
        .path()
        .ends_with("/spreadsheets/spreadsheet-123:batchUpdate"));
}

#[tokio::test]
async fn copy_sheet_to_posts_destination_to_sheet_copy_endpoint() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path(
            "/sheets/v4/spreadsheets/spreadsheet-123/sheets/42:copyTo",
        ))
        .and(header("authorization", "Bearer sheets-write-access"))
        .and(body_json(serde_json::json!({
            "destinationSpreadsheetId": "destination-456"
        })))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "sheetId": 77,
            "title": "Copy of Plan",
            "index": 1
        })))
        .expect(1)
        .mount(&server)
        .await;

    let store = MemoryStore::default();
    let client = write_test_client(&store);
    let options = CopySheetToOptions::new("spreadsheet-123", 42, "destination-456")
        .with_spreadsheets_url(spreadsheets_url(&server));

    let properties = copy_sheet_to(&client, &options).await.unwrap();

    assert_eq!(
        properties,
        serde_json::json!({ "sheetId": 77, "title": "Copy of Plan", "index": 1 })
    );
}

#[tokio::test]
async fn batch_update_spreadsheet_reports_office_file_precondition_clearly() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .respond_with(ResponseTemplate::new(400).set_body_json(serde_json::json!({
            "error": {
                "code": 400,
                "message": "This operation is not supported for this document. The document must not be an Office file.",
                "status": "FAILED_PRECONDITION"
            }
        })))
        .expect(1)
        .mount(&server)
        .await;

    let store = MemoryStore::default();
    let client = write_test_client(&store);
    let options = BatchUpdateSpreadsheetOptions::new(
        "spreadsheet-123",
        serde_json::json!({ "requests": [] }),
    )
    .with_spreadsheets_url(spreadsheets_url(&server));

    let err = batch_update_spreadsheet(&client, &options)
        .await
        .unwrap_err();

    assert!(matches!(err, SheetsError::UnsupportedOfficeFile));
}
