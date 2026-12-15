#!/bin/sh
# Fixture stub of the kit builder: needs no docker, no sudo. Writes only VAM_ROOTFS_OUT and the
# manifest beside it, which names the sha256 of the --runtime it was given and, when set, of the
# reader files vam node init hands over (VAM_DOC_PATH, VAM_DOC_RENDER_PATH, VAM_PDFIUM_DIR).
set -eu
runtime=""
while [ "$#" -gt 0 ]; do
  case "$1" in
    --runtime) runtime="$2"; shift 2 ;;
    *) echo "unknown argument: $1" >&2; exit 2 ;;
  esac
done
[ -n "$runtime" ] && [ -n "${VAM_ROOTFS_OUT:-}" ] || { echo "needs --runtime and VAM_ROOTFS_OUT" >&2; exit 2; }
sha=$(sha256sum "$runtime" | cut -d' ' -f1)
of() { if [ -n "$1" ] && [ -f "$1" ]; then sha256sum "$1" | cut -d' ' -f1; else echo none; fi; }
doc=$(of "${VAM_DOC_PATH:-}")
render=$(of "${VAM_DOC_RENDER_PATH:-}")
pdfium=$(of "${VAM_PDFIUM_DIR:+$VAM_PDFIUM_DIR/libpdfium.so}")
printf 'fixture image for %s\n' "$sha" > "$VAM_ROOTFS_OUT"
img=$(sha256sum "$VAM_ROOTFS_OUT" | cut -d' ' -f1)
printf '{\n  "name": "vam/base:2",\n  "version": "fixture",\n  "digest": "sha256:%s",\n  "runtime_sha256": "%s",\n  "reader": { "vam_doc": "%s", "vam_doc_render": "%s", "libpdfium": "%s" },\n  "runtimes": { "python": "3.13.5", "bun": "1.2.0" }\n}\n' "$img" "$sha" "$doc" "$render" "$pdfium" > "$(dirname "$VAM_ROOTFS_OUT")/rootfs.base.json"
