#!/bin/sh
# Draws the public site: scripts/site.sh OUT. The same for the preview workflow and for a look
# on this computer. AGORA names the program, AGORA_CONFIG the repositories, each marked public.
# Reading what the checks said needs `gh` with a login or GH_TOKEN; without one the page says so.
set -eu
here=$(cd "$(dirname "$0")/.." && pwd)
out=$1
agora=${AGORA:-agora}
mkdir -p "$out"
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
python3 "$here/drawings/build.py" "$work"
"$agora" draw --public --overview -o "$work/overview.html"
"$agora" draw --public -o "$work/stack.html"
"$agora" draw --public --cube -o "$work/cube.html"
"$agora" draw --public --slides --stills "$work/stills" -o "$work/slides.html"
"$agora" draw --tabs -o "$work/index.html"
note='<p class="note">WORK IN PROGRESS · architecture preview</p>'
for f in index overview stack cube june mcp slides; do
  body='<body>'
  case $f in overview|stack) body="<body>$note";; esac
  sed -e 's|<head>|<head><meta name="robots" content="noindex">|' \
      -e "s|<body>|$body|" "$work/$f.html" > "$out/$f.html"
done
