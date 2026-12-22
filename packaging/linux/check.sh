#!/usr/bin/env bash
# Says whether the built app needs anything from the computer besides what every desktop has: check.sh <folder with the
# app>. Each library the program and its libraries load must be beside them or in the list below. (The web view's own
# library is left out: it opens the system's WebKitGTK, which the .deb and .rpm ask for.)
set -euo pipefail
dir=$(cd "$1" && pwd)
# The C library, the sound and device libraries, and what draws windows.
base='^(linux-vdso|ld-linux.*|libc|libm|libdl|librt|libpthread|libgcc_s|libasound|libudev|libX.*|libxcb.*|libxkbcommon.*|libwayland-.*|libEGL|libGL.*|libvulkan|libcap)\.so'
bad=0
for file in "$dir/witty-client" "$dir"/lib*.so*; do
	case $file in */libwitty_webview_gtk.so) continue ;; esac
	while read -r name _ path _; do
		case $path in "$dir"/*) continue ;; esac
		name=${name##*/}
		[[ $name =~ $base ]] && continue
		echo "$(basename "$file") needs $name ${path:-} from the computer"
		bad=1
	done < <(env -u LD_LIBRARY_PATH ldd "$file")
done
echo "newest C library version asked for: $(cat <(objdump -T "$dir"/witty-client "$dir"/lib*.so* 2>/dev/null) | grep -o 'GLIBC_[0-9.]*' | sort -uV | tail -n 1)"
[ $bad = 0 ] && echo "check: it needs only what every desktop has"
exit $bad
