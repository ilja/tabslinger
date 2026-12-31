"""dmgbuild settings for TabSlinger.app."""
import os

app = defines["app"]
app_name = os.path.basename(app)

format = "UDZO"
files = [app]
symlinks = {"Applications": "/Applications"}
badge_icon = defines["icon"]
background = defines["background"]

window_rect = ((200, 120), (640, 400))
default_view = "icon-view"
show_status_bar = False
show_tab_view = False
show_toolbar = False
show_pathbar = False
show_sidebar = False

icon_size = 112
text_size = 13
icon_locations = {
    app_name: (172, 168),
    "Applications": (468, 168),
}
