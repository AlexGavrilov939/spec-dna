// covers: requirements/gates#exit-timeout
#[test]
fn closes_on_timeout() -> Result<(), &'static str> {
    Err("still open")
}
