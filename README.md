<p align="center">
  <img src="docs/images/cover.png" alt="Ukraine Climate Explorer: a year of daily temperatures drawn as a sun over a dark map" width="100%">
</p>

<h1 align="center">Ukraine Climate Explorer</h1>

<p align="center">
  Pick any point in Ukraine and see its climate: one day, one season or thirty years.<br>
  A native Windows app in Rust, powered by open NASA data.
</p>

<p align="center">
  <img src="https://img.shields.io/badge/Rust-2024_edition-E8B43A?style=flat-square&labelColor=0A0D12" alt="Rust, 2024 edition">
  <img src="https://img.shields.io/badge/UI-egui_0.31-5BD2E9?style=flat-square&labelColor=0A0D12" alt="egui 0.31">
  <img src="https://img.shields.io/badge/Platform-Windows-5EA3FF?style=flat-square&labelColor=0A0D12" alt="Windows">
  <img src="https://img.shields.io/badge/Data-NASA_POWER-FF9238?style=flat-square&labelColor=0A0D12" alt="NASA POWER data">
  <a href="LICENSE.txt"><img src="https://img.shields.io/badge/License-MIT-3DD599?style=flat-square&labelColor=0A0D12" alt="MIT license"></a>
</p>

<p align="center">
  <a href="https://github.com/Shartiq/Ukraine-Climate-Explorer/releases/latest"><b>Download for Windows</b></a>
</p>

<p align="center">
  <b>English</b> · <a href="README.uk.md">Українська</a>
</p>

<p align="center">
  <a href="#quick-start">Quick start</a> ·
  <a href="#the-four-screens">Screens</a> ·
  <a href="#controls">Controls</a> ·
  <a href="#data">Data</a> ·
  <a href="#under-the-hood">Under the hood</a> ·
  <a href="#before-and-after">Before and after</a> ·
  <a href="#credits">Credits</a>
</p>

<img src="docs/images/legend.svg" alt="" width="100%">

## What it does

| Feature | What you get |
|---|---|
| **Any point, not just cities** | Click the map, search for a street address, or choose one of 50 built-in cities. |
| **Two places side by side** | Compare averages, extremes, frost days and rainfall, or plot the daily difference. |
| **Long-term trends** | Linear trend per decade, R², yearly anomalies against a baseline you choose, and a breakdown by season. |
| **Honest about gaps** | Missing days are counted and shown. They never slip into an average as zeros. |
| **From country to street** | An offline overview map of Ukraine that zooms smoothly into OpenStreetMap streets. |
| **Yours to keep** | Save studies and places, or export the daily measurements to CSV. |

No account and no API key needed.

## The four screens

These are screenshots of the running app with live NASA POWER data.

### Explore

<img src="docs/images/explore.png" alt="Explore: a map of Ukraine with Kyiv and Poltava selected, a chart of their temperature difference and the results panel" width="100%">

The map is the starting point. Left-click sets the first location, right-click adds a second one to compare. The chart switches between **Daily**, **Weekly**, **Monthly** and **Difference**, and the panel on the right shows data coverage next to the results.

### Analyze

<img src="docs/images/analyze.png" alt="Analyze: Kyiv and Poltava compared by daily precipitation and other metrics for 2025" width="100%">

Two places, one screen. Choose temperature, precipitation, wind or solar energy, then group it by day, month, season or year. Each chart zooms and pans on its own.

### Trends

<img src="docs/images/trends.png" alt="Trends: annual temperature trend and anomalies for Cherkasy, 2006 to 2025" width="100%">

Yearly means with a fitted line on top, anomalies below. It opens on 1996–2025 against a 1991–2020 baseline, and you can change both, along with the metric and the season. The two charts share one time axis, so they always zoom together.

### Saved

<img src="docs/images/saved.png" alt="Saved: the empty Saved Locations tab with a button that leads to Explore" width="100%">

