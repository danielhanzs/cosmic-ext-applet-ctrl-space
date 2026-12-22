%define app_id io.github.danielhanzs.CosmicExtAppletCtrlSpace
%define bin_name cosmic-ext-applet-ctrl-space

Name:           ctrl-space
Version:        2.5.0
Release:        1%{?dist}
Summary:        Control center for COSMIC and standalone Wayland desktops
License:        GPL-3.0-only
URL:            https://ctrlspace.dhanzs.dev/
Source0:        https://github.com/danielhanzs/cosmic-ext-applet-ctrl-space/archive/refs/tags/v%{version}.tar.gz

BuildRequires:  cargo
BuildRequires:  rust >= 1.93
BuildRequires:  pkgconfig(xkbcommon)
BuildRequires:  pkgconfig(wayland-client)

%description
Ctrl Space provides quick toggles, sliders, calendar, weather, notifications,
media controls, clipboard history and desktop widgets as a COSMIC panel applet
or standalone on any Wayland compositor supporting zwlr_layer_shell_v1.

%prep
%autosetup -n cosmic-ext-applet-ctrl-space-%{version}

%build
cargo build --release --locked

%install
install -Dm0755 target/release/%{bin_name} %{buildroot}%{_bindir}/%{bin_name}
ln -s %{bin_name} %{buildroot}%{_bindir}/ctrl-space
mkdir -p %{buildroot}%{_datadir}/applications
sed "s|@bindir@|%{_bindir}|" data/%{app_id}.desktop.in > %{buildroot}%{_datadir}/applications/%{app_id}.desktop
for icon in data/icons/scalable/apps/*.svg; do
    install -Dm0644 "$icon" %{buildroot}%{_datadir}/icons/hicolor/scalable/apps/$(basename "$icon")
done
install -Dm0644 data/%{app_id}.metainfo.xml %{buildroot}%{_datadir}/metainfo/%{app_id}.metainfo.xml
install -Dm0644 data/io.github.danielhanzs.CtrlSpace.Standalone.desktop \
    %{buildroot}%{_sysconfdir}/xdg/autostart/io.github.danielhanzs.CtrlSpace.Standalone.desktop

%files
%license LICENSE
%{_bindir}/%{bin_name}
%{_bindir}/ctrl-space
%{_datadir}/applications/%{app_id}.desktop
%{_datadir}/icons/hicolor/scalable/apps/*.svg
%{_datadir}/metainfo/%{app_id}.metainfo.xml
%config(noreplace) %{_sysconfdir}/xdg/autostart/io.github.danielhanzs.CtrlSpace.Standalone.desktop
