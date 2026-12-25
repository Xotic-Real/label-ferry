#!/usr/bin/env bash
# Builds the site with two compilers, and checks the site and the tool from the outside. Nothing is published
# unless every step passes.
#
# Usage: tools/check_all.sh [BASE_URL] [OUT]
#   BASE_URL  the address that the site will be served at (default: base_url in site/site.conf). Every page
#             names it as the address of the original.
#   OUT       where to leave the built site (default: _site)
set -euo pipefail
root=$(cd "$(dirname "$0")/.." && pwd)
base=${1:-$(sed -n 's/^base_url: *//p' "$root/site/site.conf" | tr -d '\r')}
out=${2:-"$root/_site"}
work=$(mktemp -d)
trap 'rm -r "$work"' EXIT

echo "1. The build that is published: the generator as the Rattle compiler compiled it."
grep -q avx2 /proc/cpuinfo || { echo "this machine has no AVX2, which that program needs" >&2; exit 1; }
(cd "$root" && sha256sum --check --quiet bin/SHA256SUMS)
# A file that came through a web page's upload may not be marked as a program, so copies that are get run.
install -m 755 "$root/bin/ssg" "$root/bin/label-ferry" "$work/"
"$work/ssg" build "$root/site" "$out" --base-url "$base" --canonical-base "$base"

echo "2. The same source compiled by rustc, with its overflow and bounds checks on, after its tests."
(cd "$root/ssg" && cargo test --quiet && cargo build --quiet)
"$root/ssg/target/debug/ssg" build "$root/site" "$work/second" --base-url "$base" --canonical-base "$base"
diff -r "$out" "$work/second"
echo "   the two builds are the same, byte for byte"

echo "3. The label tool: its tests, the program from each compiler against the browser's module on the same random"
echo "   files, and the module in the hands of somebody who opens, closes, types and changes their mind."
(cd "$root/ferry" && cargo test --quiet && cargo build --quiet)
python3 "$root/tools/program_check.py" "$work/label-ferry"
python3 "$root/tools/random_check.py" "$work/label-ferry" "$root/site/tool/ferry.wasm" 150 7
python3 "$root/tools/random_check.py" "$root/ferry/target/debug/ferry" "$root/site/tool/ferry.wasm" 150 7
node "$root/tools/session_check.js" "$root/site/tool/ferry.wasm" 300 7

echo "4. The pages against the tool's rules, and no date or version typed by hand."
python3 "$root/tools/facts_check.py"
python3 "$root/tools/prose_check.py" "$root/site"

echo "5. Every page parsed strictly, every link followed, the promises about scripts and connections checked, and"
echo "   nothing that hides the site from a search."
python3 "$root/tools/site_check.py" "$out" "$base" --published

echo "6. The way to pay: the one address that the site is given and no other, or none at all."
python3 "$root/tools/support_check.py" "$out" "$root/site"
if [ ! -e "$out/support" ]; then
  # So that a mistake on the support page shows now, and not on the day that somebody adds an address: a copy
  # of the site is given an example address of BIP 173, checked and thrown away.
  mkdir "$work/trial"
  cp -r "$root/site" "$work/trial/site"
  echo bc1qrp33g0q5c5txsp9arysrx4k6zdkfs4nce4xj0gdcccefvpysxf3qccfmv3 > "$work/trial/site/bitcoin-address.txt"
  "$work/ssg" build "$work/trial/site" "$work/trial/built" --base-url "$base" --canonical-base "$base"
  python3 "$root/tools/site_check.py" "$work/trial/built" "$base" --published
  python3 "$root/tools/support_check.py" "$work/trial/built" "$work/trial/site"
  echo "   that was a trial: the site that is published has no way to pay yet"
fi
