#!/usr/bin/env python3
import argparse
import os
import zipfile
from collections import defaultdict
from xml.dom import minidom


FLAG_NON_ROUTE = (1 << 1)


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument(
        "-o", "--output",
        dest="output", required=True,
    )
    parser.add_argument(
        dest="paths", metavar="PATH", nargs='+',
    )
    args = parser.parse_args()

    zone_to_points: defaultdict[int, set[tuple[float, float]]] = defaultdict(set)

    for path in args.paths:
        for (dir_path, _subdirs, filenames) in os.walk(path):
            for filename in filenames:
                if not filename.lower().endswith(".st3"):
                    continue
                full_path = os.path.join(dir_path, filename)
                print(full_path)
                with open(full_path, "r") as f:
                    route = minidom.parse(f)

                zusi_elem = route.documentElement
                assert zusi_elem is not None
                assert zusi_elem.namespaceURI is None
                assert zusi_elem.localName == "Zusi"

                route_elem = next(c for c in zusi_elem.childNodes if c.localName == "Strecke")
                utm_elem = next(c for c in route_elem.childNodes if c.localName == "UTM")

                northing_str = utm_elem.getAttribute("UTM_NS")
                easting_str = utm_elem.getAttribute("UTM_WE")
                if not northing_str or not easting_str:
                    continue

                northing = int(northing_str) * 1000
                easting = int(easting_str) * 1000
                zone = int(utm_elem.getAttribute("UTM_Zone"))

                zone_points = zone_to_points[zone]

                route_elem_elems = (c for c in route_elem.childNodes if c.localName == "StrElement")
                for route_elem_elem in route_elem_elems:
                    flags = int(route_elem_elem.getAttribute("Fkt") or "0")
                    if (flags & FLAG_NON_ROUTE) != 0:
                        continue

                    green_end_elem = next(c for c in route_elem_elem.childNodes if c.localName == "g")
                    green_easting = float(green_end_elem.getAttribute("X") or "0.0")
                    green_northing = float(green_end_elem.getAttribute("Y") or "0.0")

                    blue_end_elem = next(c for c in route_elem_elem.childNodes if c.localName == "b")
                    blue_easting = float(blue_end_elem.getAttribute("X") or "0.0")
                    blue_northing = float(blue_end_elem.getAttribute("Y") or "0.0")

                    zone_points.add((easting + green_easting, northing + green_northing))
                    zone_points.add((easting + blue_easting, northing + blue_northing))

    with zipfile.ZipFile(args.output, "w", zipfile.ZIP_DEFLATED, compresslevel=9) as zippy:
        for (zone, raw_points) in zone_to_points.items():
            points = sorted(raw_points)
            doc_lines = []
            for point in points:
                doc_lines.append(f"{point[0]}\t{point[1]}\n")
            doc = "".join(doc_lines).encode("us-ascii")
            zippy.writestr(f"{zone}.tsv", doc)


if __name__ == "__main__":
    main()
