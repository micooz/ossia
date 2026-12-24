use super::*;

#[test]
fn instructions_fit_the_pi_summary_budget() {
    assert!(!INSTRUCTIONS.contains('\n'));
    assert!(INSTRUCTIONS.len() <= 500);
    let head = INSTRUCTIONS.chars().take(250).collect::<String>();
    for required in [
        "ossia_guide",
        "ossia_status",
        "ossia_list",
        "editId",
        "score URL",
    ] {
        assert!(head.contains(required), "{required}");
    }
}

#[test]
fn agent_tool_surface_is_stable() {
    let tools = tools();
    assert_eq!(
        tools
            .iter()
            .map(|tool| tool.name.as_ref())
            .collect::<Vec<_>>(),
        vec![
            "ossia_guide",
            "ossia_status",
            "ossia_model_services",
            "ossia_midi_notes",
            "ossia_utils",
            "ossia_list",
            "ossia_skills_list",
            "ossia_skills_read",
            "ossia_skills_change",
            "ossia_update_metadata",
            "ossia_convert",
            "ossia_import",
            "ossia_context",
            "ossia_edit",
            "ossia_write_source",
            "ossia_read_source",
            "ossia_read_drawing",
            "ossia_write_drawing",
            "ossia_layout",
            "ossia_evidence",
            "ossia_docs",
            "ossia_job",
            "ossia_check",
            "ossia_commit",
            "ossia_history",
            "ossia_delete",
            "ossia_trash",
            "ossia_untrash",
            "ossia_purge",
            "ossia_restore",
            "ossia_output",
        ]
    );
    assert!(tools.iter().all(|tool| tool.output_schema.is_none()));
    assert!(tools.iter().all(|tool| tool.annotations.is_some()));
    assert!(tools
        .iter()
        .all(|tool| { tool.input_schema.get("type").and_then(Value::as_str) == Some("object") }));
    for name in ["ossia_delete", "ossia_purge", "ossia_skills_change"] {
        let tool = tools.iter().find(|tool| tool.name == name).unwrap();
        assert_eq!(
            tool.annotations
                .as_ref()
                .and_then(|value| value.destructive_hint),
            Some(true)
        );
    }
}

#[test]
fn import_tools_remain_concise_and_point_to_the_guide() {
    let tools = tools();
    for name in ["ossia_convert", "ossia_import"] {
        let description = tools
            .iter()
            .find(|tool| tool.name == name)
            .and_then(|tool| tool.description.as_deref())
            .unwrap();
        assert!(description.len() <= 240, "{name} description is too long");
        assert!(
            description.contains("guide"),
            "{name} must point to the guide"
        );
    }
}

#[tokio::test]
async fn initialize_advertises_an_offline_ossia_icon() {
    use base64::{engine::general_purpose::STANDARD, Engine as _};

    let server = Mcp {
        discovery: ipc::Discovery {
            runtime: RuntimeInfo {
                runtime_version: env!("CARGO_PKG_VERSION").into(),
                protocol_version: PROTOCOL_VERSION,
                schema_version: 0,
                instance_id: String::new(),
                home: String::new(),
                web_base_url: String::new(),
                capabilities: vec![],
            },
            endpoint: String::new(),
        },
    };
    let (input, output) = tokio::io::duplex(4096);
    let (server, client) = tokio::join!(server.serve(input), ClientConfig::default().serve(output));
    let server = server.unwrap();
    let client = client.unwrap();
    let info = client.peer_info().unwrap();
    let implementation = info.server_info.as_ref().unwrap();
    assert_eq!(implementation.name, "ossia");
    assert_eq!(implementation.title.as_deref(), Some("Ossia"));
    assert_eq!(implementation.version, env!("CARGO_PKG_VERSION"));
    let icon = &implementation.icons.as_ref().unwrap()[0];
    assert_eq!(icon.mime_type.as_deref(), Some("image/png"));
    let data = icon.src.strip_prefix("data:image/png;base64,").unwrap();
    let png = STANDARD.decode(data).unwrap();
    let image = image::load_from_memory_with_format(&png, image::ImageFormat::Png).unwrap();
    let size = format!("{}x{}", image.width(), image.height());
    assert_eq!(icon.sizes.as_ref().unwrap(), &[size]);
    client.cancel().await.unwrap();
    server.waiting().await.unwrap();
}
