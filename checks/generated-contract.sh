# A committed contract is exactly the Rust emitted by the pinned Logos Zero.
set -eu

# The generator reads its input limits from <XDG_CONFIG_HOME>/nexus/logos-zero.datom.
export XDG_CONFIG_HOME="$configuration"

temporary="$(mktemp -d)"
cleanup() {
  rm -rf "$temporary"
}
trap cleanup EXIT

name="$(basename "$declaration" .logos)"
status=0
reply="$("$generator/bin/logos-zero" "Generate.{ [ $declaration ] $temporary }" 2>&1)" || status=$?
case "$status:$reply" in
  0:Generated.*) ;;
  *) echo "$declaration (exit $status): $reply" >&2; exit 1 ;;
esac
cmp "$temporary/$name.rs" "$committed"
touch "$out"
