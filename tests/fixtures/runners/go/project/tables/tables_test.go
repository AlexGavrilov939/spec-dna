package tables

import (
	"fmt"
	"testing"
)

// covers: requirements/gates#lane-lamp
func TestLaneLamp(t *testing.T) {
	// An outer template: one group for each lane around a plain subtest.
	for _, lane := range []string{"north", "south"} {
		t.Run("lane "+lane, func(t *testing.T) {
			t.Run("lights the lamp", func(t *testing.T) {
				if lane != "north" {
					t.Error("lamp is dark")
				}
			})
		})
	}
}

// covers: requirements/gates#count
func TestCounter(t *testing.T) {
	// An inner template: one subtest for each row of a table.
	t.Run("daily", func(t *testing.T) {
		for _, car := range []int{1, 2} {
			t.Run(fmt.Sprintf("counts car %d", car), func(t *testing.T) {
				if car != 1 {
					t.Error("lost a car")
				}
			})
		}
	})
}
