# Shared by package.sh and ios.sh. Keep the last working app until the new one has been signed.

# With errexit, zsh can skip EXIT on failure inside a function. Callers also trap ZERR.
work=
cleanup_bundle() {
  if [[ -n "$work" && ! -e "$work/previous" ]]; then
    rm -rf "$work"
  fi
}

stage_app() {
  local binary
  output=$1
  shift
  binary=$(python3 tools/build.py "$@") || return 1
  mkdir -p "$output"
  work=$(mktemp -d "$output/.build.XXXXXXXX") || return 1
  app=$work/Diastole.app
  local resources=$app executable=$app/Diastole
  if (( $# == 0 )); then
    resources=$app/Contents/Resources
    executable=$app/Contents/MacOS/Diastole
  fi
  mkdir -p "${executable:h}" "$resources/assets"
  cp -f "$binary" "$executable"
  # Levels are compiled into the binary. Copy only the four runtime asset directories.
  rsync -a --exclude .DS_Store assets/audio assets/models assets/pictures assets/textures "$resources/assets/"
  cp -f LICENSE.md "$resources/"
  python3 tools/licences.py "$resources/Third-party licences.txt" "$@"
  [[ -s "$resources/Third-party licences.txt" ]] || { echo "Missing third-party licences" >&2; return 1 }
}

# The staging directory and the destination share a filesystem. If restoring fails, leave the old copy for recovery.
install_bundle() {
  local source=$1 destination=$output/${1:t}
  [[ ! -L "$destination" ]] || { echo "Refusing to replace a link at $destination" >&2; return 1 }
  if [[ -e "$destination" ]]; then
    mv -f "$destination" "$work/previous"
  fi
  if ! mv -f "$source" "$destination"; then
    [[ ! -e "$work/previous" ]] || mv -f "$work/previous" "$destination"
    return 1
  fi
  rm -rf "$work/previous"
}
