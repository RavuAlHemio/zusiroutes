# zusiroutes

Scans the data of an installation of [Zusi 3](https://www.zusi.de/) (a train
simulator) and visualizes available routes on a web map.

zusiroutes is subdivided as follows:

* `generator` contains the Rust component that scans the Zusi data, collects the
  route information and summarizes it into a GeoJSON file

* `viewer` contains the HTML and TypeScript code that visualizes the route data
  on OpenStreetMap tiles using [Leaflet](https://leafletjs.com/)

## Generating data

To build and run `generator`:

```sh
cd generator
cargo run --release -- -o zusiroutes.geojson "C:\Program Files\Zusi3\_ZusiData\Routes"
```

This scans the directory *C:\\Program Files\\Zusi3\\_ZusiData\\Routes* for
`.st3` files, combines the route's UTM (Universal Transverse Mercator) reference
point with the location of each route element, converts the UTM coordinates to
latitude and longitude, combines the two-point route elements into longer lines,
then outputs the result as `zusiroutes.geojson`.

Note that route elements that have the "not a track element" flag set (bit with
value 2 in the `Fkt` attribute is set) are skipped.

## Deploying the viewer

Deploy the files in `viewer/dist/` onto a web server, then store the output of
`generator` as `zusiroutes.geojson` in the same directory on the web server. No
server-side logic is necessary; the browser does all the heavy lifting.

To rebuild the viewer, install [Node.js](https://nodejs.org/) and
[corepack](https://github.com/nodejs/corepack), then run:

```sh
cd viewer
yarn install
yarn build
```

## Ancillary code

The `other` directory in this repository contains the following related code:

* `give_utm.py` is a simplified Python version of `generator` which outputs the
  UTM coordinates from the route definitions unchanged; it can be used with
  software like [QGIS](https://qgis.org/) that can perform geometric projections
  to verify the plausibility of the `generator` output
