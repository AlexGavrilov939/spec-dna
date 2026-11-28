fn main() {}

#[cfg(test)]
mod tests {
    // covers: requirements/gates#main-timeout
    #[test]
    fn closes_on_timeout() -> Result<(), &'static str> {
        Err("still open")
    }
}
