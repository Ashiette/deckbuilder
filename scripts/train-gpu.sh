#!/usr/bin/env bash
# Trains the card scanner's networks on the NVIDIA graphics card (docs/SCANNING.md, "Training").
#     scripts/train-gpu.sh check                      # is the graphics card seen?
#     scripts/train-gpu.sh find.py train tables look/f3.pt 60 look/f2.pt
# Claude Code's sandbox cannot show a graphics card, so this script is allowed to run outside of it
# (.claude/settings.local.json) and closes its own box around the training instead. In the box: the card,
# the training programs (read only) and src-tauri/target/scan. Not in it: the network, the home folder,
# the rest of the project, .env.
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd -P)"
WORK="$ROOT/src-tauri/target/scan"
PYTHON="$WORK/venv-gpu/bin/python"
[ -x "$PYTHON" ] || { echo "No $PYTHON: see docs/SCANNING.md, Training."; exit 1; }

# Wakes the card and makes its /dev files (needs rights the box does not have).
nvidia-modprobe -c 0 -u || true
shopt -s nullglob
CARD=()
for f in /dev/nvidia[0-9]* /dev/nvidiactl /dev/nvidia-uvm /dev/nvidia-uvm-tools /dev/nvidia-modeset; do
  [ -e "$f" ] && CARD+=(--dev-bind "$f" "$f")
done
[ ${#CARD[@]} -gt 0 ] || { echo "No NVIDIA card in /dev: is the driver loaded (nvidia-smi)?"; exit 1; }

if [ "${1:-check}" = check ]; then
  set -- -c 'import torch; ok = torch.cuda.is_available(); print("PyTorch", torch.__version__, "card:", torch.cuda.get_device_name(0) if ok else "NOT SEEN"); ok and print("works:", (torch.ones(1000, 1000, device="cuda") @ torch.ones(1000, 1000, device="cuda")).sum().item() == 1e9)'
else
  case "$1" in
    find.py | fit.py | cover.py) set -- "$ROOT/scan-core/train/$1" "${@:2}" ;;
    *) echo "One of: check, find.py, fit.py, cover.py"; exit 1 ;;
  esac
fi

exec bwrap --unshare-all --die-with-parent --new-session --clearenv \
  --setenv PATH /usr/bin --setenv HOME /tmp --setenv PYTHONUNBUFFERED 1 --setenv PYTHONDONTWRITEBYTECODE 1 \
  ${TOP:+--setenv TOP "$TOP"} ${SHARDS:+--setenv SHARDS "$SHARDS"} \
  --ro-bind /usr /usr --symlink usr/lib /lib --symlink usr/lib /lib64 --symlink usr/bin /bin \
  --ro-bind /etc/ld.so.cache /etc/ld.so.cache --ro-bind /sys /sys \
  --proc /proc --dev /dev "${CARD[@]}" --tmpfs /tmp \
  --ro-bind "$ROOT/scan-core/train" "$ROOT/scan-core/train" \
  --ro-bind "$ROOT/scan-core/data" "$ROOT/scan-core/data" \
  --bind "$WORK" "$WORK" --chdir "$WORK" \
  "$PYTHON" "$@"
