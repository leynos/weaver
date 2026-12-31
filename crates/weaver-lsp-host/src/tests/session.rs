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

// The model records protocol calls directly rather than inspecting SessionState.
proptest::proptest! {
    #[test]
    fn generated_operations_preserve_session_lifetime(
        operations in proptest::collection::vec(0_u8..6, 1..32),
        failure_at in 0_usize..32,
        diagnostics_supported in proptest::bool::ANY,
    ) {
        let encoding = lsp_types::PositionEncodingKind::UTF8;
        let server = RecordingLanguageServer::new(
            ServerCapabilitySet::new(false, false, diagnostics_supported)
                .with_position_encoding(Some(encoding.clone())),
            crate::tests::support::ResponseSet::default(),
        );
        let handle = server.handle();
        let mut host = host_with_rust_server(server).expect("register generated server");
        let mut ready = false;
        let mut expected = Vec::new();
        let mut retained = None;
        for (index, operation) in operations.into_iter().enumerate() {
            if index == failure_at {
                handle.fail_initialization();
            } else {
                handle.recover_initialization();
            }
            let fails = !ready && index == failure_at && operation != 0;
            if operation != 0 && !ready {
                expected.push(CallKind::Initialise);
                ready = !fails;
            }
            let denied = operation == 2 && !diagnostics_supported;
            let result = perform_operation(&mut host, operation);
            if operation != 0 {
                proptest::prop_assert_eq!(result.is_err(), fails || denied);
            }
            if ready && !denied && !fails {
                match operation {
                    2 => expected.push(CallKind::Diagnostics),
                    3 => expected.push(CallKind::DidOpen),
                    4 => expected.push(CallKind::DidChange),
                    5 => expected.push(CallKind::DidClose),
                    _ => {}
                }
            }
            proptest::prop_assert_eq!(handle.calls(), expected.clone());
            let snapshot = host.capabilities(Language::Rust);
            proptest::prop_assert_eq!(snapshot.is_some(), ready);
            if let Some(summary) = snapshot {
                proptest::prop_assert_eq!(summary.language(), Language::Rust);
                proptest::prop_assert_eq!(summary.position_encoding(), Some(&encoding));
                if let Some(previous) = &retained {
                    proptest::prop_assert_eq!(&summary, previous);
                }
                retained = Some(summary);
            }
        }
    }
}

/// Drive requests and document notifications through the public host boundary.
fn perform_operation(host: &mut crate::LspHost, operation: u8) -> Result<(), crate::LspHostError> {
    use crate::tests::support::{did_change_params, did_open_params};
    let language = Language::Rust;
    match operation {
        0 => {
            let _ = host.capabilities(language);
            Ok(())
        }
        1 => {
            let snapshot = host.initialize(language)?;
            assert_eq!(host.capabilities(language), Some(snapshot));
            Ok(())
        }
        2 => host
            .diagnostics(language, sample_uri().expect("sample URI"))
            .map(|_| ()),
        3 => host.did_open(language, did_open_params().expect("open params")),
        4 => host.did_change(language, did_change_params().expect("change params")),
        5 => host.did_close(language, did_close_params().expect("close params")),
        _ => unreachable!("generated operation is within its alphabet"),
    }
}