A library of your studies and places, with chart previews, search, filters and sorting. Opening a study brings back its locations, period and settings. While a tab is empty, it points you to the map.

<img src="docs/images/legend.svg" alt="" width="100%">

## Quick start

**Atlas 0.1.1 for Windows 10 and 11 x64.** On the [releases page](https://github.com/Shartiq/Ukraine-Climate-Explorer/releases), select `v0.1.1` and download `UCE-Atlas-0.1.1-Windows-x64-Setup.exe`. Close Atlas before updating. Atlas keeps its settings and library separate from the original Ukraine Climate Explorer app.

[Changes in 0.1.1](CHANGELOG.md) · [Windows preview builds](https://github.com/Shartiq/Ukraine-Climate-Explorer/actions/workflows/windows.yml). The screenshots above show the earlier version.

### Build from source

You need Windows, [stable Rust](https://rustup.rs/) 1.88 or newer with the MSVC toolchain, and the C++ components from Visual Studio Build Tools.

```powershell
git clone https://github.com/Shartiq/Ukraine-Climate-Explorer.git
cd Ukraine-Climate-Explorer
cargo run --release --locked
```

Cargo downloads the dependencies on the first build. To build without running:

```powershell
cargo build --release --locked
```

The result is `target\release\UCE-Atlas.exe`. Maps, fonts and icons are embedded in it, so it runs on a machine without Rust or .NET.

### Your first minute in the app

1. Click a point on the map, or press <kbd>Ctrl</kbd>+<kbd>F</kbd> and type an address, for example `Львів, площа Ринок, 1`.
2. Right-click another point if you want a comparison.
3. Choose a period and press **Load data**.
4. Select **Compare locations** to open the charts.

## Controls

| Action | Input |
|---|---|
| Choose the first location | Left-click the map |
| Choose the location to compare | Right-click the map |
| Pick exact coordinates, even over a city label | <kbd>Shift</kbd> + click |
| Search for an address | <kbd>Ctrl</kbd>+<kbd>F</kbd> |
| Zoom the map or a chart at the cursor | Mouse wheel |
| Move the map or a chart | Drag |
| Return to the full view | Double-click |
| Close a menu | <kbd>Esc</kbd> |
| Hide or show the panels on the map | Click the active compass icon, or **Map only** |
| Full screen | <kbd>F11</kbd> |
| Reset Explore, Analyze and Trends | Click the UCE logo |

<img src="docs/images/legend.svg" alt="" width="100%">

## Data

Climate data comes from the [NASA POWER Daily API](https://power.larc.nasa.gov/).

| Metric | NASA parameter | Unit |
|---|---|---|
| Air temperature at 2 m, daily mean | `T2M` | °C |
| Precipitation | `PRECTOTCORR` | mm/day |
| Wind speed at 2 m | `WS2M` | m/s |
| Solar energy | `ALLSKY_SFC_SW_DWN` | kWh/m²/day |
| Relative humidity at 2 m | `RH2M` | % |

**Read this before drawing conclusions**

- POWER is a gridded model, not a network of street-level weather stations. Neighbouring streets can return identical values.
- Temperature is the **daily mean**. "Minimum" is therefore the coldest day on average, not the lowest reading at night. Frost days and days above 30 °C are counted from daily means too.
- "Rising" and "Falling" in Trends describe the sign of the slope. The app does not test statistical significance.

<details>
<summary><b>How the numbers are calculated</b></summary>

<br>

- NASA marks a missing reading as `-999`. It becomes an empty value before any calculation and is left out of averages.
- If two days share the same extreme, the earlier one is kept. Exactly 0 °C does not count as frost.
- **Difference** is the second location minus the first. If either side has no reading for a day, that day stays empty.
- A week starts on Monday and a month on the 1st. Averages use only the days available within the chosen period.
- A rainy day has at least 1 mm of precipitation.
- The trend is an ordinary least squares line through the yearly means, shown as change per decade. Zooming the chart does not change the trend or the statistics.
- Winter groups January, February and December of the **same** calendar year.

</details>

<details>
<summary><b>CSV export format</b></summary>

<br>

One row per location per day, with an empty cell for a missing reading:

```csv
City,Latitude,Longitude,Date,T2M_C,Precip_mm,Wind_m_s,Solar_kWh_m2,Humidity_pct
```

For a custom point, `City` holds the address, or the coordinates if no address was found.

</details>

### Offline use and privacy

| Feature | Internet | What leaves your computer |
|---|---|---|
| Overview map and the list of 50 cities | Not needed | Nothing |
| Saved studies and places | To reload climate data | Stored locally in `%LOCALAPPDATA%\UCE Atlas` |
| Climate data | For new data and refreshes | Coordinates and dates, to NASA POWER |
| Update checks | When enabled or requested | Atlas version and release request to GitHub |
| Feedback | To open GitHub | Draft title and short descriptions go in the URL. Publication requires confirmation on GitHub. |
| Address search and lookup | Needed | Search text or coordinates, to [Photon](https://github.com/komoot/photon) |
| Street map | Needed for new areas | Requests for the visible tiles, to OpenStreetMap |

Street tiles are cached on disk. After seven days the app tries to refresh them, and it keeps using the old ones if the network is down. To use your own Photon-compatible server, set the `UCE_PHOTON_URL` environment variable.

<img src="docs/images/legend.svg" alt="" width="100%">

## Under the hood

```mermaid
flowchart LR
    NASA[NASA POWER] --> data
    Photon[Photon] --> address
    OSM[OpenStreetMap tiles] --> streets

    subgraph app [Ukraine Climate Explorer]
        data[data.rs<br>loading and parsing] --> core[lib.rs<br>climate statistics]
        core --> screens[Explore · Analyze<br>Trends · Saved]
        address[address.rs<br>address search] --> screens
        streets[streets.rs<br>tiles and cache] --> map[map.rs<br>map and camera]
        map --> screens
    end

    screens --> csv[(CSV)]
    screens --> json[(saved.json)]
```

The statistics in `lib.rs` know nothing about the network or the interface, so they can be tested on their own. Loading runs on background threads, which keeps the window responsive.

<details>
<summary><b>Project structure</b></summary>

<br>

```text
Ukraine-Climate-Explorer
├── src
│   ├── main.rs         app state, navigation, frame loop
│   ├── lib.rs          statistics, averages, differences
│   ├── data.rs         NASA POWER client, cities, locations
│   ├── explore.rs      Explore screen
│   ├── analytics.rs    Analyze and Trends screens
│   ├── library.rs      Saved screen, storage, CSV export
│   ├── map.rs          projection, camera, markers
│   ├── streets.rs      OpenStreetMap tiles and cache
│   ├── address.rs      address search and lookup
│   ├── border.rs       "is this point in Ukraine?"
│   ├── chart.rs        temperature chart
│   ├── zoom.rs         shared zoom and pan for charts
│   ├── dropdown.rs     menus and calendar
│   ├── motion.rs       animation
│   ├── theme.rs        colours, fonts, glass panels
│   ├── window.rs       custom title bar
│   ├── notice.rs       messages
│   └── files.rs        Windows file dialogs
├── tests               reference cases for the calculations
├── tools/map.py        rebuilds the map layers
├── assets              maps, fonts, icons, archived NASA responses
└── docs/images         images for this README
```

</details>

<details>
<summary><b>Tests and code checks</b></summary>

<br>

```powershell
cargo test --locked --offline
cargo fmt --check
cargo clippy --locked --offline --all-targets -- -D warnings
```

Run them after the first build. The tests cover the interface, the map, CSV export, parsing of NASA responses, and the calculations against 16 reference cases in `tests/*.tsv`.

Four more tests call the live NASA POWER and Photon services and are skipped by default:

```powershell
cargo test --locked -- --ignored --test-threads=1
```

In the TSV files each row is a case name, `date=value` pairs and the expected result. An empty value means a missing reading, and `[]` means an empty result.

</details>

<details>
<summary><b>Map layers and how to rebuild them</b></summary>

<br>

The overview map is a set of local raster layers, 2048 × 1280 and 4096 × 2560, in Web Mercator. Borders, roads and rivers are simplified for that scale. The map is not meant for navigation and does not show the current situation on the ground.

A location must fall inside the built-in outline of Ukraine, which includes Crimea. Small errors are possible along the coast and the border.

You do not need Python for a normal build. To reproduce the layers:

1. Install Shapely and Pillow.
2. Put the geoBoundaries file in a folder as [`ukr.json`](https://www.geoboundaries.org/data/snapshots/1c423398df24ddf6e730b116567d2181c9782778d0459c3f3b76ca2f9f12b6bc/gbOpen/UKR/ADM1/geoBoundaries-UKR-ADM1.geojson).
3. Add five [Natural Earth files](https://github.com/nvkelso/natural-earth-vector/tree/master/geojson): `ne_10m_{land,roads,rivers_lake_centerlines,lakes,admin_0_boundary_lines_land}.geojson`. Remove the `ne_10m_` prefix and change the extension to `.json`.
4. Run `python tools/map.py <folder>`. Add `--border-only` to rebuild just the outline.

</details>

<img src="docs/images/legend.svg" alt="" width="100%">

## Before and after

The project started in November 2026 as a C# Windows Forms app. It already loaded NASA data, compared two cities and counted missing days. It just looked like this:

<img src="docs/images/before.png" alt="The original Windows Forms version, with stock controls and pastel panels" width="100%">

Then came a full redesign in Figma and a rewrite in Rust.

| | Before | Now |
|---|---|---|
| **Built with** | C#, Windows Forms | Rust, egui |
| **Locations** | A list of cities | Any point in Ukraine, address search, 50 cities |
| **Metrics** | Temperature | Temperature, precipitation, wind, solar energy, humidity |
| **Screens** | One window | Explore, Analyze, Trends, Saved |
| **Look** | Stock controls | A dark map under glass panels |

<p align="center">
  <img src="docs/images/layers.png" alt="Exploded view of the interface: the map, the marker layer and the glass panels" width="85%">
</p>

Gold always means the first location and cyan the second. Text is set in Manrope, numbers in JetBrains Mono.

## Credits

| Role | Name |
|---|---|
| **Idea and code** | Tymofii Sharaburin |
| **Design** | Oleg Samarsky, in collaboration with Claude (Anthropic) |

### Sources and licenses

The code is released under the [MIT License](LICENSE.txt). Data and assets keep their own terms.

| Source | Used for | Terms |
|---|---|---|
| [NASA POWER](https://power.larc.nasa.gov/) | Climate data | Open data |
| [OpenStreetMap](https://www.openstreetmap.org/copyright) | Street map, addresses | © OpenStreetMap contributors, ODbL. [Tile usage policy](https://operations.osmfoundation.org/policies/tiles/) |
| [Photon](https://github.com/komoot/photon) by komoot | Address search | OpenStreetMap data |
| [geoBoundaries UKR ADM1](https://www.geoboundaries.org/api/current/gbOpen/UKR/ADM1/), 2017 | Region borders | © OpenStreetMap contributors, Wambacher, [ODbL 1.0](https://opendatacommons.org/licenses/odbl/1-0/) |
| [Natural Earth 1:10m](https://www.naturalearthdata.com/about/terms-of-use/) | Land, roads, rivers, lakes | Public domain |
| [GeoNames](https://download.geonames.org/export/dump/) | Coordinates of 43 cities, labels adapted | [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/) |
| Manrope, Inter, JetBrains Mono | Fonts | SIL OFL, see `assets/*OFL.txt` |
