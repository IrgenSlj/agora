#!/bin/zsh
# measure.sh REPO_DIR LABEL [OUT_DIR]: the numbers a build or test change goes by.
# A clean build in a fresh target folder (time and size), then two warm test runs and the
# totals. Writes OUT_DIR/NAME-LABEL.txt (default OUT_DIR: the current folder). Run one
# measurement at a time: a second build on the machine skews both. See docs/practice.md.
zmodload zsh/datetime
repo=${1:?repo folder}; label=${2:?label, e.g. before}; out=${3:-$PWD}
name=${repo:t}; report=$out/$name-$label.txt
cd "$repo" || exit 1
: > "$report"
target=$(mktemp -d)
s=$EPOCHREALTIME
CARGO_TARGET_DIR=$target cargo build --workspace --all-targets --locked -q 2>&1 | tail -3 >> "$report"
printf 'clean_build_s %.1f\n' $(( EPOCHREALTIME - s )) >> "$report"
echo "clean_target $(du -sh "$target" | cut -f1)" >> "$report"
rm -rf "$target"
cargo test --workspace --locked -q > /dev/null 2>&1
log=$(mktemp)
for i in 1 2; do
  s=$EPOCHREALTIME
  cargo test --workspace --locked -q > "$log" 2>&1; rc=$?
  printf 'warm_test_s_%d %.1f rc=%d\n' $i $(( EPOCHREALTIME - s )) $rc >> "$report"
done
sum() { grep -o "[0-9]* $1" "$log" | awk '{s+=$1} END {print s+0}'; }
echo "passed $(sum passed) failed $(sum failed) ignored $(sum ignored)" >> "$report"
rm -f "$log"
cat "$report"
