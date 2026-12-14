# dmgbuild settings of Paxon's disk image (packaging/macos/build.sh runs dmgbuild with them):
# a Finder window with Paxon.app on the left, a link to /Applications on the right and an arrow
# between them on the background (dmg-background.py; dmgbuild adds dmg-background@2x.png for
# Retina displays). dmgbuild writes the window's .DS_Store itself, without Finder.
#
#   dmgbuild -s dmg-settings.py -D app=<Paxon.app> -D background=<dmg-background.png> \
#     -D icon=<paxon.icns> "<volume name>" <image.dmg>
#
# The numbers are the background's (dmg-background.py): window 660 x 380 points, the icons'
# centres at (170, 160) and (490, 160).

app = defines['app']  # noqa: F821 (given by dmgbuild)

# lzfse, macOS 10.11 and later (Paxon needs 11)
format = 'ULFO'
filesystem = 'HFS+'

files = [app]
symlinks = {'Applications': '/Applications'}
# No hide_extensions: it sets Finder information on Paxon.app, which strict signature checks
# refuse; Finder hides ".app" anyway unless all extensions are shown.

# the volume's icon: Paxon's, on the desktop and in Finder's sidebar
icon = defines['icon']  # noqa: F821

background = defines['background']  # noqa: F821
window_rect = ((200, 120), (660, 380))
default_view = 'icon-view'
show_status_bar = False
show_tab_view = False
show_toolbar = False
show_pathbar = False
show_sidebar = False
show_icon_preview = False
arrange_by = None
icon_size = 128
text_size = 13
icon_locations = {
    'Paxon.app': (170, 160),
    'Applications': (490, 160),
}
