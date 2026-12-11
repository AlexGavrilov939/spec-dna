#!/usr/bin/env bash
# Writes the demo recording: demo.svg (light) and demo-dark.svg (dark), 2
# animated SVG files of the same geometry. tests/demo_recording.rs compares
# them with the files in docs/assets/.
# Usage: demo-record.sh [output folder]
#
# The binary is $SPEC_DNA, or else the spec-dna on PATH. The text comes from a
# run of examples/first-project/run.sh and from `context` in the repository
# that the run leaves. It shows the failed check and the title of the fix, not
# the other steps. In an output that it shows, it leaves out only whole lines,
# and it shows `...` there. It leaves out each line with a version or a commit id. Thus the
# same recording stays correct after a release.
set -euo pipefail
export LC_ALL=C

here=$(cd "$(dirname "$0")" && pwd)
root=$(dirname "$here")
out=${1:-$root/docs/assets}

if ! spec=$(command -v "${SPEC_DNA:-spec-dna}"); then
  echo "demo-record: no spec-dna; set SPEC_DNA or add spec-dna to PATH" >&2
  exit 1
fi
case $spec in
/*) ;;
*) spec=$PWD/$spec ;;
esac

tmp=$(mktemp -d "${TMPDIR:-/tmp}/spec-dna-demo.XXXXXX")
trap 'rm -rf "$tmp"' EXIT
# The example calls `spec-dna` by name, and $SPEC_DNA can have another name.
mkdir "$tmp/bin"
ln -s "$spec" "$tmp/bin/spec-dna"

if ! PATH=$tmp/bin:$PATH bash "$root/examples/first-project/run.sh" "$tmp/work" >"$tmp/run.txt" 2>&1; then
  cat "$tmp/run.txt" >&2
  exit 1
fi

# The same git settings as examples/lib.sh.
unset GIT_DIR GIT_WORK_TREE GIT_INDEX_FILE GIT_CONFIG_COUNT GIT_CONFIG_PARAMETERS
export GIT_CONFIG_GLOBAL=/dev/null GIT_CONFIG_NOSYSTEM=1
# The recording shows this command line, so the 2 cannot differ.
context="context src/cancel.py"
# shellcheck disable=SC2086 # The 2 words are 2 arguments.
(cd "$tmp/work/repo" && "$tmp/bin/spec-dna" $context) >"$tmp/context.txt"

# The story: one line `<kind> <text>` for each line of the recording. The
# kinds are note, cmd, out and gap. The second word of a note or of a command
# line is the time slot of the render step.
{
  # The failed `check` of the example, between its 2 explanations.
  awk '
    function leave_out() { if (!cut) print "out c ..."; cut = 1 }
    /^== / {
      if (bad) { fix = substr($0, 4); exit }
      cap = substr($0, 4); cmd = ""; next
    }
    /^\$ / { cmd = $0; next }
    cmd == "$ spec-dna check" && !bad && / error SD405 / {
      bad = 1
      print "note a " cap
      print "cmd b " cmd
    }
    bad && $0 != "" {
      if ($0 ~ /^SD[0-9]+ fix:/ || $0 ~ /^spec-dna check:/) leave_out()
      else { print "out c " $0; cut = 0 }
    }
    END {
      if (!bad || fix == "") {
        print "demo-record: the example has no failed check with SD405" > "/dev/stderr"
        exit 1
      }
      print "note d check exits with code 1, so a commit hook or CI stops the change."
      print "gap"
      print "note e " fix
    }
  ' "$tmp/run.txt"
  echo "cmd f \$ spec-dna $context"
  # The first section of the result. The header line holds the version.
  awk '
    NR == 1 { print "out g ..."; next }
    /^<!-- / { if (++sections > 1) exit }
    sections && $0 == "" { blank++; next }
    sections {
      for (; blank > 0; blank--) print "out g "
      print "out g " $0
    }
    END { print "out g ..." }
  ' "$tmp/context.txt"
} >"$tmp/story.txt"

if grep -q '[^ -~]' "$tmp/story.txt"; then
  echo "demo-record: the output is not ASCII, so the line wrap is not correct" >&2
  exit 1
fi

# Renders the story. The arguments are the colors: background, border, text,
# muted text, red, yellow, green and blue.
render() {
  awk -v bg="$1" -v border="$2" -v fg="$3" -v muted="$4" \
    -v red="$5" -v yellow="$6" -v green="$7" -v blue="$8" '
    BEGIN {
      cols = 76      # characters in one line: a phone can read this width
      cw = 868       # width of a character, in 1/100 px
      lh = 20        # line height in px
      left = 20
      top = 56       # baseline of the first line
      period = 24000 # one loop, in ms
      clear = 23500  # the screen empties here, before the next loop
      # The time at which each slot appears, in ms.
      # The first slot shows from the start, so no frame is empty.
      at["a"] = 0; at["b"] = 400; at["c"] = 1700; at["d"] = 4500
      at["e"] = 7500; at["f"] = 9000; at["g"] = 11000
      typed["b"] = 900; typed["f"] = 1400
      slots = "abcdefg"
    }
    function px(v) { return sprintf("%d.%02d", int(v / 100), v % 100) }
    function pct(t,    p) {
      p = int(t * 10000 / period)
      return sprintf("%d.%02d%%", int(p / 100), p % 100)
    }
    function esc(s) {
      gsub(/&/, "\\&amp;", s)
      gsub(/</, "\\&lt;", s)
      gsub(/>/, "\\&gt;", s)
      return s
    }
    function span(color, s) { return "<tspan fill=\"" color "\">" s "</tspan>" }
    function mark(s, re, color) {
      if (!match(s, re)) return s
      return substr(s, 1, RSTART - 1) span(color, substr(s, RSTART, RLENGTH)) substr(s, RSTART + RLENGTH)
    }
    function paint(kind, s,    t) {
      t = esc(s)
      if (kind == "cmd") return span(green, "$") substr(t, 2)
      if (kind == "note" || s == "..." || s ~ /^<!-- /) return span(muted, t)
      t = mark(t, "error SD[0-9]+ [a-z-]+", red)
      t = mark(t, "warning SD[0-9]+ [a-z-]+", yellow)
      return mark(t, "^SD[0-9]+ fix:", blue)
    }
    # One line of the screen. `textLength` gives each font the same columns.
    function put(kind, slot, s) {
      if (s != "") {
        body = body sprintf("<text class=\"%s\" x=\"%d\" y=\"%d\" textLength=\"%s\" xml:space=\"preserve\">%s</text>\n", \
          slot, left, top + rows * lh, px(length(s) * cw), paint(kind, s))
      }
      rows++
    }
    # Wraps at a space. A line that continues starts with `more`.
    function wrap(kind, slot, s, first, more,    p, head) {
      s = first s
      head = length(first)
      while (length(s) > cols) {
        for (p = cols + 1; p > head + 1 && substr(s, p, 1) != " "; p--) {}
        if (p <= head + 1) {
          put(kind, slot, substr(s, 1, cols))
          s = more substr(s, cols + 1)
        } else {
          put(kind, slot, substr(s, 1, p - 1))
          s = more substr(s, p + 1)
        }
        head = length(more)
      }
      put(kind, slot, s)
    }
    $0 == "gap" { rows++; next }
    {
      kind = $1
      slot = $2
      text = substr($0, length(kind) + length(slot) + 3)
      if (kind == "note") wrap(kind, slot, text, "# ", "# ")
      else if (kind == "cmd") {
        if (rows > 0 && slot == "f") rows++
        # The cover hides the command and moves off one character at a time.
        n = length(text) - 2
        covers = covers sprintf("<rect class=\"t%s\" x=\"%s\" y=\"%d\" width=\"%s\" height=\"%d\" fill=\"%s\" opacity=\"0\"/>\n", \
          slot, px(left * 100 + 2 * cw), top + rows * lh - 15, px(n * cw), lh, bg)
        chars[slot] = n
        put(kind, slot, text)
      } else wrap(kind, slot, text, "", "  ")
    }
    END {
      width = 2 * left + int(cols * cw / 100 + 0.99)
      height = top + (rows - 1) * lh + 22
      label = "A recording of spec-dna in a terminal. An agent renames a cited function and rewrites an accepted decision. spec-dna check reports error SD405 and stops the change. After the fix, spec-dna context gives the agent the sections for the file."
      printf "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 %d %d\" width=\"%d\" height=\"%d\" role=\"img\" aria-label=\"%s\">\n", width, height, width, height, label
      printf "<title>%s</title>\n", label
      print "<style>"
      printf "text{font-family:ui-monospace,SFMono-Regular,Menlo,Consolas,\047DejaVu Sans Mono\047,\047Liberation Mono\047,monospace;font-size:14px;fill:%s;white-space:pre}\n", fg
      # Without animation, each line shows: the final state.
      for (i = 1; i <= length(slots); i++) {
        s = substr(slots, i, 1)
        if (at[s] > 0) printf "@keyframes %s{0%%{opacity:0}%s{opacity:1}%s,100%%{opacity:0}}\n", s, pct(at[s]), pct(clear)
        else printf "@keyframes %s{0%%{opacity:1}%s,100%%{opacity:0}}\n", s, pct(clear)
        printf ".%s{animation:%s %ds step-end infinite}\n", s, s, period / 1000
        if (!(s in chars)) continue
        w = px(chars[s] * cw)
        end = at[s] + typed[s]
        printf "@keyframes t%s{0%%{opacity:0;transform:translateX(0)}%s{opacity:1;transform:translateX(0);animation-timing-function:steps(%d,end)}%s{opacity:1;transform:translateX(%spx)}%s,100%%{opacity:0;transform:translateX(%spx)}}\n", \
          s, pct(at[s]), chars[s], pct(end), w, pct(end + 20), w
        printf ".t%s{animation:t%s %ds step-end infinite}\n", s, s, period / 1000
      }
      print "@media (prefers-reduced-motion: reduce){*{animation:none!important}}"
      print "</style>"
      printf "<rect x=\"0.5\" y=\"0.5\" width=\"%d\" height=\"%d\" rx=\"8\" fill=\"%s\" stroke=\"%s\"/>\n", width - 1, height - 1, bg, border
      for (i = 0; i < 3; i++) printf "<circle cx=\"%d\" cy=\"16\" r=\"5\" fill=\"%s\"/>\n", 20 + i * 18, border
      printf "<path d=\"M1,32 H%d\" stroke=\"%s\"/>\n", width - 1, border
      # `print`, not `printf`: some awk versions limit the size of a format.
      ORS = ""
      print body covers
      print "</svg>\n"
    }
  ' "$tmp/story.txt"
}

render '#f6f8fa' '#d1d9e0' '#1f2328' '#59636e' '#cf222e' '#9a6700' '#1a7f37' '#0969da' >"$tmp/demo.svg"
render '#151b23' '#3d444d' '#e6edf3' '#9198a1' '#ff7b72' '#d29922' '#3fb950' '#4493f8' >"$tmp/demo-dark.svg"
mkdir -p "$out"
cp "$tmp/demo.svg" "$tmp/demo-dark.svg" "$out/"
