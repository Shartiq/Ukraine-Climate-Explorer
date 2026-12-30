<p align="center">
  <img src="docs/images/cover.png" alt="Ukraine Climate Explorer: рік щоденних температур у вигляді сонця над темною картою" width="100%">
</p>

<h1 align="center">Ukraine Climate Explorer</h1>

<p align="center">
  Оберіть будь-яку точку України й подивіться на її клімат: за день, за сезон або за тридцять років.<br>
  Нативний застосунок для Windows на Rust, що працює на відкритих даних NASA.
</p>

<p align="center">
  <img src="https://img.shields.io/badge/Rust-2024_edition-E8B43A?style=flat-square&labelColor=0A0D12" alt="Rust, редакція 2024">
  <img src="https://img.shields.io/badge/UI-egui_0.31-5BD2E9?style=flat-square&labelColor=0A0D12" alt="egui 0.31">
  <img src="https://img.shields.io/badge/Platform-Windows-5EA3FF?style=flat-square&labelColor=0A0D12" alt="Windows">
  <img src="https://img.shields.io/badge/Data-NASA_POWER-FF9238?style=flat-square&labelColor=0A0D12" alt="Дані NASA POWER">
  <a href="LICENSE.txt"><img src="https://img.shields.io/badge/License-MIT-3DD599?style=flat-square&labelColor=0A0D12" alt="Ліцензія MIT"></a>
</p>

<p align="center">
  <a href="https://github.com/Shartiq/Ukraine-Climate-Explorer/releases/latest"><b>Завантажити для Windows</b></a>
</p>

<p align="center">
  <a href="README.md">English</a> · <b>Українська</b>
</p>

<p align="center">
  <a href="#швидкий-старт">Швидкий старт</a> ·
  <a href="#чотири-екрани">Екрани</a> ·
  <a href="#керування">Керування</a> ·
  <a href="#дані">Дані</a> ·
  <a href="#як-це-влаштовано">Як це влаштовано</a> ·
  <a href="#до-і-після">До і після</a> ·
  <a href="#автори">Автори</a>
</p>

<img src="docs/images/legend.svg" alt="" width="100%">

## Що вміє застосунок

| Можливість | Що це дає |
|---|---|
| **Будь-яка точка, не лише міста** | Клацніть на карті, знайдіть адресу або оберіть одне з 50 вбудованих міст. |
| **Два місця поруч** | Порівнюйте середні значення, екстремуми, морозні дні й опади або дивіться різницю за кожен день. |
| **Багаторічні тренди** | Лінійний тренд за десятиліття, R², річні аномалії відносно обраного базового періоду та розбивка за сезонами. |
| **Чесно про пропуски** | Дні без даних пораховано й показано. Вони ніколи не потрапляють у середнє як нулі. |
| **Від країни до вулиці** | Офлайн-карта України плавно наближається до вулиць OpenStreetMap. |
| **Усе можна зберегти** | Зберігайте дослідження й місця або експортуйте щоденні вимірювання в CSV. |

Обліковий запис і ключ API не потрібні.

## Чотири екрани

Це знімки самого застосунку зі справжніми даними NASA POWER.

### Explore

<img src="docs/images/explore.png" alt="Explore: карта України з обраними Києвом і Полтавою, графік різниці температур і панель результатів" width="100%">

Усе починається з карти. Ліва кнопка миші задає перше місце, права додає друге для порівняння. Графік має режими **Daily**, **Weekly**, **Monthly** і **Difference**, а на панелі праворуч поруч із результатами видно повноту даних.

### Analyze

<img src="docs/images/analyze.png" alt="Analyze: порівняння Києва й Полтави за щоденними опадами та іншими показниками за 2025 рік" width="100%">

Два місця на одному екрані. Оберіть температуру, опади, вітер або сонячну енергію та згрупуйте дані за днями, місяцями, сезонами чи роками. Масштаб кожного графіка змінюється окремо.

### Trends

<img src="docs/images/trends.png" alt="Trends: річний тренд температури та аномалії для Черкас, 2006–2025" width="100%">

Середні значення за роками з лінією тренду, а під ними аномалії. Початковий період 1996–2025, базовий 1991–2020. Обидва можна змінити, як і показник та сезон. Графіки мають спільну вісь часу, тому завжди масштабуються разом.

### Saved

<img src="docs/images/saved.png" alt="Saved: порожня вкладка Saved Locations із кнопкою переходу до Explore" width="100%">

