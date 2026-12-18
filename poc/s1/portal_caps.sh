#!/usr/bin/env bash
# S-1/S-4 (sebagian): baca kapabilitas portal via D-Bus. HANYA BACA; tidak membuat sesi ScreenCast, tidak memicu dialog, tidak menangkap layar.
P=(--user get-property org.freedesktop.portal.Desktop /org/freedesktop/portal/desktop)
echo "# portal_caps $(date -Is)"; . /etc/os-release; echo "os=$PRETTY_NAME session=$XDG_SESSION_TYPE desktop=$XDG_CURRENT_DESKTOP"
echo "gnome-shell=$(gnome-shell --version 2>&1)"; echo "pipewire=$(pipewire --version 2>&1 | tail -1)"
dpkg -l xdg-desktop-portal xdg-desktop-portal-gnome 2>/dev/null | awk 'NR>5{print "pkg",$2,$3}'
for i in ScreenCast Screenshot GlobalShortcuts Camera RemoteDesktop Notification Settings Background; do
  echo "portal.$i.version: $(busctl "${P[@]}" org.freedesktop.portal.$i version 2>&1 | head -1)"; done
echo "ScreenCast.AvailableSourceTypes: $(busctl "${P[@]}" org.freedesktop.portal.ScreenCast AvailableSourceTypes 2>&1)  (bitmask: 1=monitor 2=window 4=virtual)"
echo "ScreenCast.AvailableCursorModes: $(busctl "${P[@]}" org.freedesktop.portal.ScreenCast AvailableCursorModes 2>&1)  (bitmask: 1=hidden 2=embedded 4=metadata)"
echo "impl portals aktif:"; busctl --user list 2>/dev/null | awk '/org.freedesktop.impl.portal/{print "  "$1}'
echo "portal config:"; ls /usr/share/xdg-desktop-portal/ 2>/dev/null | sed 's/^/  /'
