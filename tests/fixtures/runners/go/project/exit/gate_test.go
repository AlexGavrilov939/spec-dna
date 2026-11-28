package exit

import "testing"

// covers: requirements/gates#exit-timeout
func TestClosesOnTimeout(t *testing.T) {
	t.Error("still open")
}
