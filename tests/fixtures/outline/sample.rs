//! A made-up pump controller. It is the input of the golden file of the rule
//! of Rust.

use std::fmt;

pub const LIMIT: u32 = 3;

/* A block comment on many lines.
fn not_a_definition() {}
*/

/// A pump of the field.
#[derive(Debug, Default)]
pub struct Pump {
    runs: u32,
}

pub enum State {
    Idle,
    Running { since: u64 },
}

pub trait Start {
    /// Starts the device.
    fn start(&mut self) -> State;

    fn stop(&mut self) {}
}

impl Start for Pump {
    #[inline]
    fn start(&mut self) -> State {
        self.runs += 1;
        State::Idle
    }
}

impl fmt::Display for Pump {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "pump {{{}}}", self.runs)
    }
}

const HELP: &str = r#"
usage: pump --label "<name>
fn this_line_is_text() {}
struct "AlsoText";
"#;

pub(crate) async fn run<T>(devices: &mut [T]) -> u32
where
    T: Start,
{
    let mut count = 0;
    for device in devices {
        device.start();
        count += 1;
    }
    count
}

#[cfg(test)]
mod tests {
    use super::*;

    /* A note about the case.
    fn not_a_member() {}
    */
    #[test]
    fn a_new_pump_has_no_run() {
        assert_eq!(Pump::default().runs, 0);
    }

    fn helper() -> &'static str {
        "
fn text_of_a_string() {}
"
    }
}
