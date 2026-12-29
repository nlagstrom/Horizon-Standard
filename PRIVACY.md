# Horizon Standard privacy policy / Integritetspolicy

Horizon Standard runs without an account. It reads local app shortcuts, window titles and thumbnails, system counters and media information to display them on your PC. Horizon does not upload those items or send analytics. Preferences, favorites and any chosen city stay in %LOCALAPPDATA%\Horizon Standard\val.json. The update cache is release.json. Preferences remain after uninstall and can be removed by deleting val.json.

- The default daily version check requests this project's latest public release from api.github.com. Disable it in Settings. Downloads are manual.
- Weather is off until you enter a city. Open-Meteo receives the place name and language for lookup and the resulting coordinates for forecasts. Requests repeat about every 20 minutes. Turn off weather to clear the saved city.
- Both providers receive standard connection information including your IP address and the Horizon Standard user agent. See [GitHub privacy](https://docs.github.com/en/site-policy/privacy-policies/github-general-privacy-statement) and [Open-Meteo privacy](https://open-meteo.com/en/terms#privacy). Opening external links uses your browser.
- Starting with 0.4.1, select Offline during installation to disable both services and clear the saved city on the next normal launch. You can enable each independently later.

## Svenska

Programmet kräver inget konto. Genvägar, fönstertitlar, förhandsvisningar, systemvärden och medieuppgifter visas lokalt. Horizon skickar inte dessa uppgifter eller användarstatistik. Inställningar, favoriter och vald ort sparas i val.json i mappen ovan. Filen ligger kvar efter avinstallation och kan raderas manuellt.

GitHub får som standard en daglig versionsfråga. Kontrollen kan stängas av i inställningarna. Om du väljer väder får Open-Meteo ort och språk för sökning samt koordinater för prognosen ungefär var tjugonde minut. Stäng av vädret för att rensa orten. Båda tjänsterna får IP-adress och programmets klientidentifierare. Se leverantörernas policyer ovan. Länkar öppnas i din webbläsare.

Från 0.4.1 kan du välja Offline vid installationen. Vid nästa vanliga start stängs båda tjänsterna av och väderorten rensas. Du kan aktivera dem separat igen.

## Optional modules from 0.5.0 / Valfria moduler från 0.5.0

Start shortcut paths, SSH aliases and custom URLs are stored locally in val.json. Never include secrets in URLs. Links open in the default browser on request. Enabled SSH profiles use Windows OpenSSH and its local configuration to contact the chosen servers roughly every 30, 60 or 90 seconds. Server logs can record the account, address and connection time. Snapshots stay in app memory. No SSH key or password is stored by Horizon. Site checks run from the Linux host and send a HEAD request to the configured websites. The agent queries the configured Prometheus address. Explicit --check-server diagnostics write aggregate metrics locally to server-check.json. Offline setup pauses all server profiles. Active requests may finish after a module is switched off.

Genvägar, SSH-alias och länkar sparas lokalt i val.json. Skriv aldrig hemligheter i länkar. Länkar öppnas på begäran i webbläsaren. Windows OpenSSH ansluter till de valda servrarna ungefär var 30:e, 60:e eller 90:e sekund. Konto, adress och tid kan loggas på servern. Mätvärden hålls i minnet. Horizon sparar inga SSH-nycklar eller lösenord. Webbkontroller skickar HEAD från servern till valda webbplatser. Agenten frågar vald Prometheus-adress. Det manuella testet --check-server sparar sammanställda mätvärden lokalt i server-check.json. Offlinevalet pausar serverprofilerna. Pågående anrop kan avslutas efter avstängning.
