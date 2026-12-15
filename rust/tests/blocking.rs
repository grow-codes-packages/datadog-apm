// Taken over from sdk-kit 0.1.0 (the client uses the Agent's GET /info; no token option).
//! Blocking client (feature `blocking`).
#![cfg(feature = "blocking")]

use std::io::{Read, Write};
use std::net::TcpListener;

use grow_datadog_apm as sdk;
use sdk::core::ErrorCode;

use sdk::blocking::DatadogApmClient as Client;

use sdk::DatadogApmConfig as Config;

/// Minimal HTTP server on a thread (no async runtime involved).
fn serve(responses: Vec<&'static str>) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    std::thread::spawn(move || {
        for body in responses {
            let (mut stream, _) = listener.accept().unwrap();
            let mut buf = [0u8; 4096];
            let _ = stream.read(&mut buf);
            let (status, json) = body.split_once(' ').unwrap();
            let resp = format!(
                "HTTP/1.1 {status} X\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{json}",
                json.len()
            );
            stream.write_all(resp.as_bytes()).unwrap();
        }
    });
    format!("http://{addr}")
}

#[test]
fn blocking_client() {
    let url = serve(vec![
        r#"200 {"status":"ok"}"#,
        r#"200 {"pong":true}"#,
        r#"200 {"version":"2.0.0"}"#,
        r#"200 {"version":"2.0.0","endpoints":["/v0.4/traces"]}"#,
    ]);
    let cfg = Config::builder()
        .url(url)
        .api_key("t-1234")
        .build()
        .unwrap();
    let c = Client::new(cfg).unwrap();
    assert!(c.health().unwrap().healthy);
    c.ping().unwrap();
    assert_eq!(c.server_version().unwrap(), "2.0.0");
    assert_eq!(c.agent_info().unwrap().endpoints, vec!["/v0.4/traces"]);
    assert!(!c.async_client().is_closed());
    assert_eq!(c.block_on(async { 7 }), 7);
    c.close();
    c.close();
    assert_eq!(c.ping().unwrap_err().code(), ErrorCode::Cancelled);
    assert_eq!(c.health().unwrap_err().code(), ErrorCode::Cancelled);
    assert_eq!(c.server_version().unwrap_err().code(), ErrorCode::Cancelled);
    assert_eq!(c.agent_info().unwrap_err().code(), ErrorCode::Cancelled);
    let spans_err = c.async_client().spans().unwrap_err();
    assert_eq!(spans_err.code(), ErrorCode::Cancelled);
    assert!(spans_err.message().contains("spans"), "{spans_err}");
    assert!(
        spans_err.message().contains("client is closed"),
        "{spans_err}"
    );
    let tracing_err = c
        .async_client()
        .init_tracing(sdk::tracing::TracingConfig::new("svc"))
        .unwrap_err();
    assert_eq!(tracing_err.code(), ErrorCode::Cancelled);
    assert!(
        tracing_err.message().contains("initTracing"),
        "{tracing_err}"
    );
    assert!(
        tracing_err.message().contains("client is closed"),
        "{tracing_err}"
    );
    let _ = Client::from_env();
    let bad = Config::builder()
        .ca_cert_path("/nonexistent")
        .build()
        .unwrap();
    assert_eq!(Client::new(bad).unwrap_err().code(), ErrorCode::Config);
}
