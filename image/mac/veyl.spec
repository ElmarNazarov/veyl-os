# Built by image/mac/Containerfile, which puts the files in /tree and /out.
# The programs below are the ones of image/Containerfile, without Wine.
%global debug_package %{nil}

Name:           veyl
Version:        %{veyl_version}
Release:        1%{?dist}
Summary:        The Veyl desktop
License:        LicenseRef-Veyl
ExclusiveArch:  aarch64

Requires: niri quickshell greetd tuigreet xwayland-satellite
Requires: qt6-qtwayland qt6-qtsvg mesa-dri-drivers mesa-vulkan-drivers
Requires: rsms-inter-fonts google-noto-sans-fonts google-noto-color-emoji-fonts
Requires: jetbrains-mono-fonts adwaita-icon-theme
Requires: pipewire pipewire-pulseaudio pipewire-alsa wireplumber rtkit
Requires: NetworkManager-wifi wpa_supplicant bluez upower power-profiles-daemon
Requires: brightnessctl playerctl mate-polkit gnome-keyring gnome-keyring-pam
Requires: xdg-desktop-portal-gnome xdg-desktop-portal-gtk xdg-user-dirs xdg-utils
Requires: flatpak bubblewrap git-core
Requires: firefox nautilus gvfs foot libnotify

%description
The Veyl desktop for Macs with an Apple processor, on top of Fedora Asahi Remix.

%install
cp -a /tree/. %{buildroot}/
rm -r %{buildroot}/usr/lib/bootc
install -D -m 0755 -t %{buildroot}%{_bindir} /out/veyld /out/veylctl
chmod -R u=rwX,go=rX %{buildroot}
chmod 0755 %{buildroot}%{_libexecdir}/veyl/*
wants=%{buildroot}%{_userunitdir}/graphical-session.target.wants
install -d "$wants"
for unit in veyld veyl-shell veyl-polkit-agent veyl-flathub; do
    ln -s "../$unit.service" "$wants/$unit.service"
done

# The system is a changed Fedora Asahi Remix and must not carry its name. The package
# that owns the file puts the name back with each update, so this runs after it, too.
%triggerin -- fedora-asahi-remix-release-identity-basic
sed -i -e 's/^NAME=.*/NAME="Veyl OS"/' \
    -e 's/^PRETTY_NAME=.*/PRETTY_NAME="Veyl OS for Mac"/' \
    -e '/^VARIANT/d' -e '/^IMAGE_VERSION/d' -e '/_URL=/d' /usr/lib/os-release
printf '%%s\n' 'VARIANT="Veyl OS"' 'VARIANT_ID=veyl' 'IMAGE_VERSION=%{version}' >> /usr/lib/os-release

%files
%{_bindir}/veyld
%{_bindir}/veylctl
%{_libexecdir}/veyl/
%{_datadir}/veyl/
%{_datadir}/applications/veyl-open-windows.desktop
%{_datadir}/polkit-1/actions/org.veyl.system-image.policy
%{_datadir}/wayland-sessions/veyl.desktop
%{_tmpfilesdir}/veyl.conf
%{_userunitdir}/*
%{_unitdir}/greetd.service.d/
