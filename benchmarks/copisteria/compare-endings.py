"""Compare reference and recognized ending markers by sequential measure."""
import json
import sys
import xml.etree.ElementTree as ET


def markers(path, limit):
    root = ET.parse(path).getroot()
    part = root.find("part")
    if part is None:
        raise ValueError(f"no part in {path}")
    return [
        {"measure": index, "number": ending.get("number"), "type": ending.get("type")}
        for index, measure in enumerate(part.findall("measure"), 1)
        if index <= limit
        for ending in measure.findall(".//ending")
    ]


reference = markers(sys.argv[1], int(sys.argv[3]))
recognized = markers(sys.argv[2], int(sys.argv[3]))
print(json.dumps({"reference": reference, "recognized": recognized}))
