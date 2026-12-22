#!/bin/sh
# Starts WittyMediaClient, or removes it: wittymediaclient [--uninstall] [link or file]
if [ "${1:-}" = --uninstall ]; then
	kept=${XDG_DATA_HOME:-$HOME/.local/share}/WittyMediaClient
	echo "This removes WittyMediaClient from this computer."
	if [ "$(id -u)" = 0 ]; then
		pkg delete wittymediaclient || exit 1
	elif command -v doas >/dev/null 2>&1; then
		doas pkg delete wittymediaclient || exit 1
	else
		sudo pkg delete wittymediaclient || exit 1
	fi
	if [ -d "$kept" ]; then
		printf 'Remove your settings, sign-ins and downloads too (%s)? Type yes to: ' "$kept"
		read -r answer
		if [ "$answer" = yes ]; then rm -rf -- "$kept" && echo "Removed."; else echo "They are still there."; fi
	fi
	exit 0
fi
exec /usr/local/lib/wittymediaclient/witty-client "$@"
