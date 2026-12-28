# Horizon Standard

Ett smalt, svenskspråkigt aktivitetsfält för Windows 11 x64, byggt i Rust. Sök program, växla mellan fönster och styr musik och ljud. Fältet visar CPU, grafik, minne och klocka. Väder är valfritt.

## Kom igång

1. Hämta **Horizon-Standard-Setup.exe** från [Releases](https://github.com/nlagstrom/Horizon-Standard/releases/latest). Installationsfilen är osignerad. Jämför gärna SHA-256 med kontrollsumman i releasen.
2. Installera för ditt Windows-konto. Autostart är förvald och kan väljas bort.
3. För musen till mitten av nederkanten för att visa fältet. Högerklicka för inställningar.

**Tillbaka till Windows** — Tryck Ctrl+Alt+F11 eller avsluta Horizon. Windows-tangenten öppnar Start även när fältet är dolt. En separat process återställer aktivitetsfältet vid en krasch. Om båda processerna avslutas samtidigt kan du söka efter ”Horizon Standard – återställ Windows aktivitetsfält” i Start.

Kör `HorizonStandard.exe --try` för att prova med Windows aktivitetsfält kvar. [Manualen](Manual.txt) beskriver samtliga inställningar och avinstallation.

## Nytt i 0.3.3

- Justera fältets höjd från 20 till 72 px i steg om en pixel.
- Ändra de sju panelernas gemensamma storlek med Ctrl och mushjulet. Startmenyn behåller sin storlek.
- Välj det aktiva fönstret i Öppna fönster för att minimera det.

## Integritet

Inställningar och favoriter sparas i användarens lokala Windows-profil. Om du aktiverar väder skickas orten till Open-Meteos geokodningstjänst och koordinaterna till prognostjänsten. Lämna orten tom för att avstå. Ingen separat inloggning behövs.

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

## Innehåll

Installationspaketet består av programfilen, återställningsprocessen horizon-standard-guard.exe, manual, licenstexter och avinstalleraren som skapas av NSIS. Det använder användarens egen lokala Windows-profil och har ingen automatisk uppdateringstjänst. Startmeny, aktiva fönster, favoriter och enhetsvärden hämtas på den dator som kör programmet. Väder är frivilligt. Den här versionen har inga förinställda konton eller orter.
