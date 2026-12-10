//! Compact MCP and CLI responses without changing backend or browser contracts.

use crate::{storage, Result};
use serde_json::{json, Map, Value};

const DIAGNOSTIC_BUDGET: usize = 8 * 1024;
const DIAGNOSTIC_STRING_LIMIT: usize = 512;
const DIFFERENCE_BUDGET: usize = 8 * 1024;

fn bound_differences(result: &mut Value) {
    let Some(verification) = result
        .get_mut("verification")
        .and_then(Value::as_object_mut)
    else {
        return;
    };
    let Some(items) = verification
        .get_mut("differences")
        .and_then(Value::as_array_mut)
    else {
        return;
    };
    let original = items.len();
    let mut remaining = DIFFERENCE_BUDGET;
    let mut kept = Vec::new();
    for item in std::mem::take(items) {
        let size = serde_json::to_vec(&item).map_or(usize::MAX, |bytes| bytes.len() + 1);
        if size > remaining {
            break;
        }
        remaining -= size;
        kept.push(item);
    }
    let truncated = kept.len() < original;
    *items = kept;
    if truncated {
        verification
            .entry("differencesTotal")
            .or_insert(json!(original));
        verification.insert("differencesTruncated".into(), json!(true));
    }
}

fn shorten_strings(value: &mut Value) -> bool {
    match value {
        Value::String(text) if text.len() > DIAGNOSTIC_STRING_LIMIT => {
            let mut end = DIAGNOSTIC_STRING_LIMIT;
            while !text.is_char_boundary(end) {
                end -= 1;
            }
            text.truncate(end);
            text.push('…');
            true
        }
        Value::Array(items) => items
            .iter_mut()
            .fold(false, |changed, item| shorten_strings(item) | changed),
        Value::Object(items) => items
            .values_mut()
            .fold(false, |changed, item| shorten_strings(item) | changed),
        _ => false,
    }
}

pub(crate) fn diagnostic_page(items: &[Value], offset: usize, limit: usize) -> Vec<Value> {
    let mut remaining = DIAGNOSTIC_BUDGET;
    let mut page = Vec::new();
    for item in items.iter().skip(offset).take(limit) {
        let mut item = item.clone();
        if shorten_strings(&mut item) {
            if let Some(object) = item.as_object_mut() {
                object.insert("truncated".into(), json!(true));
            }
        }
        let size = serde_json::to_vec(&item).map_or(usize::MAX, |bytes| bytes.len() + 1);
        if size > remaining {
            break;
        }
        remaining -= size;
        page.push(item);
    }
    page
}

fn bound_diagnostics(value: &mut Value, remaining: &mut usize) {
    match value {
        Value::Object(object) => {
            if let Some(Value::Array(items)) = object.get_mut("diagnostics") {
                let total = items.len();
                let mut kept = Vec::new();
                let mut shortened = false;
                for mut item in std::mem::take(items) {
                    let changed = shorten_strings(&mut item);
                    let size =
                        serde_json::to_vec(&item).map_or(usize::MAX, |bytes| bytes.len() + 1);
                    if size > *remaining {
                        break;
                    }
                    *remaining -= size;
                    shortened |= changed;
                    kept.push(item);
                }
                let truncated = shortened || kept.len() < total;
                *items = kept;
                if truncated {
                    object.insert("diagnosticsTotal".into(), json!(total));
                    object.insert("diagnosticsTruncated".into(), json!(true));
                }
            }
            for (key, child) in object.iter_mut() {
                if key != "diagnostics" {
                    bound_diagnostics(child, remaining);
                }
            }
        }
        Value::Array(items) => {
            for item in items {
                bound_diagnostics(item, remaining);
            }
        }
        _ => {}
    }
}

fn object(value: &mut Value) -> Result<&mut Map<String, Value>> {
    value
        .as_object_mut()
        .ok_or_else(|| storage("invalid Agent response object"))
}

