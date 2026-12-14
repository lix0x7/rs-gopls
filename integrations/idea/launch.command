#!/bin/bash
set -euo pipefail
export PATH="/opt/homebrew/bin:$PATH"
exec open -a "/Applications/IntelliJ IDEA CE.app" "$@"
