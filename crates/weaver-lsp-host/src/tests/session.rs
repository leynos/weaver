//! Session negotiation and owned capability snapshots across host operations.

use rstest::rstest;

use super::unit::{host_with_rust_server, server_error_context};
use crate::{
    errors::HostOperation,
    language::Language,
    server::ServerCapabilitySet,
    tests::support::{CallKind, RecordingLanguageServer, did_close_params, sample_uri},
};

#[rstest]
fn retries_failed_handshake_and_retains_owned_snapshots() {
    let language = Language::Rust;
    let encoding = lsp_types::PositionEncodingKind::UTF8;
    let capabilities =
        ServerCapabilitySet::new(true, true, true).with_position_encoding(Some(encoding.clone()));
    let server = RecordingLanguageServer::failing_initialize(capabilities, "try again");
    let handle = server.handle();
    let mut host = host_with_rust_server(server).expect("register Rust server");

    let result = host.diagnostics(language, sample_uri().expect("sample URI"));
    assert_eq!(
        server_error_context(&result),
        Some((language, HostOperation::Initialise))
    );
    assert_eq!(host.capabilities(language), None);
    assert_eq!(handle.calls(), [CallKind::Initialise]);
    handle.recover_initialization();
    host.diagnostics(language, sample_uri().expect("sample URI"))
        .expect("retry diagnostics");
    let snapshot = host.capabilities(language);
    let initialized = host.initialize(language).expect("initialized session");
    host.did_close(language, did_close_params().expect("close params"))
        .expect("close document");
    assert_eq!(initialized.language(), language);
    assert_eq!(initialized.position_encoding(), Some(&encoding));
    assert_eq!(snapshot, Some(initialized));
    assert_eq!(
        handle.calls(),
        [
            CallKind::Initialise,
            CallKind::Initialise,
            CallKind::Diagnostics,
            CallKind::DidClose
        ]
    );
}
