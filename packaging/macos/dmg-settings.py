# The disk image's window, for dmgbuild: bundle.sh gives `folder` (what goes on it) and `art` (the background).
files = [f"{defines['folder']}/WittyMediaClient.app", f"{defines['folder']}/Uninstall WittyMediaClient.command"]
symlinks = {"Applications": "/Applications"}
format = "UDZO"
# Its picture at twice the size is beside it, with @2x in its name, and is taken along.
background = defines["art"]
window_rect = ((200, 120), (540, 400))
default_view = "icon-view"
show_status_bar = show_tab_view = show_toolbar = show_pathbar = show_sidebar = False
icon_size = 80
text_size = 13
icon_locations = {
    "WittyMediaClient.app": (140, 150),
    "Applications": (400, 150),
    "Uninstall WittyMediaClient.command": (270, 270),
}
