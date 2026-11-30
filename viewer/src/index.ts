import { GeoJSON, LeafletMap, TileLayer } from 'leaflet/dist/leaflet.js';
import 'leaflet/dist/leaflet.css';

const map = new LeafletMap('map').setView([51.505, -0.09], 13);

new TileLayer('https://tile.openstreetmap.org/{z}/{x}/{y}.png', {
    maxZoom: 19,
    attribution: '&copy; <a href="https://www.openstreetmap.org/copyright">OpenStreetMap</a>'
}).addTo(map);

async function loadZusiRoutes() {
    let routesResponse = await fetch("zusiroutes.geojson");
    let routes = await routesResponse.json();
    new GeoJSON(
        routes,
        {
            "style": {
                "weight": 3
            }
        }
    )
        .addTo(map);
}
loadZusiRoutes();
