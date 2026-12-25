#!/usr/bin/env bash
# Prints `false` only when a pull request changed nothing the AppImage build reads: of the
# paths self-build.yml filters on, at most quality/tools.toml, and there only comments, blank
# lines and versions the recipe does not use. Prints `true` otherwise; an unexpected failure
# exits non-zero, and the workflow then builds too.
#   Usage (from the repository root): self-build-needed.sh EVENT_NAME BASE_SHA
set -euo pipefail

build() {
  echo "self build: $1" >&2
  echo true
  exit 0
}

base=${2:-}
[ "$1" = pull_request ] || build "not a pull request"
git cat-file -e "$base^{commit}" 2>/dev/null || build "no base commit in this checkout"

filter=$(sed -n '/^  pull_request:/,/^permissions:/s/^      - //p' .github/workflows/self-build.yml)
plain=$'^[A-Za-z0-9._/*\n-]+$'
[[ $filter =~ $plain ]] || build "no paths in the filter, or an unusual entry"

scratch=$(mktemp -d)
trap 'rm -rf "$scratch"' EXIT

git diff -z --name-only --no-renames "$base" HEAD > "$scratch/changed"
tools_changed=false
while IFS= read -r -d '' file; do
  [ "$file" != quality/tools.toml ] || { tools_changed=true; continue; }
  [ "$file" != editor/package.json ] || build "$file changed"
  while IFS= read -r pattern; do
    # shellcheck disable=SC2053 # the filter entries are globs on purpose
    [[ $file != $pattern ]] || build "$file changed"
  done <<< "$filter"
done < "$scratch/changed"
[ "$tools_changed" = true ] || build "quality/tools.toml did not change"

git show "$base:quality/tools.toml" > "$scratch/base.toml" 2>/dev/null \
  || build "the base has no quality/tools.toml"

# The tools the recipe installs, read from the base's Containerfile (unchanged here: a changed
# one already builds). Every loop head counts, comments included: exactly one, with a plain list.
git show "$base:packaging/appimage/Containerfile" > "$scratch/Containerfile" 2>/dev/null \
  || build "the base has no Containerfile"
heads=$(grep -o -E 'for [A-Za-z_][A-Za-z0-9_]* in' "$scratch/Containerfile" | wc -l || true)
[ "$heads" -eq 1 ] || build "the recipe has $heads loop heads, not one"
tools=$(grep -o -E 'for tool in [a-z0-9 -]*; do' "$scratch/Containerfile" \
  | sed -e 's/^for tool in //' -e 's/; do$//' || true)
[ -n "$tools" ] || build "the recipe's tool list cannot be read"

# The versions packaging/appimage/Containerfile reads, extracted with the same grep and sed.
recipe() {
  local tool version
  for tool in $tools; do
    version=$(grep -A1 "^name = \"$tool\"\$" "$1" | sed -n 's/^version = "\(.*\)"$/\1/p' || true)
    [ -n "$version" ] && [[ $version != *$'\n'* ]] || return 1
    echo "$tool $version"
  done
}
recipe_base=$(recipe "$scratch/base.toml") || build "the recipe cannot read the base versions"
recipe_head=$(recipe quality/tools.toml) || build "the recipe cannot read the new versions"
[ "$recipe_base" = "$recipe_head" ] || build "a version the recipe uses changed"

# Everything else must be the same once comments, blank lines and version values are gone.
blank() { sed -E -e '/^[[:space:]]*(#|$)/d' -e 's/^version = "[^"]*"$/version = ""/' "$1"; }
blank "$scratch/base.toml" > "$scratch/base.blank"
blank quality/tools.toml > "$scratch/head.blank"
cmp -s "$scratch/base.blank" "$scratch/head.blank" \
  || build "quality/tools.toml changed beyond other tools' versions"
echo false
