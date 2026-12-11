#!/usr/bin/env bash
# Writes the demo recording: demo.svg (light) and demo-dark.svg (dark), 2
# animated SVG files of the same geometry. tests/demo_recording.rs compares
# them with the files in docs/assets/.
# Usage: demo-record.sh [output folder]
#
# The binary is $SPEC_DNA, or else the spec-dna on PATH. The text comes from a
# run of examples/one-change/run.sh: 1 higher-risk change. The recording shows
# `next` before the proof, `finish` with no acceptance record and `finish`
# after it. In an output that it shows, it leaves out only whole lines, and it
# shows `...` there. It leaves out each line with a version or a commit id. Thus
# the same recording stays correct after a release.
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

if ! PATH=$tmp/bin:$PATH bash "$root/examples/one-change/run.sh" "$tmp/work" >"$tmp/run.txt" 2>&1; then
  cat "$tmp/run.txt" >&2
  exit 1
fi

# The story: one line `<kind> <text>` for each line of the recording. The
# kinds are note, cmd, out and gap. The second word of a note or of a command
# line is the time slot of the render step. The steps of the script output
# start with `$ `, and a part of the story starts with `== `.
awk '
  function leave_out() { if (!cut) print "out " slot " ..."; cut = 1 }
  /^\$ / {
    step = ""
    if ($0 == "$ spec-dna next sensor-timeout" && ++nexts == 2) {
      step = "next"; slot = "c"
      print "note a The intent, the spec and the plan are approved. The agent wrote the code."
      print "cmd b " $0
    }
    if ($0 == "$ spec-dna finish sensor-timeout") {
      if (++finishes == 1) {
        step = "stop"; slot = "e"
        print "gap"
        print "note d The agent links the test. The change is higher-risk, and finish stops."
        print "cmd d " $0
      } else {
        step = "done"; slot = "g"
        print "gap"
        print "note f A second agent accepts the change. finish closes it."
        print "cmd f " $0
      }
    }
    cut = 0
    next
  }
  /^== / { step = ""; next }
  step == "" || $0 == "" { next }
  step == "next" {
    if ($0 ~ /^base /) leave_out(); else { print "out " slot " " $0; cut = 0 }
  }
  step == "stop" {
    if ($0 ~ /^SD[0-9]+ fix:/) leave_out(); else { print "out " slot " " $0; cut = 0 }
  }
  step == "done" {
    if ($0 ~ /^(wrote|removed) /) { print "out " slot " " $0; cut = 0 } else leave_out()
  }
  END {
    if (nexts < 2 || finishes < 2) {
      print "demo-record: the example has no longer the 3 steps of the story" > "/dev/stderr"
      exit 1
    }
  }
' "$tmp/run.txt" >"$tmp/story.txt"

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
      cols = 64      # characters in one line: a phone can read this width
      cw = 868       # width of a character, in 1/100 px
      lh = 20        # line height in px
      left = 20
      top = 56       # baseline of the first line
      period = 24000 # one loop, in ms
      # The recording has 3 screens at one place, so no screen has a large
      # blank area. The time at which each slot appears and leaves, in ms. The
      # first screen shows its command and its output from the start.
      at["a"] = 0; at["b"] = 0; at["c"] = 0
      at["d"] = 7000; at["e"] = 9000
      at["f"] = 15500; at["g"] = 17500
      to["a"] = 7000; to["b"] = 7000; to["c"] = 7000
      to["d"] = 15500; to["e"] = 15500
      to["f"] = period; to["g"] = period
      typed["d"] = 1100; typed["f"] = 1100
      start["d"] = 7500; start["f"] = 16000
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
      t = mark(t, "error SD[0-9]+( [a-z]+-[a-z-]+)?", red)
      t = mark(t, "warning SD[0-9]+ [a-z-]+", yellow)
      return mark(t, "^SD[0-9]+ fix:", blue)
    }
    # One line of the screen. `textLength` gives each font the same columns.
    function put(kind, slot, s) {
      if (s != "") {
        # A renderer with no CSS shows the first screen only: each line of
        # another screen is hidden by an attribute, which the animation wins.
        body = body sprintf("<text class=\"%s\"%s x=\"%d\" y=\"%d\" textLength=\"%s\" xml:space=\"preserve\">%s</text>\n", \
          slot, at[slot] > 0 ? " opacity=\"0\"" : "", left, top + rows * lh, px(length(s) * cw), paint(kind, s))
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
    # A gap starts the next screen at the top of the terminal.
    $0 == "gap" { if (rows > most) most = rows; rows = 0; next }
    {
      kind = $1
      slot = $2
      text = substr($0, length(kind) + length(slot) + 3)
      if (kind == "note") wrap(kind, slot, text, "# ", "# ")
      else if (kind == "cmd") {
        if (rows > 0 && slot == "b") rows++
        # The cover hides the command and moves off one character at a time.
        if (slot in typed) {
          n = length(text) - 2
          covers = covers sprintf("<rect class=\"t%s\" x=\"%s\" y=\"%d\" width=\"%s\" height=\"%d\" fill=\"%s\" opacity=\"0\"/>\n", \
            slot, px(left * 100 + 2 * cw), top + rows * lh - 15, px(n * cw), lh, bg)
          chars[slot] = n
        }
        put(kind, slot, text)
      } else wrap(kind, slot, text, "", "  ")
    }
    END {
      width = 2 * left + int(cols * cw / 100 + 0.99)
      if (rows > most) most = rows
      height = top + (most - 1) * lh + 22
      label = "A recording of one change in a terminal. spec-dna next shows that a requirement has no proof. spec-dna finish stops with the error SD927, because no second agent accepted the change. Then finish writes the requirement into docs and deletes the folder of the change."
      printf "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 %d %d\" width=\"%d\" height=\"%d\" role=\"img\" aria-label=\"%s\">\n", width, height, width, height, label
      printf "<title>%s</title>\n", label
      print "<style>"
      printf "text{font-family:ui-monospace,SFMono-Regular,Menlo,Consolas,\047DejaVu Sans Mono\047,\047Liberation Mono\047,monospace;font-size:14px;fill:%s;white-space:pre}\n", fg
      # Without animation, also with reduced motion, the first screen shows. The
      # other screens do not fit its height.
      for (i = 1; i <= length(slots); i++) {
        s = substr(slots, i, 1)
        printf "@keyframes %s{", s
        if (at[s] > 0) printf "0%%{opacity:0}%s{opacity:1}", pct(at[s])
        else printf "0%%{opacity:1}"
        if (to[s] < period) printf "%s,100%%{opacity:0}}\n", pct(to[s])
        else printf "100%%{opacity:1}}\n"
        printf ".%s{animation:%s %ds step-end infinite}\n", s, s, period / 1000
        if (!(s in chars)) continue
        w = px(chars[s] * cw)
        end = start[s] + typed[s]
        # The cover hides the command until the typing starts.
        printf "@keyframes t%s{0%%{opacity:0;transform:translateX(0)}%s{opacity:1;transform:translateX(0)}%s{opacity:1;transform:translateX(0);animation-timing-function:steps(%d,end)}%s{opacity:1;transform:translateX(%spx)}%s,100%%{opacity:0;transform:translateX(%spx)}}\n", \
          s, pct(at[s]), pct(start[s]), chars[s], pct(end), w, pct(end + 20), w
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
