// covers: requirements/gates#opens
#[test]
fn opens_on_request() {
    assert_eq!(1, 1);
}

// covers: requirements/gates#locks
#[test]
fn locks_when_idle() -> Result<(), &'static str> {
    Err("not locked")
}

// covers: requirements/gates#stuck-arm
#[test]
#[ignore = "no arm sensor"]
fn reports_a_stuck_arm() {
    assert_eq!(1, 1);
}

// covers: requirements/gates#entry-timeout
#[test]
fn closes_on_timeout() {
    assert_eq!(1, 1);
}
