#!/usr/bin/env bash
# Shows what a change does to what readers see, before it is accepted and published: every line of the
# pages, the tables and the copy of the tool that differs between a commit and the files here.
#
# Usage: tools/what_changed.sh [COMMIT]
#   COMMIT  what to compare with (default: the last commit)
#
# Each side is built by its own bin/ssg. The site here is built from a copy, with its changes accepted in
# the copy alone, so this writes nothing into the repository. The Markdown copy of a page stands for the
# page, since tools/site_check.py holds the two to the same words and figures.
set -euo pipefail
root=$(cd "$(dirname "$0")/.." && pwd)
commit=$(git -C "$root" rev-parse --verify --quiet "${1:-HEAD}^{commit}") || { echo "there is no commit '${1:-HEAD}' to compare with" >&2; exit 2; }
work=$(mktemp -d)
trap 'rm -r "$work"' EXIT
mkdir "$work/old" "$work/new"
git -C "$root" archive "$commit" site bin | tar -x -C "$work/old"
cp -r "$root/site" "$root/bin" "$work/new/"
today=$(date -u +%F)
for side in old new; do
  chmod +x "$work/$side/bin/ssg"
  accept=()
  [ $side = old ] || accept=(--accept "$today")
  "$work/$side/bin/ssg" build "$work/$side/site" "$work/$side/built" "${accept[@]}" | sed "s/^/$side: /"
done
echo
cd "$work"
# Left out are the copies of what is compared: the pages themselves, the data as JSON, and all of it in one file.
same=yes
diff -ruN --exclude='*.html' --exclude='*.json' --exclude=llms-full.txt old/built new/built || same=no
# The page for a missing address has no Markdown copy. It also shows the menu and the foot of every page.
diff -u old/built/404.html new/built/404.html || same=no
# A page's title, trail and links aren't in its Markdown copy.
framed=$(diff -rq --exclude='*.md' old/built new/built | sed -n 's/^Files old\/built\/\(.*\.html\) and .* differ$/\1/p' || true)
if [ $same = yes ] && [ -n "$framed" ]; then
  echo "only the title, the trail or the links of these pages have changed:"
  sed 's/^/  /' <<< "$framed"
elif [ $same = yes ]; then
  echo "nothing that a reader sees has changed"
fi
