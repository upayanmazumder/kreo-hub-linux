use super::*;
use rstest::rstest;
use std::os::unix::fs::PermissionsExt;

fn doctor(root: &Path, home: Option<PathBuf>) -> Doctor {
    Doctor {
        root: root.to_owned(),
        home,
        paths: None,
        wine: None,
        helper: Err(LocateError::NoExe),
    }
}

fn write(path: &Path, text: &str) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
}

#[rstest]
#[case("wine-11.23", Some((11, 23)))]
#[case("wine-9.0 (Staging)", Some((9, 0)))]
#[case("wine-10.0-rc2", Some((10, 0)))]
#[case("wine-8", Some((8, 0)))]
#[case("Wine 11.23", None)]
#[case("", None)]
fn wine_versions(#[case] text: &str, #[case] version: Option<(u32, u32)>) {
    assert_eq!(parse_wine_version(text), version);
}

#[rstest]
#[case("DRIVER=hid-generic\nHID_ID=0003:00003554:0000FA09\n", Some((0x3554, 0xfa09)))]
#[case("HID_ID=0003:0000258A:0000010C", Some((0x258a, 0x010c)))]
#[case("HID_NAME=x\n", None)]
#[case("HID_ID=0003:3554", None)]
fn hid_ids(#[case] uevent: &str, #[case] id: Option<(u32, u32)>) {
    assert_eq!(parse_hid_id(uevent), id);
}

#[test]
fn lines_start_with_the_status() {
    let check = Check::new(Status::Ok, "wine", "wine-11.23");
    assert_eq!(check.to_string(), "ok   wine: wine-11.23");
    let check = Check::new(Status::Fail, "hub", "x");
    assert_eq!(check.to_string(), "fail hub: x");
}

#[test]
fn rules_are_found_in_any_dir() {
    let root = tempfile::tempdir().unwrap();
    let home = root.path().join("home");
    let doctor = doctor(root.path(), Some(home.clone()));
    assert_eq!(doctor.udev_rule().status, Status::Fail);
    assert_eq!(doctor.pipewire_rule().status, Status::Fail);

    write(&root.path().join("etc/udev/rules.d").join(UDEV_RULE), "");
    write(&home.join(PIPEWIRE_USER_DIR).join(PIPEWIRE_RULE), "");
    assert_eq!(doctor.udev_rule().status, Status::Ok);
    assert_eq!(doctor.pipewire_rule().status, Status::Ok);
}

#[test]
fn hidraw_checks_only_swarm_nodes() {
    let root = tempfile::tempdir().unwrap();
    let doctor = doctor(root.path(), None);
    let class = root.path().join("sys/class/hidraw");
    assert_eq!(doctor.hidraw().detail, "No Swarm 75 is connected.");

    write(
        &class.join("hidraw0/device/uevent"),
        "HID_ID=0003:0000046D:0000C52B\n",
    );
    write(
        &class.join("hidraw3/device/uevent"),
        "HID_ID=0003:00003554:0000FA09\n",
    );
    write(&root.path().join("dev/hidraw3"), "");
    let check = doctor.hidraw();
    assert_eq!(
        (check.status, check.detail.as_str()),
        (Status::Ok, "hidraw3")
    );

    let node = root.path().join("dev/hidraw3");
    fs::set_permissions(&node, fs::Permissions::from_mode(0o400)).unwrap();
    // Root can write any file, so the denied case only shows for other users.
    if rustix::fs::access(&node, Access::WRITE_OK).is_err() {
        assert_eq!(doctor.hidraw().status, Status::Fail);
    }
    write(
        &class.join("hidraw4/device/uevent"),
        "HID_ID=0003:0000258A:0000010C\n",
    );
    assert_eq!(doctor.hidraw().status, Status::Fail);
}

#[test]
fn missing_paths_fail_the_hub_checks() {
    let root = tempfile::tempdir().unwrap();
    let checks = doctor(root.path(), None).hub();
    assert_eq!(
        checks.map(|check| check.status),
        [Status::Fail, Status::Fail, Status::Warn]
    );
}

#[test]
fn missing_wine_fails() {
    let root = tempfile::tempdir().unwrap();
    assert_eq!(doctor(root.path(), None).wine().status, Status::Fail);
}