fn remove(value: &mut Value, fields: &[&str]) -> Result<()> {
    let value = object(value)?;
    for field in fields {
        value.remove(*field);
    }
    Ok(())
}

fn compact_render(render: &mut Value) -> Result<()> {
    let render = object(render)?;
    let pages = render
        .remove("pages")
        .and_then(|v| v.as_array().map(Vec::len))
        .ok_or_else(|| storage("check result is missing render pages"))?;
    let pdf = render
        .remove("pdf")
        .ok_or_else(|| storage("check result is missing PDF status"))?;
    let midi = render
        .remove("midi")
        .ok_or_else(|| storage("check result is missing MIDI status"))?;
    render.remove("engineBuildId");
    render.remove("optionsHash");
    render.insert("pageCount".into(), json!(pages));
    render.insert("pdfAvailable".into(), json!(!pdf.is_null()));
    render.insert("midiAvailable".into(), json!(!midi.is_null()));
    Ok(())
}

fn compact_output(result: &mut Value) -> Result<()> {
    remove(result, &["engineBuildId", "sha256", "mediaType"])?;
    if let Some(files) = result.get_mut("files") {
        for file in files
            .as_array_mut()
            .ok_or_else(|| storage("invalid output file list"))?
        {
            remove(file, &["sha256", "mediaType"])?;
        }
    }
    Ok(())
}

fn compact_job(job: &mut Value) -> Result<()> {
    let kind = job
        .get("kind")
        .and_then(Value::as_str)
        .ok_or_else(|| storage("job has no kind"))?
        .to_owned();
    let Some(result) = job.get_mut("result").filter(|result| !result.is_null()) else {
        return Ok(());
    };
    bound_differences(result);
    match kind.as_str() {
        "check" | "import" => {
            if let Some(render) = result.get_mut("render").filter(|render| !render.is_null()) {
                compact_render(render)?;
            }
        }
        "import-request" => {
            if let Some(report) = result.get_mut("report").filter(|report| !report.is_null()) {
                remove(report, &["engineBuildId"])?;
            }
            if let Some(document) = result
                .get_mut("document")
                .filter(|document| !document.is_null())
            {
                remove(document, &["sourcePath"])?;
            }
        }
        "output" => compact_output(result)?,
        "convert" => remove(result, &["engineBuildId"])?,
        _ => {}
    }
    Ok(())
}

pub(crate) fn compact(method: &str, args: &Value, mut result: Value) -> Result<Value> {
    match method {
        "status" => {
            remove(
                &mut result,
                &["instanceId", "seq", "engineBuildId", "documentCount"],
            )?;
            let runtime = result
                .get_mut("runtime")
                .ok_or_else(|| storage("status has no runtime"))?;
            let runtime = object(runtime)?;
            runtime.retain(|key, _| key == "webBaseUrl");
            let documentation = result
                .get_mut("documentation")
                .ok_or_else(|| storage("status has no documentation"))?;
            remove(documentation, &["root"])?;
        }
        "context" => {
            remove(&mut result, &["instanceId", "seq"])?;
            if let Some(render) = result.get_mut("render").filter(|render| !render.is_null()) {
                remove(render, &["renderKey"])?;
            }
        }
        "docs" => remove(&mut result, &["root"])?,
        "check" | "convert" | "import" | "output" => compact_job(&mut result)?,
        "job" if args.get("detail").and_then(Value::as_str) != Some("full") => {
            let job = result
                .get_mut("job")
                .ok_or_else(|| storage("job response has no job"))?;
            compact_job(job)?;
        }
        _ => {}
    }
    if matches!(method, "check" | "convert" | "import" | "job")
        && args.get("detail").and_then(Value::as_str) != Some("full")
    {
        let mut remaining = DIAGNOSTIC_BUDGET;
        bound_diagnostics(&mut result, &mut remaining);
    }
    Ok(result)
}

#[cfg(test)]
#[path = "../../tests/agent/agent_response.rs"]
mod tests;
