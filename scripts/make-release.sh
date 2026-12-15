#!/bin/sh
# Builds the phone release tarball: BinCtrl-Linux-<version>-aarch64-alpine.tar.gz
# (binctrl, icon, desktop entry, install.sh).
set -eu
cd "$(dirname "$0")/.."
V=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
sh scripts/build-phone.sh --release
R=target/release-pkg/BinCtrl-Linux-$V-aarch64-alpine
rm -rf "$R"; mkdir -p "$R"
cp target/aarch64-unknown-linux-musl/release/binctrl "$R/"
cp data/com.vknxworks.BinCtrl.desktop data/com.vknxworks.BinCtrl.metainfo.xml data/icons/com.vknxworks.BinCtrl.png LICENSE "$R/"
cat > "$R/install.sh" <<'INST'
#!/bin/sh
# Installs BinCtrl for the current user (no root). Run on the phone:  sh install.sh
# Needs: gtk4.0 libadwaita gnome-keyring (all on a Phosh phone already)
#   sudo apk add gtk4.0 libadwaita gnome-keyring
# A running BinCtrl keeps the old version until it's closed. Reminders (NtfyCtrl or the systemd
# timer) use the new binary from their next run.
#   sh install.sh --uninstall   removes BinCtrl, its reminder timer and its NtfyCtrl registration
#                               (your addresses in ~/.config/binctrl stay; delete that folder too
#                               to forget them)
set -eu
cd "$(dirname "$0")"
if [ "${1:-}" = "--uninstall" ]; then
  systemctl --user disable --now binctrl-reminders.timer 2>/dev/null || true
  rm -f ~/.config/systemd/user/binctrl-reminders.timer ~/.config/systemd/user/binctrl-reminders.service
  systemctl --user daemon-reload 2>/dev/null || true
  rm -f ~/.config/ntfyctrl/apps.d/com.vknxworks.BinCtrl.json
  rm -f ~/.local/bin/binctrl ~/.local/share/applications/com.vknxworks.BinCtrl.desktop ~/.local/share/icons/hicolor/256x256/apps/com.vknxworks.BinCtrl.png
  rm -rf ~/.cache/binctrl
  update-desktop-database -q ~/.local/share/applications 2>/dev/null || true
  echo "BinCtrl removed."
  exit 0
fi
mkdir -p ~/.local/bin ~/.local/share/applications ~/.local/share/icons/hicolor/256x256/apps
install -m 755 binctrl ~/.local/bin/
sed "s#^Exec=binctrl#Exec=$HOME/.local/bin/binctrl#" com.vknxworks.BinCtrl.desktop > ~/.local/share/applications/com.vknxworks.BinCtrl.desktop
install -m 644 com.vknxworks.BinCtrl.png ~/.local/share/icons/hicolor/256x256/apps/
gtk4-update-icon-cache -q -t -f ~/.local/share/icons/hicolor 2>/dev/null || true
update-desktop-database -q ~/.local/share/applications 2>/dev/null || true
echo "BinCtrl installed. Open it from the app grid."
INST

chmod +x "$R/install.sh"
tar -czf "$R.tar.gz" -C target/release-pkg "$(basename "$R")"
sha256sum "$R.tar.gz" | sed 's# .*/#  #' > "$R.tar.gz.sha256"
echo "$R.tar.gz"
