//! Guard the daemon manual generated during the package build.
//!
//! Read the actual Cargo output so a missing page or a return to the former
//! package-relative staging directory fails independently of release packaging.

use cap_std::{ambient_authority, fs::Dir};

#[test]
fn daemon_manual_is_generated_in_cargo_output() {
    let output = Dir::open_ambient_dir(env!("OUT_DIR"), ambient_authority())
        .expect("open daemon build output");
    let page = output
        .read_to_string("weaverd.1")
        .expect("read daemon manual");
    assert!(
        page.contains(".TH \"WEAVERD\""),
        "manual title must name the daemon"
    );
    assert!(
        page.contains(&format!("weaverd {}", env!("CARGO_PKG_VERSION"))),
        "manual footer must contain the package version"
    );
    assert!(
        page.contains(".B weaverd"),
        "manual synopsis must name the daemon"
    );
    let package = Dir::open_ambient_dir(env!("CARGO_MANIFEST_DIR"), ambient_authority())
        .expect("open daemon package");
    assert!(
        !package.exists("target/generated-man"),
        "manual generation must not create the former package staging directory"
    );
}
