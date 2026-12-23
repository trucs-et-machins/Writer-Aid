#!/usr/bin/env bash
# Prints `false` only when a pull request changed nothing the AppImage build reads, apart from
# the versions of tools the recipe does not use (quality/tools.toml). Prints `true` otherwise.
# Used by the decide job of self-build.yml. The paths come from that workflow's pull_request
# filter, so the two cannot drift apart. Unexpected failures exit non-zero: the workflow builds.
#   Usage (from the repository root): self-build-needed.sh EVENT_NAME BASE_SHA
set -euo pipefail

build() {
  echo "self build: $1" >&2
  echo true
  exit 0
}

event=$1
base=${2:-}
[ "$event" = pull_request ] || build "not a pull request"
[ -n "$base" ] || build "no base commit given"
git cat-file -e "$base^{commit}" 2>/dev/null || build "base commit is not in this checkout"

scratch=$(mktemp -d)
trap 'rm -rf "$scratch"' EXIT

sed -n '/^  pull_request:/,/^permissions:/p' .github/workflows/self-build.yml \
  | sed -n 's/^      - //p' > "$scratch/filter"
[ -s "$scratch/filter" ] || build "no paths in the filter"
while IFS= read -r pattern; do
  [[ $pattern =~ ^[A-Za-z0-9._/*-]+$ ]] || build "unusual filter entry: $pattern"
done < "$scratch/filter"

in_filter() {
  local pattern
  while IFS= read -r pattern; do
    # shellcheck disable=SC2053 # the filter entries are globs on purpose
    [[ $1 == $pattern ]] && return 0
  done < "$scratch/filter"
  return 1
}

git diff -z --name-only --no-renames "$base" HEAD > "$scratch/changed"
tools_changed=false
while IFS= read -r -d '' file; do
  if [ "$file" = quality/tools.toml ]; then
    tools_changed=true
  elif [ "$file" = editor/package.json ] || in_filter "$file"; then
    build "$file changed"
  fi
done < "$scratch/changed"
[ "$tools_changed" = true ] || build "quality/tools.toml did not change"

git show "$base:quality/tools.toml" > "$scratch/base.toml" 2>/dev/null \
  || build "the base has no quality/tools.toml"

# The versions packaging/appimage/Containerfile reads, extracted with the same grep and sed.
recipe() {
  local tool version
  for tool in tauri-cli trunk wasm-bindgen-cli cargo-auditable; do
    version=$(grep -A1 "^name = \"$tool\"\$" "$1" | sed -n 's/^version = "\(.*\)"$/\1/p' || true)
    [ -n "$version" ] && [[ $version != *$'\n'* ]] || return 1
    echo "$tool $version"
  done
}
recipe_base=$(recipe "$scratch/base.toml") || build "the recipe cannot read the base versions"
recipe_head=$(recipe quality/tools.toml) || build "the recipe cannot read the new versions"
[ "$recipe_base" = "$recipe_head" ] || build "a version the recipe uses changed"

verdict=$(python3 - "$scratch/base.toml" quality/tools.toml <<'PY'
import sys
import tomllib

# The four tools that packaging/appimage/Containerfile installs.
FOUR = {"tauri-cli", "trunk", "wasm-bindgen-cli", "cargo-auditable"}


def load(path):
    with open(path, "rb") as handle:
        return tomllib.load(handle)


def build_needed(base, head):
    base_tools, head_tools = base.get("tool"), head.get("tool")
    if not isinstance(base_tools, list) or not isinstance(head_tools, list):
        return True
    if len(base_tools) != len(head_tools) or set(base) != set(head):
        return True
    if any(base[key] != head[key] for key in base if key != "tool"):
        return True
    for old, new in zip(base_tools, head_tools):
        if old == new:
            continue
        if not isinstance(old, dict) or not isinstance(new, dict):
            return True
        name = old.get("name")
        if not isinstance(name, str) or name != new.get("name") or name in FOUR:
            return True
        differing = {key for key in old.keys() | new.keys() if old.get(key) != new.get(key)}
        if differing != {"version"}:
            return True
    return False


try:
    base, head = load(sys.argv[1]), load(sys.argv[2])
except (OSError, tomllib.TOMLDecodeError) as error:
    print(f"tools.toml cannot be read: {error}", file=sys.stderr)
    print("true")
    sys.exit(0)
print("true" if build_needed(base, head) else "false")
PY
)
[ "$verdict" = false ] || build "quality/tools.toml changed beyond other tools' versions"
echo false
