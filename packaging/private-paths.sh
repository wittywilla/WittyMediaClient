# Keeps the building computer's folders, and the user name in them, out of what is shipped. Source it from the
# repository's root, before cargo: . packaging/private-paths.sh
# Then: no_private_paths <folder of finished files>, which stops the build when one of them still holds the home folder.
flags=${CARGO_ENCODED_RUSTFLAGS-}
[ -n "$flags" ] || for flag in ${RUSTFLAGS-}; do flags+=${flags:+$'\x1f'}$flag; done
maps=
# The later of two that match wins, so the home folder comes first.
for pair in "$HOME=/home" "${CARGO_HOME:-$HOME/.cargo}=/cargo" "$PWD=/build" "${CARGO_TARGET_DIR:-$PWD/target}=/target"; do
	flags+=${flags:+$'\x1f'}--remap-path-prefix=$pair
	maps+=" -ffile-prefix-map=$pair"
done
export CARGO_ENCODED_RUSTFLAGS=$flags CFLAGS="${CFLAGS-}$maps" CXXFLAGS="${CXXFLAGS-}$maps"
unset flags maps pair flag

no_private_paths() {
	local user found
	local -a needles=(-e "$HOME")
	user=$(id -un)
	# A short or a build machine's name says nothing about a person, and is found in ordinary words.
	case $user in root | runner) ;; *) [ ${#user} -lt 5 ] || needles+=(-e "$user") ;; esac
	found=$(LC_ALL=C grep -rliaF "${needles[@]}" "$1" || true)
	[ -z "$found" ] || { printf 'These hold this computer'\''s home folder or user name; nothing is packed:\n%s\n' "$found" >&2; return 1; }
}
