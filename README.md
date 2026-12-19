# Háttérkép váltó (Wallpaper Changer)

Könnyűsúlyú Windows tálcaalkalmazás, amely **csoportok és módok** szerint váltogatja a háttérképet.
A Windows beépített diavetítésével könnyen előfordul, hogy ugyanabból a filmből öt kép jön egymás után.
Itt a képeket mappákba (csoportokba) rendezed, és a program előbb **csoportot**, majd abból **képet**
választ. Így ugyanaz a csoport nem jön túl gyakran, a sorrend mégis kiszámíthatatlan marad.

- 🪶 **Minimális erőforrás:** a tálcán futó folyamat ~3 MB privát memóriát használ, és nem tölt be GUI-keretrendszert.
- 🗂️ **Módok:** pl. *Filmek-sorozatok*, *Tájképek*, plusz annyi saját, amennyi kell. A tálcamenüből egy kattintással válthatsz.
- 🎲 **Okos véletlen:**
  - az utolsó N csoport tiltva van;
  - a rég nem látott csoportok előnyt kapnak;
  - csoporton belül minden kép sorra kerül, mielőtt ismétlődne.
- ⚙️ **Részletes beállítások:** egy kis ablakban, amely bezáráskor teljesen eltűnik, és csak a tálcaikon marad.
- ⌨️ Globális gyorsbillentyűk, előző/következő kép, szüneteltetés, indítás a Windows-zal.
- 🖥️ Több monitor: ugyanaz a kép mindenhol, vagy monitoronként más.

## Telepítés

Windows 10 vagy 11 (64 bites) kell hozzá. Három lehetőség közül választhatsz:

