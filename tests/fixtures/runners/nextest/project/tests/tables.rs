// Rust has no table syntax with no dependency, so macros make the templates.

// An outer template: one module for each lane around a plain test.
macro_rules! lane {
    ($lane:ident, $result:expr) => {
        mod $lane {
            // covers: requirements/gates#lane-lamp
            #[test]
            fn lights_the_lamp() -> Result<(), &'static str> {
                $result
            }
        }
    };
}

lane!(north, Ok(()));
lane!(south, Err("lamp is dark"));

// An inner template: one function for each row, in nested modules.
mod counter {
    mod daily {
        macro_rules! counts {
            ($name:ident, $result:expr) => {
                #[test]
                fn $name() -> Result<(), &'static str> {
                    $result
                }
            };
        }

        counts!(counts_car_1, Ok(()));
        counts!(counts_car_2, Err("lost a car"));
    }
}
