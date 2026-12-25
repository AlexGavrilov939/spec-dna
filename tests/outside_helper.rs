//! Tests of the helper `common::outside`: `assert_untouched` must see each
//! change below the folder, also a change that no file shows.

mod common;

#[cfg(unix)]
mod outside {
    use super::common::outside::Outside;

    fn caught(what: &str, change: impl FnOnce(&Outside)) {
        let out = Outside::new(Some("text\n"));
        out.assert_untouched(what);
        // A file system with a coarse clock gives the same time to 2 writes
        // that come at once.
        std::thread::sleep(std::time::Duration::from_millis(50));
        change(&out);
        let seen = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            out.assert_untouched(what);
        }));
        assert!(seen.is_err(), "{what}: the change was not seen");
    }

    #[test]
    fn a_folder_that_stays_the_same_passes() {
        let out = Outside::new(Some("text\n"));
        out.assert_untouched("no change");
        let out = Outside::new(None);
        out.assert_untouched("no victim");
    }

    #[test]
    fn a_created_empty_folder_is_seen() {
        caught("an empty folder", |o| {
            std::fs::create_dir(o.dir.join("made")).unwrap();
        });
        caught("an empty folder in a folder", |o| {
            std::fs::create_dir_all(o.dir.join("a/b")).unwrap();
        });
    }

    #[test]
    fn a_temporary_file_that_is_made_and_removed_is_seen() {
        caught("a temporary file", |o| {
            let tmp = o.dir.join(".tmp-file");
            std::fs::write(&tmp, "x").unwrap();
            std::fs::remove_file(&tmp).unwrap();
        });
    }

    #[test]
    fn a_new_file_and_a_written_file_are_seen() {
        caught("a new file", |o| {
            std::fs::write(o.dir.join("new.txt"), "x").unwrap();
        });
        caught("a rewrite", |o| {
            std::fs::write(&o.victim, "text\n").unwrap();
        });
    }
}
