package entry

import "testing"

// covers: requirements/gates#opens
func TestOpensOnRequest(t *testing.T) {
}

// covers: requirements/gates#locks
func TestLocksWhenIdle(t *testing.T) {
	t.Error("not locked")
}

// covers: requirements/gates#stuck-arm
func TestReportsAStuckArm(t *testing.T) {
	t.Skip("no arm sensor")
}

// covers: requirements/gates#entry-timeout
func TestClosesOnTimeout(t *testing.T) {
}
