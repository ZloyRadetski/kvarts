# The Arch packages of Kvarts, in one place: sourced by install.sh and by the PKGBUILD. All are in the official repositories.
# shellcheck disable=SC2034

# the session itself
needed=(
  kwin kscreenlocker kirigami xorg-xwayland                       # the compositor and what its parts draw with
  quickshell qt6-base qt6-declarative qt6-svg qt6-wayland qt6ct   # the shell and the look of Qt programs
  kconfig kservice kglobalaccel kwindowsystem kdecoration         # read by scripts and by our KWin plugins
  polkit pam dconf glib2 libnotify
  pacman-contrib                                                  # checkupdates: what can be updated
  xdg-desktop-portal xdg-desktop-portal-gtk xdg-user-dirs xdg-utils desktop-file-utils gtk-update-icon-cache
  gtk3 gtk4 fontconfig wl-clipboard
  noto-fonts-emoji noto-fonts-cjk                                 # emoji and CJK glyphs
  kwallet-pam                                                     # unlock KWallet automatically at login
  pipewire pipewire-audio pipewire-pulse wireplumber              # sound
  gstreamer gst-plugin-pipewire gst-plugins-base gst-plugins-good gst-plugins-bad gst-plugins-ugly
  gst-libav gst-plugin-va                                         # screen recording
  networkmanager bluez upower                                     # network, Bluetooth, battery
  greetd plymouth librsvg                                         # Kvarts login screen and boot splash
  ffmpeg libarchive 7zip unzip curl openssh tar zstd git python python-pillow pciutils
)

# basic everyday apps offered on a clean install when the category has none yet (skip with install.sh --minimal)
basic_apps=(
  'alacritty:terminal:alacritty kitty foot ghostty wezterm konsole gnome-terminal xfce4-terminal'
  'firefox:browser:firefox chromium google-chrome brave vivaldi zen-browser librewolf'
  'kate:text editor:kate kwrite gedit gnome-text-editor mousepad featherpad leafpad pluma'
  'gwenview:image viewer:gwenview loupe eog feh imv sxiv nsxiv viewnior ristretto'
  'mpv:video player:mpv vlc celluloid haruna totem smplayer'
  'okular:PDF viewer:okular evince papers zathura mupdf qpdfview'
)

# to build it; KWin loads our plugins only if they were built against the same KWin, so the compiler stays installed
build=(rust clang gcc pkgconf libpipewire libxcb libdrm libepoxy mesa wayland vulkan-headers)

# wants: what an installed Kvarts needs, one name in a line (kvarts-update looks for it); Rust is only for building it
wants() { printf '%s\n' "${needed[@]}" "${build[@]}" | grep -vx -e rust -e clang; }

# more functions, by choice: "package: what it adds"
optional=(
  'zbar: reads QR codes in screenshots'
  'tesseract: reads text in screenshots'
  'tesseract-data-eng: English for tesseract'
  'tesseract-data-rus: Russian for tesseract'
  'libavif: converts pictures to AVIF'
  'libheif: reads HEIC pictures'
  'poppler: converts PDF'
  'pandoc-cli: converts documents'
  'libreoffice-fresh: converts office documents'
  'ffmpegthumbnailer: faster previews of videos'
  'ddcutil: brightness of external monitors'
  'power-profiles-daemon: power profiles'
  'fastfetch: system information with the Kvarts mark'
)
