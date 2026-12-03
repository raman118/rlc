Name: rlc
Version: @VERSION@
Release: 1
Summary: Rust desktop media player
License: LGPL-2.1-or-later
URL: https://github.com/raman118/rlc
Source0: payload.tar.gz
BuildArch: x86_64
# RPM 6 defaults to a format older distro tools cannot read.
%global _rpmformat 4
AutoReqProv: no
Requires: glibc >= @GLIBC@
Requires: libstdc++ >= @GCC@
Requires: libgcc
Requires: alsa-lib
Requires: libX11
Requires: libX11-xcb
Requires: libxcb
Requires: libXcursor
Requires: libXi
Requires: wayland-libs
Requires: libxkbcommon
Requires: libxkbcommon-x11
Requires: mesa-libEGL
Requires: vulkan-loader
Requires: fontconfig
Requires: dejavu-sans-fonts
Requires: desktop-file-utils
Requires: hicolor-icon-theme
Requires: bubblewrap
%global debug_package %{nil}
%global __os_install_post %{nil}
%description
An original Rust desktop player for local audio, video and text subtitles.
%prep
%build
%install
mkdir -p %{buildroot}
tar -xzf %{SOURCE0} -C %{buildroot}
%files
/usr/bin/rlc
/usr/lib/rlc
/usr/share/applications/io.github.raman118.rlc.desktop
/usr/share/icons/hicolor/*/apps/io.github.raman118.rlc.*
/usr/share/metainfo/io.github.raman118.rlc.metainfo.xml
/usr/share/doc/rlc
%license /usr/share/licenses/rlc/LICENSE
