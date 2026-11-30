# F4 — Ajustes 1×1 (LumaBar 1.2.30, clon)

Medición en vivo sobre la ventana `settings` del clon, a 720×520 px CSS (DPR 1,3375), vía DevTools de WebView2. No se usó ninguna lista previa: los controles se enumeraron del DOM y se accionaron con eventos de ratón reales.

- Controles interactivos medidos: **49** (40 de valor + 9 de acción).
- Distribución real: Dock 26, Appearance 3, Automations 13, Sounds 1, General 6.
- Capturas: **147** PNG (3 por control: `reposo`, `hover`, `cambio`). El hover cambia píxeles en **9/49**; en el resto el control no define estilo hover y la captura coincide bit a bit con reposo (se conserva como prueba, no se retoca).
- Restauración inmediata verificada: **40/40** controles de valor. El resto son acciones y no se ejecutaron.
- Valores por defecto observados con el store vacío: **35/49**.

> **Corrección al plan:** el plan estimaba 39 controles (29 Dock, 4 Appearance, 4 General, 1 Automations, 1 Sounds). El DOM real expone 49: 26 / 3 / 13 / 1 / 6. La cifra se corrige aquí con la medición, no se ajusta la medición a la cifra.

## Método

1. `popover_show(kind=settings)` abre el panel; cada sección se recorre por su botón.
2. Cada control se identifica por etiqueta + tipo; las opciones se leen de `role=radio/switch`, `input[type=range]` y botones sin rol.
3. Estado `reposo`: puntero fuera del panel. `hover`: `Input.dispatchMouseEvent` real sobre el control. `cambio`: clic real (switch/opción), `input+change` nativos en el mismo rango (sliders) o foco de teclado en acciones que no deben ejecutarse.
4. El mapeo a store es empírico: se compara `localStorage` antes/después y se registran las rutas JSON que cambiaron.
5. Los comandos se leen del cable: peticiones `http://ipc.localhost/<cmd>` capturadas con `Network.requestWillBeSent`, más un hook de `invoke` como respaldo.
6. Los defaults se obtienen retirando **una** clave de store, recargando y leyendo el valor al que cae la UI; luego se restaura la clave.
7. El estado inicial de `localStorage` se guarda y se compara al final; si un control que mueve el dock se traga su clic de restauración, se reescribe la clave original y se recarga (anotado en la fila).

## Matriz

### Dock (26)