Бібліотека ваших досліджень і місць із мініатюрами графіків, пошуком, фільтрами та сортуванням. Відкрите дослідження повертає свої місця, період і налаштування. Поки вкладка порожня, вона веде вас до карти.

<img src="docs/images/legend.svg" alt="" width="100%">

## Швидкий старт

**Тестові збірки Atlas** доступні в [GitHub Actions](https://github.com/Shartiq/Ukraine-Climate-Explorer/actions/workflows/windows.yml). Відкрийте успішний запуск для гілки Atlas і завантажте архів `UCE-Atlas-Windows-x64` з інсталятором та контрольною сумою SHA-256. Архів зберігається 14 днів. Знімки екрана вище показують попередню версію.

### Збирання з вихідного коду

Потрібні Windows, [стабільний Rust](https://rustup.rs/) 1.88 або новіший з інструментами MSVC, а також компоненти C++ із Visual Studio Build Tools.

```powershell
git clone https://github.com/Shartiq/Ukraine-Climate-Explorer.git
cd Ukraine-Climate-Explorer
cargo run --release --locked
```

Під час першого збирання Cargo завантажить залежності. Щоб зібрати без запуску:

```powershell
cargo build --release --locked
```

Готовий файл: `target\release\UCE-Atlas.exe`. Карти, шрифти й піктограми вбудовано в нього, тож він працює на комп'ютері без Rust і .NET.

### Перша хвилина в застосунку

1. Клацніть точку на карті або натисніть <kbd>Ctrl</kbd>+<kbd>F</kbd> і введіть адресу, наприклад `Львів, площа Ринок, 1`.
2. Щоб порівняти, клацніть іншу точку правою кнопкою.
3. Оберіть період і натисніть **Load Data**.
4. Натисніть **Show charts**, щоб перейти до Analyze.

## Керування

| Дія | Як виконати |
|---|---|
| Обрати перше місце | Ліва кнопка миші на карті |
| Обрати місце для порівняння | Права кнопка миші на карті |
| Задати точні координати, навіть поверх назви міста | <kbd>Shift</kbd> + клацання |
| Знайти адресу | <kbd>Ctrl</kbd>+<kbd>F</kbd> |
| Змінити масштаб карти чи графіка під курсором | Коліщатко миші |
| Посунути карту чи графік | Перетягування |
| Повернути повний огляд | Подвійне клацання |
| Закрити меню | <kbd>Esc</kbd> |
| Сховати або показати панелі на карті | Клацнути активний компас або **Map only** |
| Повноекранний режим | <kbd>F11</kbd> |
| Скинути Explore, Analyze і Trends | Клацнути логотип UCE |

<img src="docs/images/legend.svg" alt="" width="100%">

## Дані

Кліматичні дані надходять із [NASA POWER Daily API](https://power.larc.nasa.gov/).

| Показник | Параметр NASA | Одиниця |
|---|---|---|
| Середньодобова температура повітря на висоті 2 м | `T2M` | °C |
| Опади | `PRECTOTCORR` | мм/день |
| Швидкість вітру на висоті 2 м | `WS2M` | м/с |
| Сонячна енергія | `ALLSKY_SFC_SW_DWN` | кВт·год/м² за день |
| Відносна вологість на висоті 2 м | `RH2M` | % |

**Прочитайте, перш ніж робити висновки**

- POWER використовує модель із сіткою, а не метеостанції на кожній вулиці. Для сусідніх вулиць значення можуть збігатися.
- Температура тут **середньодобова**. Тому «мінімум» означає найхолодніший у середньому день, а не найнижчу нічну температуру. Морозні дні та дні, тепліші за 30 °C, теж рахуються за середньодобовими значеннями.
- Rising і Falling у Trends показують лише знак нахилу. Статистичну значущість застосунок не перевіряє.

<details>
<summary><b>Як рахуються показники</b></summary>

<br>

- NASA позначає пропуск числом `-999`. До розрахунків воно стає порожнім значенням і не входить у середні.
- Якщо екстремум припав на два дні, береться раніший. Рівно 0 °C не вважається морозом.
- **Difference** дорівнює значенню другого місця мінус значення першого. Якщо хоча б для одного місця немає даних за день, цей день лишається порожнім.
- Тиждень починається з понеділка, місяць з першого числа. У середні входять лише дні з даними в межах обраного періоду.
- Дощовим вважається день, коли випало щонайменше 1 мм опадів.
- Тренд будується методом найменших квадратів за середньорічними значеннями й показує зміну за десятиліття. Масштаб графіка не впливає ні на тренд, ні на статистику.
- Зима об'єднує січень, лютий і грудень **одного** календарного року.

</details>

<details>
<summary><b>Формат експорту CSV</b></summary>

<br>

Один рядок на кожне місце за кожен день. Якщо даних немає, клітинка порожня:

```csv
City,Latitude,Longitude,Date,T2M_C,Precip_mm,Wind_m_s,Solar_kWh_m2,Humidity_pct
```

Для довільної точки в полі `City` стоїть адреса або координати, якщо адресу не знайдено.

</details>

### Робота офлайн і приватність

| Функція | Інтернет | Що залишає ваш комп'ютер |
|---|---|---|
| Оглядова карта й список із 50 міст | Не потрібен | Нічого |
| Збережені дослідження й місця | Щоб повторно завантажити дані | Зберігаються локально в `%LOCALAPPDATA%\Ukraine Climate Explorer` |
| Кліматичні дані | Потрібен | Координати й дати для NASA POWER |
| Пошук і визначення адрес | Потрібен | Текст пошуку або координати для [Photon](https://github.com/komoot/photon) |
| Карта вулиць | Потрібен для нових ділянок | Запити видимих фрагментів до OpenStreetMap |

Фрагменти карти вулиць зберігаються на диску. Через сім днів застосунок пробує їх оновити, а якщо мережі немає, показує старі. Власний сервер, сумісний із Photon, можна задати змінною середовища `UCE_PHOTON_URL`.

<img src="docs/images/legend.svg" alt="" width="100%">

## Як це влаштовано

```mermaid
flowchart LR
    NASA[NASA POWER] --> data
    Photon[Photon] --> address
    OSM[Фрагменти OpenStreetMap] --> streets

    subgraph app [Ukraine Climate Explorer]
        data[data.rs<br>завантаження й розбір] --> core[lib.rs<br>кліматична статистика]
        core --> screens[Explore · Analyze<br>Trends · Saved]
        address[address.rs<br>пошук адрес] --> screens
        streets[streets.rs<br>фрагменти й кеш] --> map[map.rs<br>карта й камера]
        map --> screens
    end

    screens --> csv[(CSV)]
    screens --> json[(saved.json)]
```

Статистика в `lib.rs` нічого не знає про мережу та інтерфейс, тому її можна тестувати окремо. Дані завантажуються у фонових потоках, і вікно не зависає.

<details>
<summary><b>Структура проєкту</b></summary>

<br>

```text
Ukraine-Climate-Explorer
├── src
│   ├── main.rs         стан застосунку, навігація, цикл кадрів
│   ├── lib.rs          статистика, середні, різниця
│   ├── data.rs         клієнт NASA POWER, міста, координати
│   ├── explore.rs      екран Explore
│   ├── analytics.rs    екрани Analyze і Trends
│   ├── library.rs      екран Saved, сховище, експорт CSV
│   ├── map.rs          проєкція, камера, маркери
│   ├── streets.rs      фрагменти OpenStreetMap і кеш
│   ├── address.rs      пошук і визначення адрес
│   ├── border.rs       перевірка, чи точка в Україні
│   ├── chart.rs        графік температури
│   ├── zoom.rs         спільне масштабування графіків
│   ├── dropdown.rs     меню та календар
│   ├── motion.rs       анімація
│   ├── theme.rs        кольори, шрифти, скляні панелі
│   ├── window.rs       власна панель заголовка
│   ├── notice.rs       повідомлення
│   └── files.rs        діалоги Windows
├── tests               еталонні приклади для розрахунків
├── tools/map.py        перебудова шарів карти
├── assets              карти, шрифти, піктограми, архівні відповіді NASA
└── docs/images         зображення для README
```

</details>

<details>
<summary><b>Тести й перевірка коду</b></summary>

<br>

```powershell
cargo test --locked --offline
cargo fmt --check
cargo clippy --locked --offline --all-targets -- -D warnings
```

Запускайте їх після першого збирання. Тести перевіряють інтерфейс, карту, експорт CSV, розбір відповідей NASA та розрахунки за 16 еталонними прикладами з `tests/*.tsv`.

Ще чотири тести звертаються до справжніх сервісів NASA POWER і Photon. Типово їх вимкнено:

```powershell
cargo test --locked -- --ignored --test-threads=1
```

Кожен рядок TSV містить назву прикладу, пари `дата=значення` та очікуваний результат. Порожнє значення означає пропуск, а `[]` порожній результат.

</details>

<details>
<summary><b>Шари карти та їх перебудова</b></summary>

<br>

Оглядова карта складається з локальних растрових шарів 2048 × 1280 і 4096 × 2560 у проєкції Web Mercator. Кордони, дороги й річки узагальнено для цього масштабу. Карта не призначена для навігації та не показує поточну ситуацію.

Обране місце має бути в межах вбудованого контуру України, разом із Кримом. На узбережжі й біля кордону можливі невеликі похибки.

Для звичайного збирання Python не потрібен. Щоб відтворити шари:

1. Встановіть Shapely і Pillow.
2. Покладіть у теку файл geoBoundaries під назвою [`ukr.json`](https://www.geoboundaries.org/data/snapshots/1c423398df24ddf6e730b116567d2181c9782778d0459c3f3b76ca2f9f12b6bc/gbOpen/UKR/ADM1/geoBoundaries-UKR-ADM1.geojson).
3. Додайте п'ять [файлів Natural Earth](https://github.com/nvkelso/natural-earth-vector/tree/master/geojson): `ne_10m_{land,roads,rivers_lake_centerlines,lakes,admin_0_boundary_lines_land}.geojson`. Приберіть префікс `ne_10m_` і змініть розширення на `.json`.
4. Виконайте `python tools/map.py <тека>`. Параметр `--border-only` перебудує лише контур.

</details>

<img src="docs/images/legend.svg" alt="" width="100%">

## До і після

Проєкт почався в листопаді 2026 року як застосунок на C# і Windows Forms. Він уже завантажував дані NASA, порівнював два міста й рахував пропущені дні. Просто виглядав ось так:

<img src="docs/images/before.png" alt="Перша версія на Windows Forms зі стандартними елементами й пастельними панелями" width="100%">

Потім був повний редизайн у Figma й переписування на Rust.

| | Було | Стало |
|---|---|---|
| **Технології** | C#, Windows Forms | Rust, egui |
| **Місця** | Список міст | Будь-яка точка України, пошук адрес, 50 міст |
| **Показники** | Температура | Температура, опади, вітер, сонячна енергія, вологість |
| **Екрани** | Одне вікно | Explore, Analyze, Trends, Saved |
| **Вигляд** | Стандартні елементи | Темна карта під скляними панелями |

<p align="center">
  <img src="docs/images/layers.png" alt="Інтерфейс, розкладений на шари: карта, маркер і скляні панелі" width="85%">
</p>

Золотий колір завжди позначає перше місце, блакитний друге. Текст набрано шрифтом Manrope, числа JetBrains Mono.

## Автори

| Роль | Ім’я |
|---|---|
| **Ідея та код** | Tymofii Sharaburin |
| **Дизайн** | Oleg Samarsky, у співпраці з Claude (Anthropic) |

### Джерела та ліцензії

Код поширюється за [ліцензією MIT](LICENSE.txt). Дані й ресурси мають власні умови.

| Джерело | Для чого | Умови |
|---|---|---|
| [NASA POWER](https://power.larc.nasa.gov/) | Кліматичні дані | Відкриті дані |
| [OpenStreetMap](https://www.openstreetmap.org/copyright) | Карта вулиць, адреси | © OpenStreetMap contributors, ODbL. [Правила використання](https://operations.osmfoundation.org/policies/tiles/) |
| [Photon](https://github.com/komoot/photon) від komoot | Пошук адрес | Дані OpenStreetMap |
| [geoBoundaries UKR ADM1](https://www.geoboundaries.org/api/current/gbOpen/UKR/ADM1/), 2017 | Межі областей | © OpenStreetMap contributors, Wambacher, [ODbL 1.0](https://opendatacommons.org/licenses/odbl/1-0/) |
| [Natural Earth 1:10m](https://www.naturalearthdata.com/about/terms-of-use/) | Суходіл, дороги, річки, озера | Суспільне надбання |
| [GeoNames](https://download.geonames.org/export/dump/) | Координати 43 міст, назви адаптовано | [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/) |
| Manrope, Inter, JetBrains Mono | Шрифти | SIL OFL, див. `assets/*OFL.txt` |
