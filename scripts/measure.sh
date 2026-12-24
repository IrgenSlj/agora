#!/bin/zsh
# measure.sh REPO_DIR [LABEL]: the numbers a build or test change goes by, saved to
# REPO_DIR/lab/measure/LABEL.txt (LABEL is `last` when none is given), which Git must ignore.
# `agora health` shows the newest. All work happens in a fresh copy of the last commit, so edits
# in progress neither count nor lose their build. Run one at a time: see docs/practice.md.
export LC_NUMERIC=C  # a decimal point in every time below; the tests keep the person's own language
zmodload zsh/datetime
repo=${1:?repo folder}; label=${2:-last}
repo=${repo:A}; report=$repo/lab/measure/$label.txt
if ! git -C "$repo" check-ignore -q "lab/measure/$label.txt"; then
  echo "measure.sh: Git does not ignore $report: add /lab/ to .gitignore" >&2; exit 1
fi
work=$(mktemp -d) || exit 1
trap 'rm -rf "$work"' EXIT
trap 'exit 1' INT TERM
git clone -q --local "$repo" "$work/copy" && cd "$work/copy" || exit 1
export CARGO_TARGET_DIR=$work/target
new=$work/report; log=$work/log
# Runs a command and leaves its time in `ms` and its exit code in `rc`.
timed() { local s=$EPOCHREALTIME; "$@" > "$log" 2>&1; rc=$?; ms=$(( int((EPOCHREALTIME - s) * 1000) )); }
zmodload zsh/mathfunc
build=(cargo build --workspace --all-targets --locked -q)

at=$(date -u +%Y-%m-%dT%H:%M:%SZ)
print "at $at\ncommit $(git rev-parse --short=8 HEAD)" > "$new"
# Work waiting for a core, in percent of the cores: over 100 the times below come out too long.
cores=$(getconf _NPROCESSORS_ONLN)
uptime | sed 's/.*load average[s]*: *//' | awk -v n="$cores" '{sub(",", "", $1); print "load_percent " int($1*100/n)}' >> "$new"
timed $build
if (( rc )); then tail -20 "$log" >&2; echo "measure.sh: the build failed" >&2; exit 1; fi
print "clean_build_ms $ms\nclean_target_mb $(du -sm "$CARGO_TARGET_DIR" | cut -f1)" >> "$new"
# One edit in the source file that changed most often of late.
edited=$(git log -300 --name-only --format= -- '*.rs' | grep -E '(^|/)src/' | sort | uniq -c | sort -rn |
  awk '{print $2}' | while read -r f; do [[ -f $f ]] && { print -r -- "$f"; break }; done)
if [[ -n $edited ]]; then
  echo '// one edit' >> "$edited"
  timed $build
  print -r -- "rebuild_ms $ms $edited" >> "$new"
fi
test=(cargo test --workspace --locked -q --no-fail-fast)
timed $test
for i in 1 2; do timed $test; echo "tests_ms $ms" >> "$new"; done
sum() { grep -o "[0-9]* $1" "$log" | awk '{s+=$1} END {print s+0}'; }
failed=$(sum failed)
echo "passed $(sum passed)\nignored $(sum ignored)" >> "$new"
# A program that dies counts no failed test: then the file holds no `failed` line, for "not known".
(( rc && ! failed )) || echo "failed $failed" >> "$new"
grep -oE '^---- .* stdout ----$' "$log" | sort -u | awk '{print "failed_test " $2}' >> "$new"
if cargo nextest --version > /dev/null 2>&1; then
  timed cargo nextest run --workspace --locked --no-fail-fast --status-level all \
    --final-status-level none --hide-progress-bar --color never
  sed -nE 's/^ *(PASS|SLOW|FAIL) \[ *([0-9.]+)s\] (\([^)]*\) )?/\2 /p' "$log" | sort -rn | head -5 |
    awk '{ms=int($1*1000); $1=""; print "slow_test_ms " ms $0}' >> "$new"
fi
mkdir -p "${report:h}" && mv "$new" "$report" && cat "$report"
