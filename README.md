<p align="center">
  <img src="docs/images/cover.png" alt="Ukraine Climate Explorer: a year of daily temperatures drawn as a sun over a dark map" width="100%">
</p>

<h1 align="center">Ukraine Climate Explorer · Atlas</h1>

<p align="center">
  Explore the climate of Ukraine using daily NASA POWER data.<br>Compare two places, track changes over decades and export the readings to CSV.
</p>

<p align="center">
  <img src="https://img.shields.io/badge/Rust-2024_edition-FF5364?style=flat-square&labelColor=101012" alt="Rust, 2024 edition">
  <img src="https://img.shields.io/badge/UI-egui_0.31-5BD2E9?style=flat-square&labelColor=101012" alt="egui 0.31">
  <img src="https://img.shields.io/badge/Platform-Windows-5EA3FF?style=flat-square&labelColor=101012" alt="Windows">
  <img src="https://img.shields.io/badge/Data-NASA_POWER-FF9238?style=flat-square&labelColor=101012" alt="NASA POWER data">
  <a href="LICENSE.txt"><img src="https://img.shields.io/badge/License-MIT-3DD599?style=flat-square&labelColor=101012" alt="MIT license"></a>
</p>

<p align="center">
  <a href="https://github.com/Shartiq/Ukraine-Climate-Explorer/releases/download/v0.1.1/UCE-Atlas-0.1.1-Windows-x64-Setup.exe"><b>Download Atlas 0.1.1 for Windows x64</b></a> · <a href="https://github.com/Shartiq/Ukraine-Climate-Explorer/releases/latest">Latest release</a> · <a href="CHANGELOG.md">What’s new</a>
</p>

<p align="center">
  <b>English</b> · <a href="README.uk.md">Українська</a>
</p>

<p align="center">
  <a href="#quick-start">Quick start</a> ·
  <a href="#the-four-screens">Screens</a> ·
  <a href="#appearance">Themes</a> ·
  <a href="#controls">Controls</a> ·
  <a href="#data">Data</a> ·
  <a href="#under-the-hood">Under the hood</a> ·
  <a href="#before-and-after">Design history</a> ·
  <a href="#credits">Credits</a>
</p>

<img src="docs/images/legend.svg" alt="" width="100%">

## Quick start

