fn main() {}

// covers: requirements/gates#probe
#[cfg(test)]
#[test]
fn probes() -> Result<(), &'static str> {
    Err("no answer")
}
