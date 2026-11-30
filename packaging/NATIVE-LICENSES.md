# Native library redistribution

RLC source is LGPL-2.1-or-later. The distribution builder rejects FFmpeg reporting
a GPL or nonfree configuration. Its pinned FFmpeg build disables GPL/nonfree/
version3/external autodetection and uses replaceable shared libraries. Direct
FFmpeg and libass source archives and configure logs accompany the package.

Native dependencies are platform-specific: FreeType (FreeType License option),
HarfBuzz (MIT), FriBidi (LGPL-2.1-or-later), libunibreak (zlib), Fontconfig (MIT,
Linux only), and their transitive dependencies. Inspect native-dependencies.json,
the build environment's package manifests and license texts before publication.
A filename/hash inventory is not a complete legal notice or corresponding-source
bundle. Supply exact transitive LGPL source versions and any required notices;
do not replace these with an unverified generic license statement.

System C runtimes, graphics drivers and OS frameworks are not bundled on Linux
or macOS. Windows system DLLs remain OS-provided. AppImage's runtime has its own
license/source requirements. Homebrew/MSYS2/OS package changes require a fresh
review. No native source is copied from VLC.
