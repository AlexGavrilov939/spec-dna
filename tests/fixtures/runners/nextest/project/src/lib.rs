// A failing test returns an `Err`. A panic prints a thread id of one run.
pub mod arm;

// covers: requirements/gates#blinks
#[cfg(test)]
#[test]
fn blinks() -> Result<(), &'static str> {
    Err("the lamp stays on")
}

#[cfg(test)]
mod tests {
    // covers: requirements/gates#alarms
    #[test]
    fn alarms() -> Result<(), &'static str> {
        Err("no alarm")
    }
}
