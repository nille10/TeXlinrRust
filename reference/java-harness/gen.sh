#!/bin/bash
# gen.sh name input [opts...]
set -e
name=$1; input=$2; shift 2
rm -rf img && cp -r img.orig img
rm -rf ~/.java/.userPrefs
java -Djava.awt.headless=false -cp TeXlinr-1.0.0.jar:../harness Harness "$input" "ref/$name" "$@" >/dev/null 2>ref-$name.err || { echo "FEHLER $name"; tail -5 ref-$name.err; }
cp img/figures.properties "ref/$name/figures.properties.after"
