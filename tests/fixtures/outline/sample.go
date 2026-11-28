// Package valve is made up for the golden file of the rule of Go.
package valve

import (
	"fmt"
	"strings"
)

const Limit = 3

var (
	// mark is not the start of a block comment.
	mark  = "/*"
	quote = '`'
	depth int
)

/* A block comment on many lines.
func notADefinition() {}
*/

// Valve is one valve.
type Valve struct {
	open bool
}

type Opener interface {
	Open() error
}

// Open opens the valve.
func (v *Valve) Open() error {
	v.open = true
	return nil
}

const help = `
usage: valve "<name>
func thisLineIsText() {}
`

func Join[T fmt.Stringer](items []T) string {
	var out []string
	for _, item := range items {
		out = append(out, item.String())
	}
	return strings.Join(out, "`")
}

func main() {}
