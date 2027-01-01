# Built by image/mac/Containerfile, which puts the files in /tree and /out.
# The programs below are the ones of image/Containerfile. Left out: Wine and the virtual
# machines, which are for x86 only, and memory compression, which Fedora Asahi Remix sets
# up itself together with a swap file.
%global debug_package %{nil}
# The programs are stripped already, and the tools of an x86 computer cannot read them.
%global __os_install_post %{nil}
# The default level takes minutes and saves little.
%global _binary_payload w10T0.zstdio

Name:           veyl
Version:        %{veyl_version}
Release:        1%{?dist}
Summary:        The Veyl desktop
License:        LicenseRef-Veyl
ExclusiveArch:  aarch64

Requires: niri quickshell greetd tuigreet xwayland-satellite
Requires: qt6-qtwayland qt6-qtsvg qt6-qtmultimedia swaybg mesa-dri-drivers mesa-vulkan-drivers
Requires: rsms-inter-fonts google-noto-sans-fonts google-noto-color-emoji-fonts
Requires: jetbrains-mono-fonts adwaita-icon-theme
Requires: pipewire pipewire-pulseaudio pipewire-alsa wireplumber rtkit
Requires: NetworkManager-wifi wpa_supplicant bluez upower power-profiles-daemon
Requires: brightnessctl playerctl gammastep libnotify libsecret
Requires: mate-polkit gnome-keyring gnome-keyring-pam
Requires: xdg-desktop-portal-gnome xdg-desktop-portal-gtk xdg-user-dirs xdg-utils xdg-terminal-exec
Requires: flatpak bubblewrap git-core
Requires: firefox firefox-langpacks nautilus gvfs ptyxis xdg-terminal-exec gnome-text-editor nodejs-npm uv steam-devices
Requires: glibc-langpack-en glibc-langpack-ru python3

%description
The Veyl desktop for Macs with an Apple processor, on top of Fedora Asahi Remix.

%install
cp -a /tree/. %{buildroot}/
rm -r %{buildroot}/usr/lib/bootc %{buildroot}/usr/lib/systemd/zram-generator.conf
rm %{buildroot}%{_libexecdir}/veyl/memory-compression
rm %{buildroot}%{_datadir}/polkit-1/actions/org.veyl.memory-compression.policy
install -D -m 0755 -t %{buildroot}%{_bindir} /out/veyld /out/veylctl /out/veyl-mouse
ln -s ../lib/codex/bin/codex %{buildroot}%{_bindir}/codex
chmod -R u=rwX,go=rX %{buildroot}
find %{buildroot}%{_prefix}/lib/systemd %{buildroot}%{_udevrulesdir} -type f -exec chmod 0644 {} +
chmod 0755 %{buildroot}%{_libexecdir}/veyl/*
wants=%{buildroot}%{_userunitdir}/graphical-session.target.wants
install -d "$wants"
for unit in veyld veyl-shell veyl-first-picture veyl-polkit-agent veyl-flathub veyl-mouse; do
    ln -s "../$unit.service" "$wants/$unit.service"
done

# The system is a changed Fedora Asahi Remix and must not carry its name. The package
# that owns the file puts the name back with each update, so this runs after it, too.
%triggerin -- fedora-asahi-remix-release-identity-basic
sed -i -e 's/^NAME=.*/NAME="Veyl OS"/' \
    -e 's/^PRETTY_NAME=.*/PRETTY_NAME="Veyl OS for Mac"/' \
    -e 's/^DEFAULT_HOSTNAME=.*/DEFAULT_HOSTNAME="veyl"/' \
    -e '/^VARIANT/d' -e '/^IMAGE_VERSION/d' -e '/_URL=/d' /usr/lib/os-release
printf '%%s\n' 'VARIANT="Veyl OS"' 'VARIANT_ID=veyl' 'IMAGE_VERSION=%{version}' >> /usr/lib/os-release

%files
%{_bindir}/veyld
%{_bindir}/veylctl
%{_bindir}/veyl-mouse
%{_bindir}/codex
%{_prefix}/lib/codex/
%{_libexecdir}/veyl/
%{_datadir}/veyl/
%{_datadir}/applications/veyl-open-windows.desktop
%{_datadir}/glib-2.0/schemas/90_veyl.gschema.override
%{_datadir}/glib-2.0/schemas/zz_veyl-ptyxis.gschema.override
%{_datadir}/polkit-1/actions/org.veyl.system-image.policy
%{_datadir}/wayland-sessions/veyl.desktop
%{_tmpfilesdir}/veyl.conf
%{_datadir}/user-tmpfiles.d/veyl-ptyxis.conf
%{_userunitdir}/*
%{_udevrulesdir}/70-veyl-mouse.rules
%{_unitdir}/veyl-first-user*
%{_unitdir}/greetd.service.d/