[Download the Windows x64 installer](https://github.com/Shartiq/Ukraine-Climate-Explorer/releases/download/v0.1.1/UCE-Atlas-0.1.1-Windows-x64-Setup.exe) for Windows 10 or 11. Close Atlas before updating. Your Atlas settings and saved studies carry over. The original Windows Forms app uses a separate library.

**Try the demo first.** Go to **Saved → Open demo** to compare Kyiv and Lviv in 2025. No account or API key is required.

**Compare your own locations**

1. In **Explore**, click the map or press <kbd>Ctrl</kbd>+<kbd>F</kbd> to search for an address.
2. Right-click a second point to add it to the comparison.
3. Choose a date range, select **Apply**, then **Load data**.
4. Open **Compare locations** and select a metric. Use **Export CSV** to keep the daily readings.

<img src="docs/images/legend.svg" alt="" width="100%">

## The four screens

These screenshots show **Atlas 0.1.1** in the **Noir** theme with the bundled demo data.

### Explore

Select Kyiv to see its monthly temperatures, the coldest and warmest days, and how many days have observations. The map stays visible while you inspect the chart.

<img src="docs/images/explore.png" alt="Kyiv selected on the map of Ukraine, with monthly temperatures and coverage for all 365 days of 2025" width="100%">

### Compare

Follow Kyiv in red and Lviv in blue. The daily lines show short cold spells that are easy to miss in the monthly averages below. Zoom in with the wheel, drag to move through time and double-click to reset.

<img src="docs/images/analyze.png" alt="Daily temperature lines and monthly bars for Kyiv and Lviv in 2025, with a summary and location map" width="100%">

<details>
<summary><b>Choose a date range</b></summary>

<img src="docs/images/calendar.png" alt="Calendar with 1 January and 31 December 2025 selected as the start and end dates" width="100%">

</details>

### Trends

The top chart tracks Lviv’s annual mean temperature from 2006 to 2025. The bars below show how far each year fell above or below the selected baseline. Change the baseline to see how the comparison shifts.

<img src="docs/images/trends.png" alt="Annual temperatures, fitted trend, anomalies and seasonal trends for Lviv from 2006 to 2025" width="100%">

### Saved

Bookmark a location to revisit it, or save a study to reopen its period and chart settings. Search by name or filter the library by screen.

<img src="docs/images/saved.png" alt="Six saved studies with chart previews for temperature, precipitation and wind" width="100%">

## Appearance

Choose from eight themes in **Settings → Appearance**. In system mode, Atlas follows Windows with **Glacier** in light mode and **Noir** in dark mode. The map, charts and taskbar icon change together.

<img src="docs/images/themes.png" alt="Dark theme previews for Noir, Black Sea, Dusk and Borealis" width="100%">

<details>
<summary><b>See the same comparison in Glacier</b></summary>

<img src="docs/images/glacier.png" alt="Kyiv and Lviv temperature charts in the light Glacier theme" width="100%">

</details>

### Feedback

Open **Settings → Feedback** to report a bug or suggest a feature. Review the draft and remove any personal details before posting. GitHub issues are public.

<details>
<summary><b>Preview the feedback options</b></summary>

<img src="docs/images/feedback.png" alt="Settings page with options to report a bug, suggest a feature or leave feedback" width="100%">

</details>

<img src="docs/images/legend.svg" alt="" width="100%">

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
| Cycle through themes | <kbd>F6</kbd> |
| Full screen | <kbd>F11</kbd> |
| Reset Explore, Compare and Trends | Click the UCE logo |

<img src="docs/images/legend.svg" alt="" width="100%">

## Data

Atlas uses the [NASA POWER Daily API](https://power.larc.nasa.gov/). The table lists the units used in CSV exports. You can change display units in Settings.

| Metric | NASA parameter | Unit |
|---|---|---|
| Air temperature at 2 m, daily mean | `T2M` | °C |
| Precipitation | `PRECTOTCORR` | mm/day |
| Wind speed at 2 m | `WS2M` | m/s |
| Solar energy | `ALLSKY_SFC_SW_DWN` | kWh/m²/day |
| Relative humidity at 2 m | `RH2M` | % |

**Read this before drawing conclusions**

- POWER provides data on a grid. Two points on nearby streets can fall in the same cell and return identical values.
- Temperature is the **daily mean**. "Minimum" is therefore the coldest day on average, not the lowest reading at night. Frost days and days above 30 °C are counted from daily means too.
- The sign of the trend shows the direction of change. The app does not test statistical significance.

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

Atlas caches up to 128 MiB of climate data. For the same coordinates and dates, it reuses the data for 24 hours. If a refresh fails, Atlas warns you when it shows an older copy.

Street tiles are cached on disk. After seven days the app tries to refresh them, and it keeps using the old ones if the network is down. To use your own Photon-compatible server, set the `UCE_PHOTON_URL` environment variable.

<img src="docs/images/legend.svg" alt="" width="100%">

## Under the hood

<details>
<summary><b>Build from source</b></summary>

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

[Windows builds and test results](https://github.com/Shartiq/Ukraine-Climate-Explorer/actions/workflows/windows.yml)

</details>

```mermaid
flowchart LR
    NASA[NASA POWER] --> data
    Photon[Photon] --> address
    OSM[OpenStreetMap tiles] --> streets

    subgraph app [Ukraine Climate Explorer]
        data[data.rs<br>loading and parsing] --> core[lib.rs<br>climate statistics]
        core --> screens[Explore · Compare<br>Trends · Saved]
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
│   ├── atlas.rs        navigation and Explore
│   ├── atlas_plots.rs  Compare and Trends charts
│   ├── climate_cache.rs  local NASA POWER cache
│   ├── analytics.rs    Compare and Trends screens
│   ├── library.rs      Saved screen, storage, CSV export
│   ├── map.rs          projection, camera, markers
│   ├── streets.rs      OpenStreetMap tiles and cache
│   ├── address.rs      address search and lookup
│   ├── border.rs       "is this point in Ukraine?"
│   ├── chart.rs        temperature chart
│   ├── zoom.rs         shared zoom and pan for charts
│   ├── dropdown.rs     menus and calendar
│   ├── motion.rs       animation
│   ├── theme.rs        colours and fonts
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

Optional tests contact NASA POWER, Photon and GitHub, measure rendering performance and open Windows dialogs. Run them in a desktop session.

```powershell
cargo test --release --locked -- --ignored --test-threads=1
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

The original Windows Forms app compared two cities in separate blocks of text. The Figma redesign put their results side by side. In the Rust version, **Atlas**, the same colours connect each city to its map marker and chart series.

<img src="docs/images/before.png" alt="Before, After and Refined compare date selection, results, data coverage and charts across three designs" width="100%">

### One map, three layers

The base map shows cities, rivers and borders. Markers and controls sit above it. The navigation rail and climate summary frame the map so you can read the numbers without covering the selected location.

<img src="docs/images/layers.png" alt="Exploded view of the Noir interface with the map at the bottom, controls in the middle and side panels on top" width="100%">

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
