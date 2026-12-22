#!/usr/bin/env bash
# VM test harness and local non-COSMIC smoke checks for standalone Ctrl Space.
set -euo pipefail
cd "$(dirname "$0")/.."

usage() {
    cat <<'EOF'
Usage:
  scripts/vm-test.sh smoke
      Runs local non-interactive checks for standalone mode and verifies
      unsupported environments (e.g. GNOME without layer-shell) exit cleanly
      with code 1 and an error message.

  scripts/vm-test.sh create <fedora-kde|arch|ubuntu> <iso-path>
      Creates a KVM/libvirt VM (4 vCPU, 4096 MiB RAM, 40 GiB disk,
      virtio-gpu with OpenGL/virgl) for interactive multi-DE testing.
EOF
}

cmd="${1:-smoke}"
case "$cmd" in
    smoke)
        bin="target/release/cosmic-ext-applet-ctrl-space"
        if [[ ! -x "$bin" ]]; then
            echo "Building release binary..."
            cargo build --release --locked
        fi
        echo "== Testing unsupported environment exit (GNOME, no layer-shell) =="
        set +e
        err="$(WAYLAND_DISPLAY=nonexistent XDG_CURRENT_DESKTOP=GNOME "$bin" --standalone 2>&1)"
        rc=$?
        set -e
        if [[ "$rc" -ne 1 ]]; then
            echo "FAIL: expected exit code 1 on GNOME without layer-shell, got $rc" >&2
            echo "$err" >&2
            exit 1
        fi
        if [[ -z "$err" ]]; then
            echo "FAIL: expected unsupported message on stderr" >&2
            exit 1
        fi
        echo "PASS (rc=1): $err"

        echo "== Testing platform unit tests =="
        cargo test platform:: -- --nocapture
        echo "== All local standalone smoke checks passed =="
        ;;

    create)
        profile="${2:-}"
        iso="${3:-}"
        if [[ -z "$profile" || -z "$iso" || ! -f "$iso" ]]; then
            usage >&2
            exit 1
        fi
        case "$profile" in
            fedora-kde) osinfo="fedora-unknown"; name="ctrl-space-fedora-kde" ;;
            arch)       osinfo="archlinux";      name="ctrl-space-arch" ;;
            ubuntu)     osinfo="ubuntu24.04";    name="ctrl-space-ubuntu2404" ;;
            *) echo "Unknown profile: $profile" >&2; usage >&2; exit 1 ;;
        esac
        virt-install \
            --name "$name" \
            --ram 4096 \
            --vcpus 4 \
            --disk size=40,format=qcow2 \
            --cdrom "$iso" \
            --os-variant "$osinfo" \
            --graphics spice,gl.enable=yes,listen=none \
            --video virtio,accel3d=yes \
            --network default \
            --noautoconsole
        if [[ "$profile" == "fedora-kde" ]]; then
            cat <<'EOF'

After installing Fedora KDE, you can add all other target compositors:
  sudo dnf install -y sway niri labwc wayfire river waybar mako wlr-randr grim slurp foot
  sudo dnf copr enable -y solopasha/hyprland && sudo dnf install -y hyprland
Then pick each session from the SDDM login menu and run:
  ctrl-space --standalone
EOF
        fi
        ;;

    *)
        usage >&2
        exit 1
        ;;
esac
