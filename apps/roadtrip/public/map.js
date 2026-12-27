// SPDX-FileCopyrightText: 2026 William VITAL, FR (wvmscs)
// SPDX-License-Identifier: GPL-3.0-or-later
//
// The offline map of Roadtrip: MapLibre GL JS draws a region file in the PMTiles format
// (Protomaps basemap layers), read from the device; nothing is asked from a map server.
// The region file is kept in the browser (IndexedDB) for the next visits.
// Called by the app (src/device.rs): choose, restore, show, close.
"use strict";
(function () {
    const DB = "roadtrip";
    const STORE = "region";
    const KEY = "file";
    let map = null;
    let protocol = null;
    let markers = [];
    let last = null;
    let centred = false;

    function db() {
        return new Promise((ok, ko) => {
            const r = indexedDB.open(DB, 1);
            r.onupgradeneeded = () => r.result.createObjectStore(STORE);
            r.onsuccess = () => ok(r.result);
            r.onerror = () => ko(r.error);
        });
    }

    async function keep(file) {
        const d = await db();
        await new Promise((ok, ko) => {
            const tx = d.transaction(STORE, "readwrite");
            tx.objectStore(STORE).put(file, KEY);
            tx.oncomplete = ok;
            tx.onerror = () => ko(tx.error);
        });
    }

    async function kept() {
        const d = await db();
        return new Promise((ok, ko) => {
            const r = d.transaction(STORE).objectStore(STORE).get(KEY);
            r.onsuccess = () => ok(r.result);
            r.onerror = () => ko(r.error);
        });
    }

    // The kind of a feature: "kind" in the Protomaps basemap 4, "pmap:kind" before.
    const KIND = ["coalesce", ["get", "kind"], ["get", "pmap:kind"]];

    // A plain style for the layers of the Protomaps basemap, without labels: the labels
    // need fonts, which are not in the region file.
    function style(url) {
        const road = (kind, colour, width) => ({
            id: "roads-" + kind,
            type: "line",
            source: "region",
            "source-layer": "roads",
            filter: ["==", KIND, kind],
            paint: {
                "line-color": colour,
                "line-width": ["interpolate", ["exponential", 1.6], ["zoom"], 6, width / 4, 16, width * 4],
            },
        });
        return {
            version: 8,
            sources: {
                region: {
                    type: "vector",
                    url,
                    attribution: "© OpenStreetMap",
                },
            },
            layers: [
                { id: "background", type: "background", paint: { "background-color": "#dfe3d8" } },
                { id: "earth", type: "fill", source: "region", "source-layer": "earth", paint: { "fill-color": "#eef0e8" } },
                {
                    id: "green",
                    type: "fill",
                    source: "region",
                    "source-layer": "landuse",
                    filter: ["in", KIND, ["literal", ["park", "forest", "wood", "nature_reserve", "grass", "meadow"]]],
                    paint: { "fill-color": "#cfe3c0" },
                },
                { id: "water", type: "fill", source: "region", "source-layer": "water", paint: { "fill-color": "#9cc3e4" } },
                road("path", "#c9c2b5", 0.5),
                road("minor_road", "#ffffff", 1),
                road("major_road", "#ffd98a", 1.6),
                road("highway", "#f4a259", 2.2),
                {
                    id: "boundaries",
                    type: "line",
                    source: "region",
                    "source-layer": "boundaries",
                    paint: { "line-color": "#9a8fb0", "line-dasharray": [3, 2], "line-width": 1 },
                },
            ],
        };
    }

    async function open(container, file, source, attribution) {
        if (!protocol) {
            // The worker comes from the page's origin: no blob: URL, which a strict
            // Content-Security-Policy (b2 web's) refuses.
            maplibregl.setWorkerUrl(window.roadtripWorkerUrl ||
                new URL("./maplibre-gl-csp-worker.js", document.baseURI).href);
            protocol = new pmtiles.Protocol();
            maplibregl.addProtocol("pmtiles", protocol.tile);
        }
        // A file chosen in the page, or a map kept by the app (a URL it serves with Range).
        const archive = new pmtiles.PMTiles(source || new pmtiles.FileSource(file));
        const header = await archive.getHeader();
        protocol.add(archive);
        close();
        centred = false;
        map = new maplibregl.Map({
            container,
            style: style("pmtiles://" + archive.source.getKey()),
            bounds: [header.minLon, header.minLat, header.maxLon, header.maxLat],
            maxBounds: [header.minLon - 0.5, header.minLat - 0.5, header.maxLon + 0.5, header.maxLat + 0.5],
            attributionControl: attribution
                ? { compact: true, customAttribution: attribution }
                : { compact: true },
        });
        map.addControl(new maplibregl.NavigationControl({ showCompass: true }), "top-right");
        if (last) {
            draw(last);
        }
        return file ? file.name : null;
    }

    function marker(cls, name, place) {
        const el = document.createElement("div");
        el.className = "marker " + cls;
        if (name) {
            const label = document.createElement("span");
            label.textContent = name;
            el.appendChild(label);
        }
        return new maplibregl.Marker({ element: el }).setLngLat([place.lon, place.lat]).addTo(map);
    }

    function draw(view) {
        markers.forEach((m) => m.remove());
        markers = [];
        if (view.meeting) {
            markers.push(marker("meeting", view.meeting.name, view.meeting));
        }
        view.members.forEach((p) => markers.push(marker("member", p.name, p)));
        if (view.me) {
            markers.push(marker("me", "", view.me));
            if (!centred) {
                centred = true;
                map.jumpTo({ center: [view.me.lon, view.me.lat], zoom: 12 });
            }
        }
    }

    function close() {
        markers = [];
        if (map) {
            map.remove();
            map = null;
        }
    }

    window.roadtripMap = {
        // Opens the region file chosen by the user and keeps it for the next visits.
        async choose(container, file) {
            const name = await open(container, file);
            await keep(file);
            return name;
        },
        // Opens a map kept by the native app, at `url`, with the attribution of its source.
        async openUrl(container, url, attribution) {
            await open(container, null, new pmtiles.FetchSource(new URL(url, document.baseURI).href), attribution);
            return null;
        },
        // Opens the region file kept on the device; null when there is none.
        async restore(container) {
            const file = await kept();
            return file ? open(container, file) : null;
        },
        // What to show: { me, members: [{ name, lat, lon }], meeting }.
        show(json) {
            last = JSON.parse(json);
            if (map) {
                draw(last);
            }
        },
        close,
    };
})();
