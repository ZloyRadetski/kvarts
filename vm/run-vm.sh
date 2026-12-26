#!/bin/bash
# Kvarts test VM (Arch + Plasma guest). Usage: run-vm.sh [--seed]   (--seed: first boot with cloud-init)
# Workflow: run-vm.sh starts the VM; deploy.sh builds and makes it run the current working tree
# (rsync + binaries + user-level session/install.sh + service restart); ssh.sh [command] logs in.
set -eu
D=~/vm; BASE=$D/arch-dl/Arch-Linux-x86_64-cloudimg.qcow2; DISK=$D/kvarts-vm.qcow2
[ -f $DISK ] || { qemu-img create -q -f qcow2 -F qcow2 -b $BASE $DISK 30G; }
EXTRA=()
if [ "${1:-}" = --seed ]; then
  (cd "$(dirname "$0")/seed" && python3 -m http.server 8000 --bind 127.0.0.1 >/dev/null 2>&1 & echo $! > $D/seed.pid)
  EXTRA+=(-smbios "type=1,serial=ds=nocloud;s=http://10.0.2.2:8000/")
fi
# VM_HEADS=2: two monitors (multi-screen testing)
H=${VM_HEADS:-1}
GPU=(-device virtio-vga,max_outputs=$H -display gtk)
[ -n "${VM_GL:-}" ] && GPU=(-device virtio-vga-gl,max_outputs=$H -display gtk,gl=on)
exec qemu-system-x86_64 -enable-kvm -cpu host -smp 6 -m 8G -name kvarts-vm \
  -drive if=pflash,format=raw,readonly=on,file=/usr/share/edk2/x64/OVMF_CODE.4m.fd \
  -drive if=pflash,format=raw,file=$D/OVMF_VARS.fd \
  -drive file=$DISK,if=virtio,discard=unmap \
  -nic user,model=virtio-net-pci,hostfwd=tcp:127.0.0.1:2222-:22 \
  "${GPU[@]}" -device qemu-xhci -device usb-tablet -device usb-kbd \
  -device intel-hda -device hda-duplex \
  -qmp unix:$D/qmp.sock,server=on,wait=off "${EXTRA[@]}"
