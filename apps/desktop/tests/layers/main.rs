mod members;

use toml::Table;

use members::{assert_allowed, members, normal_dependencies};

const LIBRARY_CRATES: [&str; 11] = [
    "proto",
    "crypto",
    "transport",
    "capture",
    "codec",
    "audio",
    "input",
    "render",
    "session",
    "ui",
    "testkit",
];

const APPS: [&str; 4] = ["android", "desktop", "server", "vhci-attach"];

#[test]
fn every_planned_crate_exists_with_its_package_name() {
    let members = members();
    for name in LIBRARY_CRATES {
        let member = members
            .get(&format!("crates/{name}"))
            .unwrap_or_else(|| panic!("crates/{name} is missing"));
        assert_eq!(member.package, format!("coroom-{name}"));
    }
    assert_eq!(members["apps/desktop"].package, "coroom");
    assert_eq!(members["apps/server"].package, "coroom-server");
    assert_eq!(members["apps/android"].package, "coroom-android");
    assert_eq!(members["apps/vhci-attach"].package, "coroom-vhci-attach");
    assert_eq!(members.len(), LIBRARY_CRATES.len() + APPS.len());
}

#[test]
fn proto_and_crypto_do_not_depend_on_the_workspace() {
    let members = members();
    assert_allowed(&members, "crates/proto", &[]);
    assert_allowed(&members, "crates/crypto", &[]);
}

#[test]
fn the_design_system_does_not_depend_on_the_workspace() {
    let members = members();
    assert_allowed(&members, "crates/ui", &[]);
}

#[test]
fn transport_only_depends_on_proto_and_crypto() {
    let members = members();
    assert_allowed(&members, "crates/transport", &["proto", "crypto"]);
}

#[test]
fn session_only_orchestrates_lower_layers() {
    let members = members();
    assert_allowed(
        &members,
        "crates/session",
        &[
            "capture",
            "codec",
            "audio",
            "input",
            "transport",
            "proto",
            "crypto",
        ],
    );
}

#[test]
fn apps_only_depend_on_session_render_transport_and_ui() {
    let members = members();
    for app in APPS {
        assert_allowed(
            &members,
            &format!("apps/{app}"),
            &["session", "render", "transport", "ui"],
        );
    }
}

#[test]
fn the_checker_detects_a_violation() {
    let manifest: Table = r#"
        [package]
        name = "coroom-proto"

        [dependencies]
        renamed = { package = "coroom-crypto", workspace = true }

        [target.'cfg(windows)'.dependencies]
        coroom-transport = { path = "../transport" }

        [dev-dependencies]
        coroom-session = { path = "../session" }
    "#
    .parse()
    .expect("test manifest");
    let deps = normal_dependencies(&manifest);
    assert!(deps.contains(&"coroom-crypto".to_owned()));
    assert!(deps.contains(&"coroom-transport".to_owned()));
    assert!(!deps.contains(&"coroom-session".to_owned()));
}