| # | Control | Tipo | Default | Al abrir | Store / ruta | Comando / evento | 3 estados | Restaurado |
| :-: | :--- | :--- | :--- | :--- | :--- | :--- | :-: | :-: |
| 1 | Size | range | "0.75" | "0.75" | `ww-dock-size`<br>`ww-dock-size:state.size` | evento `dock-size-changed` | 3/3 | true |
| 2 | Spacing | range | "1" | "1.5" | `ww-dock-size`<br>`ww-dock-size:state.gap` | evento `dock-gap-changed` | 3/3 | true |
| 3 | Padding | range | "1" | "1" | `ww-dock-size`<br>`ww-dock-size:state.padY` | evento `dock-pad-changed` | 3/3 | true |
| 4 | Corner radius | range | "17.6" | "17.6" | `ww-dock-size`<br>`ww-dock-size:state.radius` | evento `dock-radius-changed` | 3/3 | true |
| 5 | Full width | switch | false | false | `ww-dock-size`<br>`ww-dock-size:state.fullWidth` | evento `dock-full-width-changed` | 3/3 | true |
| 6 | Names on hover | switch | true | true | `ww-dock-labels`<br>`ww-dock-labels:state.shown` | evento `dock-labels-changed` | 3/3 | true |
| 7 | Window previews | switch | true | true | `ww-dock-labels`<br>`ww-dock-labels:state.previews` | evento `dock-labels-changed` | 3/3 | true |
| 8 | Group windows | switch | true | true | `ww-dock-labels`<br>`ww-dock-labels:state.groupWindows` | evento `dock-labels-changed` | 3/3 | true |
| 9 | Start button | switch | true | true | `ww-dock-labels`<br>`ww-dock-labels:state.startButton` | evento `dock-labels-changed` | 3/3 | true |
| 10 | Profile switcher | switch | true | true | `ww-dock-labels`<br>`ww-dock-labels:state.profileSwitcher` | evento `dock-labels-changed` | 3/3 | true |
| 11 | Switcher size | choice | 3 | 3 | `ww-dock-labels`<br>`ww-dock-labels:state.pillSize` | evento `dock-labels-changed` | 3/3 | true |
| 12 | Switcher position | choice | 1 | 1 | `ww-dock-labels`<br>`ww-dock-labels:state.pillAlign` | evento `dock-labels-changed` | 3/3 | true |
| 13 | App cards | switch | true | true | `ww-dock-labels`<br>`ww-dock-labels:state.appCards` | evento `dock-labels-changed` | 3/3 | true |
| 14 | App badges | switch | true | true | `ww-dock-labels`<br>`ww-dock-labels:state.badges` | evento `dock-labels-changed` | 3/3 | true |
| 15 | App icons | choice | 2 | 2 | `ww-dock-labels`<br>`ww-dock-labels:state.appIconPx` | evento `dock-labels-changed` | 3/3 | true |
| 16 | Open indicator | choice | 0 | 0 | `ww-dock-labels`<br>`ww-dock-labels:state.openDot` | evento `dock-labels-changed` | 3/3 | true |
| 17 | Magnification | switch | false | false | `ww-dock-labels`<br>`ww-dock-labels:state.magnify` | evento `dock-labels-changed` | 3/3 | true |
| 18 | Auto-hide | switch | false | true | `ww-dock-autohide`<br>`ww-dock-autohide:state.enabled` | evento `dock-autohide-changed` | 3/3 | true |
| 19 | Show on desktop | switch | no obs. | false | `ww-dock-autohide`<br>`ww-dock-autohide:state.smart` | evento `dock-smart-hide-changed` | 3/3 | true |
| 20 | Lock dock | switch | false | false | `ww-dock-lock`<br>`ww-dock-lock:state.locked` | evento `dock-lock-changed` | 3/3 | true |
| 21 | Clock | choice | 0 | 0 | `ww-locale`<br>`ww-locale:state.hour12` | evento `locale-changed` | 3/3 | true |
| 22 | Launch at startup | switch | no obs. | false | `—` | set_autostart | 3/3 | true |
| 23 | To-do shortcut (Alt+T) | switch | true | true | `ww-hotkeys`<br>`ww-hotkeys:state.bindings.todos` | evento `hotkeys-changed` | 3/3 | true |
| 24 | Position | choice | 0 | 0 | `dock_edge`<br>`dock_edge:<raw>` | evento `dock-edge-changed` | 3/3 | true |
| 25 | Windows taskbar | choice | 0 | 0 | `ww-taskbar-mode`<br>`ww-taskbar-mode:state.mode` | claude_local_usage, leetcode_fetch_stats, list_windows, set_taskbar_mode | 3/3 | true |
| 26 | Close dock | action | — | null | `—` | — | 3/3 | n/a |

### Appearance (3)

| # | Control | Tipo | Default | Al abrir | Store / ruta | Comando / evento | 3 estados | Restaurado |
| :-: | :--- | :--- | :--- | :--- | :--- | :--- | :-: | :-: |
| 1 | Theme | choice | 1 | 3 | `ww-bar-style`<br>`ww-bar-style:state.style` | evento `bar-style-changed` | 3/3 | true |
| 2 | Accent | choice | 0 | 0 | `ww-accent`<br>`ww-accent:state.accent` | evento `accent-changed` | 3/3 | true |
| 3 | Keep in recordings | switch | no obs. | false | `ww-bar-style`<br>`ww-bar-style:state.keepInRecordings` | glass_set_recording_mode | 3/3 | true |

### Automations (13)

| # | Control | Tipo | Default | Al abrir | Store / ruta | Comando / evento | 3 estados | Restaurado |
| :-: | :--- | :--- | :--- | :--- | :--- | :--- | :-: | :-: |
| 1 | Subscription reminders Before an AI plan renews… | switch | true | true | `ww-automations`<br>`ww-automations:state.enabled.subscriptions` | evento `automations-changed` | 3/3 | true |
| 2 | Meeting mode Rain heads-up; at 5 min music paus… | switch | true | true | `ww-automations`<br>`ww-automations:state.enabled.meetings` | evento `automations-changed` | 3/3 | true |
| 3 | AI fallback Which AI has room, and when a limit… | switch | true | true | `ww-automations`<br>`ww-automations:state.enabled.aiFallback` | evento `automations-changed` | 3/3 | true |
| 4 | Focus music Pomodoro breaks pause the music, fo… | switch | true | true | `ww-automations`<br>`ww-automations:state.enabled.focusMusic` | evento `automations-changed` | 3/3 | true |
| 5 | Work inbox New review requests and Linear issue… | switch | true | true | `ww-automations`<br>`ww-automations:state.enabled.inbox` | evento `automations-changed` | 3/3 | true |
| 6 | Milestones $1k in 30 days, followers, streaks, … | switch | true | true | `ww-automations`<br>`ww-automations:state.enabled.milestones` | evento `automations-changed` | 3/3 | true |
| 7 | Health alerts Resend, Supabase, CPU past 90 °C,… | switch | true | true | `ww-automations`<br>`ww-automations:state.enabled.health` | evento `automations-changed` | 3/3 | true |
| 8 | Sunset dark mode Dark theme at sunset, light at… | switch | false | false | `ww-automations`<br>`ww-automations:state.enabled.sunset` | evento `automations-changed` | 3/3 | true |
| 9 | Quiet hours | switch | true | true | `ww-automations`<br>`ww-automations:state.quiet.on` | evento `automations-changed` | 3/3 | true |
| 10 | Earlier | action | — | null | `—` | — | 3/3 | n/a |
| 11 | Later | action | — | null | `—` | — | 3/3 | n/a |
| 12 | Earlier | action | — | null | `—` | — | 3/3 | n/a |
| 13 | Later | action | — | null | `—` | — | 3/3 | n/a |

