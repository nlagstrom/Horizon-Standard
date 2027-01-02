<div align="center">
<img src="assets/horizon.svg" width="78" alt="">

# Horizon

[English](README.md) · Svenska

Ett kompakt aktivitetsfält med glaseffekt för Windows 11 x64, byggt i Rust.

**[Hämta Horizon 0.5.5 (osignerad testversion)](https://github.com/nlagstrom/Horizon-Standard/releases/download/v0.5.5/Horizon-Setup.exe)** · **[Stabil version för Windows](https://github.com/nlagstrom/Horizon-Standard/releases/latest/download/Horizon-Standard-Setup.exe)** · [Ladda ner demo · engelska, 38 s](https://github.com/nlagstrom/Horizon-Standard/releases/download/v0.5.2/Horizon-Standard-0.5.2-Reddit-EN.mp4) · [Versionsnyheter](https://github.com/nlagstrom/Horizon-Standard/releases/tag/v0.5.5)

[Code signing policy](SIGNING.md) · [Integritet](PRIVACY.md) · [MIT](LICENSE)

</div>

https://github.com/user-attachments/assets/441f0b66-4432-4553-9581-a0eb598a472d

## Horizon 0.5.5 · Testversion

Horizon Standard heter nu **Horizon**. Du kan uppdatera direkt och behålla dina inställningar och favoriter.

- Dra favoriterna dit du vill, använd pilarna eller sortera A–Ö. Dockan följer samma ordning.
- Rulla över högtalaren eller mediekortet för att ändra volymen med två procentenheter per steg.
- Högerklicka på en app för snabbval, till exempel privata fönster i webbläsare som stöds.
- Klicka på × för att stänga ett fönster normalt. **Avsluta aktivitet** avslutar processen direkt utan bekräftelse. Osparat arbete i dess fönster kan gå förlorat.

[Hämta installationsfilen för 0.5.5 (osignerad)](https://github.com/nlagstrom/Horizon-Standard/releases/download/v0.5.5/Horizon-Setup.exe)

Högerklicka på fältet och slå på **Docka** i Inställningar. Klicka på de fyra rutorna mellan Sök och Öppna fönster för att visa eller dölja dockan. För pekaren över ikonerna för att förstora dem. Klicka för att starta eller visa en app, klicka igen för att minimera och en gång till för att återställa. Fäst appar med stjärnan i Start. Dockan visar upp till 12 favoriter, även appar från Microsoft Store.

[Hämta osignerad testversion och Horizon Agent](https://github.com/nlagstrom/Horizon-Standard/releases/tag/v0.5.5) · [Serverguide](Servers.txt)

Högerklicka och välj **Moduler**. Välj vilka knappar som syns, koppla lokala appar och spara egna HTTPS-länkar. Lägg till upp till sex egna SSH-profiler för Linux, även via befintlig WireGuard. Serverpanelen är avstängd från början. Agenten öppnar ingen ny port.

![Moduler med exempeldata](assets/modules-sv.png)

![Horizon med systemöversikt](assets/settings-sv.png)

Sök efter appar, fäst favoriter och växla mellan fönster med förhandsvisning. Klicka på klockan för kalender och väder. Bilderna och den ljudlösa visningen använder exempeldata.

## Kom igång

1. Avsluta Horizon före en uppdatering. Kör installationsfilen och välj svenska eller engelska. Automatisk start vid inloggning är förvald och kan väljas bort.
2. För pekaren till mitten av skärmens nederkant. Högerklicka för inställningar. Auto väljer svenska på svenska Windows och annars engelska. Du kan själv välja språk när som helst.
3. Välj höjd (20–72 px) oberoende av längden. Använd Ctrl + mushjulet över en panel för att skala alla sju panelerna tillsammans (60–100 %). Startmenyn och aktivitetsfältet behåller sina mått.

**Tillbaka till Windows** — Horizon döljer huvudskärmens aktivitetsfält som standard. Tryck **Ctrl+Alt+F11** för att visa det igen. Windows-tangenten öppnar fortfarande Start. En hjälpprocess återställer aktivitetsfältet om Horizon avslutas oväntat. Starta `HorizonStandard.exe --try` för att prova båda samtidigt.

## Integritet och uppdateringar

Inget konto behövs. Inställningar sparas i `%LOCALAPPDATA%\Horizon Standard\val.json`. Horizon söker dagligen efter nya stabila versioner på GitHub. Du kan stänga av kontrollen och väljer själv när du vill ladda ner och installera. Frivilligt väder skickar ort för sökning och koordinater för prognosen till [Open-Meteo](https://open-meteo.com/) med ortsdata från GeoNames.

Installationsfilen är osignerad. Jämför resultatet från `Get-FileHash .\Horizon-Setup.exe` med SHA-256-filen på versionssidan.

[Manual](Manual.sv.txt) · [Rapportera fel](https://github.com/nlagstrom/Horizon-Standard/issues/new?template=bug_report.yml) · [Föreslå en funktion](https://github.com/nlagstrom/Horizon-Standard/issues/new?template=feature_request.yml)

## Bygge

Använd Rust stable x86_64-pc-windows-gnu, w64devkit med windres och NSIS 3.13 med svenska språkfiler. Cargo.lock låser Rust-beroenden. Kör i PowerShell i källkodsmappen med verktygen tillgängliga i PATH.

    $env:RUSTFLAGS = "-C link-self-contained=yes --remap-path-prefix=$HOME=USER"
    cargo build --release --locked
    $bin = (Resolve-Path target/release/horizon-standard.exe).Path
    New-Item -ItemType Directory -Force ../outputs | Out-Null
    $guard = (Resolve-Path target/release/horizon-standard-guard.exe).Path
    makensis /INPUTCHARSET UTF8 "/DBIN=$bin" "/DGUARD=$guard" setup.nsi

Om CARGO_TARGET_DIR anges, ersätt target med den sökvägen. Vid mellanslag i lokala sökvägar kan Cargo-flaggor i stället anges via CARGO_ENCODED_RUSTFLAGS. Kontrollera personliga sökvägar efter varje nytt bygge.

## Test

Starta programmet med --check i en skrivbar arbetsmapp och invänta avslut. Kontrollera exitkod 0 och diagnostic.txt. Lägg till --weather-test för att även testa uppslagning av Berlin via Open-Meteo. --render skapar BMP-bilder för lokal kontroll. Diagnostik och bilder ska inte distribueras.
