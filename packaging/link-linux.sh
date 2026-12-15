#!/usr/bin/env bash
# Target an older glibc at the final link while using the host's unwind library.
set -euo pipefail
args=()
for arg; do
    case "$arg" in
        -lgcc_s|-lgcc|-Wl,-Bdynamic|-Wl,-Bstatic|-fuse-ld=*|-B*/gcc-ld) continue ;;
        *) args+=("$arg") ;;
    esac
done
exec python3 -m ziglang cc -target x86_64-linux-gnu.2.31 "${args[@]}" /lib/x86_64-linux-gnu/libgcc_s.so.1