| Mód | Mit csinálj |
|---|---|
| **Telepítő** (ajánlott) | Töltsd le a `wallpaper-changer-vX.Y.Z-setup.exe` fájlt a [legfrissebb kiadásból](https://github.com/madarlevi/wallpaper-changer/releases/latest), és futtasd. |
| **Hordozható** | Töltsd le a `wallpaper-changer-vX.Y.Z-windows-x64.zip` fájlt, csomagold ki bárhová, és indítsd el a `wallpaper-changer.exe`-t. |
| **Cargo** | `cargo install wallpaper-changer --locked` |

Első indításkor megnyílik a beállítások ablak, ahol megadhatod a mappádat.

### Telepítővel

- Nem kell hozzá rendszergazdai jog. A program a `%LOCALAPPDATA%\Programs\WallpaperChanger\` mappába települ.
- A Start menübe két parancsikon kerül: *Háttérkép váltó* és *Beállítások*.
- Frissítéshez egyszerűen futtasd az újabb telepítőt. Ez leállítja a futó példányt, és megtartja a beállításaidat.
- Eltávolítás a Windows *Alkalmazások* listájából. Ekkor a program az automatikus indítást is törli, a beállítások törlését pedig megkérdezi.

### Cargo-val

```powershell
cargo install wallpaper-changer --locked
```

- Kell hozzá Rust ≥ 1.94 és az MSVC toolchain (Visual Studio Build Tools, „Asztali fejlesztés C++ nyelven” munkaterhelés, Windows SDK-val).
- Az exe a `%USERPROFILE%\.cargo\bin\` mappába kerül, ez általában már a PATH-ban van. Indítás: `wallpaper-changer`.
- Start menü parancsikon nem készül. Ha a Windows-zal együtt akarod indítani, kapcsold be a beállítások *Általános* fülén.
- Frissítés: ugyanez a parancs újra. Előtte lépj ki a programból (`wallpaper-changer --exit`).
- Eltávolítás: előbb kapcsold ki az *Indítás a Windows-zal* opciót, aztán `cargo uninstall wallpaper-changer`.

Az ikon a tálca jobb oldalán jelenik meg, a Wi-Fi és az akkumulátor mellett (ha nem látod, a `^` nyíl alatt van).
Ha eddig a Windows diavetítését használtad, állítsd át a hátteret *Kép* típusúra
(Gépház → Személyre szabás → Háttér), különben a kettő felülírhatja egymást.

## Mappaszerkezet

Minden **mód** egy mappa, a benne lévő **almappák a csoportok**:

```text
Képek\Háttérképek\
├── Filmek-sorozatok\          ← mód: „Filmek-sorozatok”
│   ├── Avatar\                ← csoport
│   ├── Éhezők viadala\        ← csoport
│   ├── Gemma\                 ← csoport
│   └── Dűne\
│       ├── 1.png
│       └── extra\2.jpg        ← almappák képei is számítanak (kikapcsolható)
└── Tájképek\                  ← mód: „Tájképek”
    ├── Alpok\
    └── Izland\
```

A mód mappájában közvetlenül lévő képek alapértelmezésben egy közös csoportot alkotnak.
Ezt át lehet állítani úgy, hogy mindegyik külön csoport legyen, vagy a program figyelmen kívül hagyja őket.

## Hogyan választ?

1. **Csoport:** súlyozott véletlen választás az engedélyezett csoportok közül.
   - Az utolsó *N* csoport (alapértelmezés: 2) nem választható. A program ezt legfeljebb „csoportok száma − 1”-re korlátozza, így mindig marad jelölt.
   - A súly = *alap* × *saját súly* × *frissesség*:
     - az *alap* lehet egyenlő, képszám szerinti vagy a képszám gyöke;
     - a *saját súly* csoportonként állítható (1 = normál, 2 = kétszer olyan gyakran);
     - a *frissesség* annál nagyobb, minél régebben volt a csoport.
2. **Kép a csoporton belül:**
   - *Keverés* (alapértelmezés): egy megkevert „zsákból” húz, így minden kép sorra kerül, mielőtt bármelyik ismétlődne. Kör határán sem jön ugyanaz kétszer.
   - *Teljesen véletlen*: csak az azonnali ismétlést kerüli el.
   - *Ábécérendben*: sorban halad végig a képeken.

A rotáció állapota megmarad újraindítás után is.

## Beállítások

A beállításokat a tálcaikon menüjéből (**Beállítások…**) nyitod meg, vagy a program újbóli elindításával.

| Fül | Mit lehet állítani |
|---|---|
| **Módok** | aktív mód, módok hozzáadása/törlése/sorrendje, mappa tallózása, csoportok be/ki kapcsolása, csoportsúlyok (élő esély-előnézettel) |
| **Időzítés** | időköz (óra/perc/mp + gyors gombok), váltás induláskor, kézi váltás nullázza-e az időzítőt, szünet akkumulátoron és teljes képernyős alkalmazásnál, újrapróbálás késleltetése |
| **Véletlenszerűség** | csoport-ismétlés tiltása, rég nem látott csoportok előnye, csoport- és képválasztás módja, mappák kezelése, fájltípusok, rotáció újrakezdése |
| **Megjelenítés** | illesztés (kitöltés, igazítás, nyújtás, mozaik, középre, kiterjesztés), több monitor kezelése |
| **Általános** | indítás a Windows-zal, bal kattintás a tálcaikonon, értesítések, gyorsbillentyűk (alapértelmezés: `Ctrl+Alt+→` / `Ctrl+Alt+←`) |

A beállítások a `%APPDATA%\wallpaper-changer\config.toml` fájlban vannak, ez kézzel is szerkeszthető.
Az állapot (rotáció, előzmények) és a hibanapló a `%LOCALAPPDATA%\wallpaper-changer\` mappában található.
**Hordozható mód:** ha az exe mellett van egy `config.toml`, a program minden fájlt ott tárol.

## Parancssor

```text
wallpaper-changer.exe              tálcaalkalmazás indítása
wallpaper-changer.exe --settings   beállítások ablak
wallpaper-changer.exe --next       következő háttér
wallpaper-changer.exe --prev       előző háttér
wallpaper-changer.exe --pause      szüneteltetés be/ki
wallpaper-changer.exe --reload     beállítások újratöltése
wallpaper-changer.exe --exit       kilépés
```

## Fejlesztés

Rust ≥ 1.94 és MSVC toolchain szükséges.

```powershell
cargo test                          # tesztek
cargo clippy --all-targets          # lint
cargo run                           # tálcaalkalmazás
cargo run -- --settings             # beállítások ablak
```

Hasznos környezeti változók:

- `WALLPAPER_CHANGER_HOME=<mappa>`: minden fájl (config, állapot, napló) ebben a mappában lesz.
- `WALLPAPER_CHANGER_DRY_RUN=<fájl>`: a háttér beállítása helyett csak naplóz. Teszteléshez hasznos, így nem írja felül a hátteredet.

Felépítés:

| Modul | Feladat |
|---|---|
| `config`, `scan`, `selector`, `history`, `state` | platformfüggetlen logika, tesztekkel lefedve |
| `win::tray` | Win32 tálcaikon, időzítő, gyorsbillentyűk (GUI-keretrendszer nélkül) |
| `win::settings` | beállítások ablak (egui), külön folyamatként fut |
| `win::wallpaper` | `IDesktopWallpaper` (monitoronkénti képek, illesztés) |

A tálca-folyamat késleltetve tölti be (`/DELAYLOAD`) az `opengl32.dll`-t, így azt csak a beállítások ablak tölti be.
Ezért a tálca-folyamatba az OpenGL-overlay programok (pl. RivaTuner) sem épülnek be.

### Release

1. Emeld meg a verziót a `Cargo.toml`-ban (és frissítsd a `Cargo.lock`-ot), majd PR-ben merge-eld.
2. `git tag v0.2.0 && git push origin v0.2.0`

A [Release workflow](.github/workflows/release.yml) lefuttatja a teszteket, buildel, és egy új GitHub Release-be feltölti:
- a telepítőt (Inno Setup, [installer/](installer/));
- a zip-et és az exe-t;
- a SHA256 ellenőrzőösszegeket.

A telepítő helyben is elkészíthető: `cargo build --release; ./installer/build.ps1`.

## Licenc

GNU General Public License v3.0 – lásd a [LICENSE](LICENSE) fájlt.