### Sounds (1)

| # | Control | Tipo | Default | Al abrir | Store / ruta | Comando / evento | 3 estados | Restaurado |
| :-: | :--- | :--- | :--- | :--- | :--- | :--- | :-: | :-: |
| 1 | Alert sound | switch | no obs. | true | `—` | set_sound_settings | 3/3 | true |

### General (6)

| # | Control | Tipo | Default | Al abrir | Store / ruta | Comando / evento | 3 estados | Restaurado |
| :-: | :--- | :--- | :--- | :--- | :--- | :--- | :-: | :-: |
| 1 | Deactivate | action | — | null | `—` | — | 3/3 | n/a |
| 2 | Search shortcut ( Alt+Space ) | switch | true | true | `ww-hotkeys`<br>`ww-hotkeys:state.bindings.search` | evento `hotkeys-changed` | 3/3 | true |
| 3 | Find files and folders | switch | no obs. | true | `—` | file_index_set_enabled, file_index_status | 3/3 | true |
| 4 | Rebuild | action | — | null | `—` | — | 3/3 | n/a |
| 5 | Add folder… | action | — | null | `—` | — | 3/3 | n/a |
| 6 | Clear | action | — | null | `—` | — | 3/3 | n/a |

## Comandos observados

- `claude_local_usage` — dock-25
- `file_index_set_enabled` — general-03
- `file_index_status` — general-03
- `glass_set_recording_mode` — appearance-03
- `leetcode_fetch_stats` — dock-25
- `list_windows` — dock-25
- `set_autostart` — dock-22
- `set_sound_settings` — sounds-01
- `set_taskbar_mode` — dock-25

## Eventos de barra observados

`accent-changed`, `automations-changed`, `bar-style-changed`, `dock-autohide-changed`, `dock-edge-changed`, `dock-full-width-changed`, `dock-gap-changed`, `dock-labels-changed`, `dock-lock-changed`, `dock-pad-changed`, `dock-radius-changed`, `dock-size-changed`, `dock-smart-hide-changed`, `hotkeys-changed`, `locale-changed`

Los controles puramente frontend no llaman a Rust: publican un evento `plugin:event|emit` que la barra consume (`dock-size-changed`, `dock-gap-changed`, etc.) y persisten en `localStorage`.

## Límites de esta medición

- Solo se ejecutaron acciones reversibles. `Close dock`, `Deactivate`, `Rebuild`, `Add folder`, `Clear` y los pasos de hora (`Earlier`/`Later`) se capturaron en foco, no se accionaron; su tercer estado es el anillo de foco.
- Los controles cuyo valor vive en el backend (`Launch at startup`, `Alert sound`, `Find files and folders`) no tienen default de store: se marca su origen como `estado backend (no reiniciado)`.
- El panel se abre a 720×520; no se probaron otros tamaños ni escalas.
- Las capturas viven fuera del repo, en `E:/PROYECTS/lumabar/evidencia-ui/f4/shots`; el CSV guarda ruta y SHA-256. `python scripts/forensics/settings_matrix.py --verify` las revalida.

## Evidencia

- `docs/forense/settings-1.2.30.csv` — 49 filas, 21 columnas.
- `evidencia-ui/f4/localstorage-before.json` / `localstorage-after.json` — estado del store antes y después; restauración idéntica (reparada: False).
- `evidencia-ui/f4/shots/*.png` — 147 capturas con hash en el CSV.

_Generado desde el CSV por `settings_report.py`; sha256 del CSV: `3b103ce5ec8bcc47e820a98ea9f16e95f82fae70ea5868316ee16e967bb78106`._
