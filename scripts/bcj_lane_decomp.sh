#!/usr/bin/env bash
# BCJ x86 census decode-wall decomposition (mission jza-jz-decode-1).
#
# Builds 7zz-written twin fixtures per member and times their legs,
# interleaved rep by rep so clock drift hits all legs alike:
#
#   bcj.7z  -m0=bcj -m1=lzma2  (the census lane's archive: the wall's subject)
#   l2.7z   -m0=lzma2 -md=1m   (the lzma2-only twin: the base leg)
#   bcc.7z  -m0=bcj -m1=copy   (stores the BCJ stream verbatim: the bytes the
#                               filter-alone leg runs on — the F50 method)
#
# Legs (5 reps, median printed): 7zz t per -mmt 1..4 (best == the census
# denominator), 7zippy t, both engines' x; per-member byte-exactness of
# ours on the chain; and jumpzippy's filter-alone pass via
# examples/x86_wall.rs on the stored stream.
#
# usage: scripts/bcj_lane_decomp.sh <7zz> <7zippy> <corpus-root> <outdir> [reps]
#   corpus-root contains silesia-* and squishy-* member files
set -u
Z7Z=${1:?7zz path}
OUR7=${2:?7zippy path}
BZ=${3:?corpus root}
OUT=${4:?output dir}
REPS=${5:-5}
rm -rf "$OUT"; mkdir -p "$OUT"
rows="$OUT/rows.csv"

members=(
  "$BZ/silesia-ooffice:silesia/ooffice"
  "$BZ/silesia-sao:silesia/sao"
  "$BZ/silesia-mr:silesia/mr"
  "$BZ/silesia-nci:silesia/nci"
  "$BZ/silesia-x-ray:silesia/x-ray"
  "$BZ/silesia-reymont:silesia/reymont"
  "$BZ/squishy-minjs.min.js:squishy/minjs.min.js"
  "$BZ/squishy-data.json:squishy/data.json"
  "$BZ/squishy-data.sqlite:squishy/data.sqlite"
  "$BZ/squishy-winexe.exe:squishy/winexe.exe"
  "$BZ/squishy-armexe.elf:squishy/armexe.elf"
  "$BZ/squishy-data.csv:squishy/data.csv"
)

declare -A SRC=()
MEMBERS=()
for e in "${members[@]}"; do
  src=${e%%:*}; m=${e#*:}
  [ -f "$src" ] || { echo "skip $m (no $src)"; continue; }
  SRC[$m]=$src
  MEMBERS+=("$m")
done

for m in "${MEMBERS[@]}"; do
  src=${SRC[$m]}; tag=$(echo "$m" | tr '/' '-'); d="$OUT/$tag"
  echo "== $m =="
  rm -rf "$d"; mkdir -p "$d/xu" "$d/x7"
  "$Z7Z" a -t7z -m0=bcj -m1=lzma2 -mmt=1 -mx=5 "$d/bcj.7z" "$src" >/dev/null 2>&1 || echo "BUILD-FAIL bcj $m"
  "$Z7Z" a -t7z -m0=lzma2 -md=1m -mmt=1 -mx=5 "$d/l2.7z" "$src" >/dev/null 2>&1 || echo "BUILD-FAIL l2 $m"
  "$Z7Z" a -t7z -m0=bcj -m1=copy -mmt=1 "$d/bcc.7z" "$src" >/dev/null 2>&1 || echo "BUILD-FAIL bcc $m"
done

echo "member,leg,ns" > "$rows"
for rep in $(seq 1 "$REPS"); do
  for m in "${MEMBERS[@]}"; do
    tag=$(echo "$m" | tr '/' '-'); d="$OUT/$tag"
    for st in 1 2 3 4; do
      b=$(date +%s%N); "$Z7Z" t -mmt=$st "$d/bcj.7z" >/dev/null 2>&1; a=$?
      echo "$m,t_bcj_7zz$st,$(( $(date +%s%N) - b ))" >> "$rows"; [ $a = 0 ] || echo "SEV $m t_7zz$st"
    done
    b=$(date +%s%N); "$OUR7" t "$d/bcj.7z" >/dev/null 2>&1; a=$?
    echo "$m,t_bcj_us,$(( $(date +%s%N) - b ))" >> "$rows"; [ $a = 0 ] || echo "SEV $m t_us_bcj"
    for st in 1 2 3 4; do
      b=$(date +%s%N); "$Z7Z" t -mmt=$st "$d/l2.7z" >/dev/null 2>&1; a=$?
      echo "$m,t_l2_7zz$st,$(( $(date +%s%N) - b ))" >> "$rows"; [ $a = 0 ] || echo "SEV $m t_l2_7zz$st"
    done
    b=$(date +%s%N); "$OUR7" t "$d/l2.7z" >/dev/null 2>&1; a=$?
    echo "$m,t_l2_us,$(( $(date +%s%N) - b ))" >> "$rows"; [ $a = 0 ] || echo "SEV $m t_us_l2"
    rm -rf "$d/xu"; mkdir -p "$d/xu"
    b=$(date +%s%N); "$OUR7" x -o"$d/xu" "$d/bcj.7z" >/dev/null 2>&1; a=$?
    echo "$m,x_bcj_us,$(( $(date +%s%N) - b ))" >> "$rows"; [ $a = 0 ] || echo "SEV $m x_us"
    rm -rf "$d/x7"; mkdir -p "$d/x7"
    b=$(date +%s%N); "$Z7Z" x -o"$d/x7" -y "$d/bcj.7z" >/dev/null 2>&1
    echo "$m,x_bcj_7zz,$(( $(date +%s%N) - b ))" >> "$rows"
    rm -rf "$d/xu"; mkdir -p "$d/xu"
    b=$(date +%s%N); "$OUR7" x -o"$d/xu" "$d/l2.7z" >/dev/null 2>&1; a=$?
    echo "$m,x_l2_us,$(( $(date +%s%N) - b ))" >> "$rows"; [ $a = 0 ] || echo "SEV $m x_us_l2"
    rm -rf "$d/x7"; mkdir -p "$d/x7"
    b=$(date +%s%N); "$Z7Z" x -o"$d/x7" -y "$d/l2.7z" >/dev/null 2>&1
    echo "$m,x_l2_7zz,$(( $(date +%s%N) - b ))" >> "$rows"
  done
done

for m in "${MEMBERS[@]}"; do
  src=${SRC[$m]}; tag=$(echo "$m" | tr '/' '-'); d="$OUT/$tag"
  rm -rf "$d/xu"; mkdir -p "$d/xu"; "$OUR7" x -o"$d/xu" "$d/bcj.7z" >/dev/null 2>&1
  if diff -q "$src" "$d/xu/$(basename "$src")" >/dev/null 2>&1; then
    echo "$m,x_exact,ok" >> "$rows"; else echo "$m,x_exact,FAIL" >> "$rows"; fi
done

for m in "${MEMBERS[@]}"; do
  src=${SRC[$m]}; tag=$(echo "$m" | tr '/' '-'); d="$OUT/$tag"
  "$(dirname "$0")/../target/release/examples/x86_wall" "$src" "$d/bcc.7z" 15 \
    >> "$OUT/x86wall.csv" 2>>"$OUT/x86wall.err" || echo "WALL-FAIL $m"
done
echo "rows: $(wc -l < "$rows")"
