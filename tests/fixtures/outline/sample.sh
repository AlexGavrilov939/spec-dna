#!/usr/bin/env bash
# Made up for the golden file of the rule of shell.
set -euo pipefail

LINE="${1:-line-1}"
count=$#
size=${#LINE}

# Print the usage text. A heredoc body is no code.
usage() {
  cat <<'TEXT'
Don't run this as root.
fake_function() {
  not a definition
}
TEXT
}

log () {
  echo "[$LINE] $*" >&2
}

# Start one pump.
# The second comment line belongs to the function too.
function start_pump {
  local pump="$1"
  log "start $pump"
  awk 'BEGIN { print "not_a_function() {" }'
}

function stop_pump() {
  local pump="$1"
  log "stop $pump"
}

cleanup()
{
  log "clean up"
}

if [ "$count" -gt 3 ]; then
  nested() {
    log "an indent means no definition"
  }
fi

main() {
  case "${1:-}" in
    start) start_pump "$2" ;;
    stop) stop_pump "$2" ;;
    *) usage ;;
  esac
  cleanup
}

main "$@"
