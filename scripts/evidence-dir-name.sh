#!/bin/sh
# Print the releases/ directory name for a repository and tag.
# Usage: evidence-dir-name.sh <repository> <tag>
# Example: evidence-dir-name.sh core v1.4.0   ->   core-v1-4-0
# Names stay lowercase kebab-case: a leading dot is dropped and dots become hyphens.
set -eu

if [ "$#" -ne 2 ]; then
  echo "usage: evidence-dir-name.sh <repository> <tag>" >&2
  exit 2
fi

printf '%s-%s\n' "$1" "$2" | tr 'A-Z' 'a-z' | sed 's/^\.//; s/\./-/g; s/\+/-/g'
