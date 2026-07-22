#!/usr/bin/env bash
# Renders technical-guide.pdf from technical-guide.tex.
#
# Two pdflatex passes: the first writes the .toc file, the second reads it
# back to render a correct table of contents.

set -uo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")"

TL_BIN=$(find /usr/local/texlive -maxdepth 3 -type d -path '*/bin/*' 2>/dev/null | sort -rV | head -1 || true)
if [ -n "$TL_BIN" ] && [ -x "$TL_BIN/pdflatex" ]; then
  export PATH="$TL_BIN:$PATH"
fi

if ! command -v pdflatex >/dev/null 2>&1; then
  echo "error: pdflatex not found. Install texlive (e.g. 'sudo pacman -S --needed texlive-bin texlive-binextra texlive-mathscience')." >&2
  exit 1
fi

for pass in 1 2; do
  echo "==> pdflatex (pass $pass)"
  if ! pdflatex -interaction=nonstopmode -halt-on-error technical-guide.tex > "pass$pass.log" 2>&1; then
    echo "error: pdflatex failed during pass $pass. Tail of log:" >&2
    tail -n 40 "pass$pass.log" >&2
    exit 1
  fi
done
rm -f pass1.log pass2.log

pages=$(pdfinfo technical-guide.pdf 2>/dev/null | awk '/^Pages:/{print $2}' || true)
echo
echo "Done. technical-guide.pdf${pages:+ ($pages pages)} is up to date."
