#[allow(dead_code)]
#[path = "acp_common_tests/mod.rs"]
mod common_tests;

use agent_client_protocol::ErrorCode;
use common_tests::fixtures::server::AcpServerConnection;
use common_tests::fixtures::{
    run_test, send_custom, Connection, OpenAiFixture, Session, SessionData, TestConnectionConfig,
};

#[test]
fn test_acp_direct_summarize_uses_session_working_dir() {
    run_test(async move {
        let openai = OpenAiFixture::new(
            vec![],
            <AcpServerConnection as Connection>::expected_session_id(),
        )
        .await;
        let config = TestConnectionConfig {
            builtins: vec!["summarize".to_string()],
            ..Default::default()
        };
        let mut conn = AcpServerConnection::new(config, openai).await;
        let SessionData { session, .. } = conn.new_session().await.unwrap();
        let session_id = session.session_id().0.clone();

        let tools = send_custom(
            conn.cx(),
            "_goose/unstable/tools/list",
            serde_json::json!({
                "sessionId": session_id.clone(),
                "extensionName": "summarize",
            }),
        )
        .await
        .expect("summarize tool list should succeed");
        let tool_name = tools["tools"]
            .as_array()
            .and_then(|tools| tools.first())
            .and_then(|tool| tool["name"].as_str())
            .expect("summarize tool should be available")
            .to_string();

        let missing_path = session.work_dir().join("missing.txt");
        let response = send_custom(
            conn.cx(),
            "_goose/unstable/tools/call",
            serde_json::json!({
                "sessionId": session_id,
                "name": tool_name,
                "arguments": {
                    "paths": ["missing.txt"],
                    "question": "What does this file contain?",
                },
            }),
        )
        .await
        .expect("direct summarize call should return a tool result");

        assert_eq!(response["isError"], true);
        let expected_error = format!("Error: Path does not exist: {}", missing_path.display());
        assert_eq!(
            response
                .pointer("/content/0/text")
                .and_then(serde_json::Value::as_str),
            Some(expected_error.as_str())
        );

        let error = send_custom(
            conn.cx(),
            "_goose/unstable/tools/call",
            serde_json::json!({
                "sessionId": "missing-session",
                "name": "summarize__summarize",
                "arguments": {
                    "paths": ["missing.txt"],
                    "question": "What does this file contain?",
                },
            }),
        )
        .await
        .expect_err("unknown sessions must remain fail-closed");
        assert_eq!(error.code, ErrorCode::ResourceNotFound);
    });
}
