use anyhow::{bail, Result};
use serde_json::Value;

struct TabCandidate<'a> {
    tab: &'a Value,
    tab_id: &'a str,
    title: &'a str,
    path: String,
}

pub(crate) fn scope_document_to_tab(document: &Value, selector: Option<&str>) -> Result<Value> {
    let Some(tabs) = document
        .get("tabs")
        .and_then(Value::as_array)
        .filter(|tabs| !tabs.is_empty())
    else {
        if selector.is_some() {
            bail!("Google Docs response did not include tabs");
        }
        return Ok(document.clone());
    };

    let selected = match selector {
        Some(selector) => resolve_tab(tabs, selector)?,
        None => &tabs[0],
    };
    let mut selected = selected.clone();
    if let Some(selected) = selected.as_object_mut() {
        selected.remove("childTabs");
    }
    let mut scoped = document.clone();
    scoped["tabs"] = Value::Array(vec![selected]);
    Ok(scoped)
}

pub(crate) fn first_tab_id(document: &Value) -> Option<String> {
    document
        .get("tabs")
        .and_then(Value::as_array)
        .and_then(|tabs| tabs.first())
        .and_then(tab_id)
        .map(str::to_string)
}

pub(crate) fn resolve_tab<'a>(tabs: &'a [Value], selector: &str) -> Result<&'a Value> {
    let selector = selector.trim();
    if selector.is_empty() {
        bail!("--tab-id cannot be empty");
    }
    let mut candidates = Vec::new();
    collect_candidates(tabs, "", &mut candidates);

    if let Some(candidate) = candidates
        .iter()
        .find(|candidate| candidate.tab_id == selector)
    {
        return Ok(candidate.tab);
    }

    let exact = candidates
        .iter()
        .filter(|candidate| candidate.title == selector)
        .collect::<Vec<_>>();
    let matches = if exact.is_empty() {
        let folded = selector.to_lowercase();
        candidates
            .iter()
            .filter(|candidate| candidate.title.to_lowercase() == folded)
            .collect::<Vec<_>>()
    } else {
        exact
    };

    match matches.as_slice() {
        [candidate] => Ok(candidate.tab),
        [] => bail!(
            "Google Docs tab {selector:?} was not found; tabs in this document:\n{}",
            format_candidates(candidates.iter())
        ),
        _ => bail!(
            "Google Docs tab title {selector:?} matches {} tabs; pass one tab ID with --tab-id:\n{}",
            matches.len(),
            format_candidates(matches.into_iter())
        ),
    }
}

fn collect_candidates<'a>(tabs: &'a [Value], parent_path: &str, out: &mut Vec<TabCandidate<'a>>) {
    for tab in tabs {
        let title = tab
            .get("tabProperties")
            .and_then(|properties| properties.get("title"))
            .and_then(Value::as_str)
            .unwrap_or_default();
        let path = if parent_path.is_empty() {
            title.to_string()
        } else {
            format!("{parent_path} > {title}")
        };
        if let Some(tab_id) = tab_id(tab) {
            out.push(TabCandidate {
                tab,
                tab_id,
                title,
                path: path.clone(),
            });
        }
        if let Some(children) = tab.get("childTabs").and_then(Value::as_array) {
            collect_candidates(children, &path, out);
        }
    }
}

fn tab_id(tab: &Value) -> Option<&str> {
    tab.get("tabProperties")
        .and_then(|properties| properties.get("tabId"))
        .and_then(Value::as_str)
}

fn format_candidates<'a, 'b: 'a>(candidates: impl Iterator<Item = &'a TabCandidate<'b>>) -> String {
    candidates
        .map(|candidate| format!("  {}\t{}", candidate.tab_id, candidate.path))
        .collect::<Vec<_>>()
        .join("\n")
}
