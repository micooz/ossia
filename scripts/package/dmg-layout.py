"""Write Finder's window layout on a mounted image without sending Apple events."""

import json
from pathlib import Path
import sys

from ds_store import DSStore
from mac_alias import Alias, Bookmark


def write_layout(mount, layout):
    image = str(mount / ".background/background.tiff")
    background = Alias.for_file(image)
    # hdiutil mounts the writable image in a random staging directory.
    background.volume.posix_path = b"/Volumes/" + background.volume.name
    store = str(mount / ".DS_Store")
    with DSStore.open(store, "w+") as db:
        db["."]["vSrn"] = ("long", 1)
        db["."]["pBBk"] = Bookmark.for_file(image)
        db["."]["bwsp"] = {
            "WindowBounds": "{{100, 100}, {660, 448}}",
            "ShowStatusBar": False,
            "ShowToolbar": False,
            "ShowSidebar": False,
            "ShowPathbar": False,
            "ShowTabView": False,
            "ContainerShowSidebar": False,
        }
        db["."]["icvp"] = {
            "viewOptionsVersion": 1,
            "backgroundType": 2,
            "backgroundImageAlias": background.to_bytes(),
            "arrangeBy": "none",
            "iconSize": float(layout["iconSize"]),
            "textSize": float(layout["textSize"]),
            "labelOnBottom": True,
            "showItemInfo": False,
            "showIconPreview": True,
            "backgroundColorRed": 1.0,
            "backgroundColorGreen": 1.0,
            "backgroundColorBlue": 1.0,
            "gridOffsetX": 0.0,
            "gridOffsetY": 0.0,
            "gridSpacing": 100.0,
        }
        for item, point in layout["positions"].items():
            db[item]["Iloc"] = point

    with DSStore.open(store, "r") as db:
        if db["."]["icvp"]["backgroundImageAlias"] != background.to_bytes():
            raise ValueError("Incorrect DMG background")
        for item, point in layout["positions"].items():
            if db[item]["Iloc"] != tuple(point):
                raise ValueError(f"Incorrect position for {item}")


if __name__ == "__main__":
    write_layout(Path(sys.argv[1]), json.loads(sys.argv[2]))
