# F5 — Widgets 1×1 (LumaBar 1.2.30, clon)

Las 110 tarjetas se abrieron una a una en la galería real y en el popover real, con el mismo tamaño que usa la app. Los textos son los del DOM en el momento de la captura; no se rellenó ningún proveedor ni se añadieron credenciales.

- Tarjetas inventariadas y montadas: **110/110**.
- Estados visuales por tarjeta: **3** — `galeria`, `galeria-hover`, `popover` (**330** PNG).
- Distribución por categoría: System 22, Finance 16, Clocks 14, AI 11, Productivity 10, Developer 8, Apps & Files 6, Media & Audio 6, Weather 6, Analytics 4, Social 4, Stocks 3.
- Clasificación del popover: data 77, empty 28, blank 5.
- Con algún comando IPC observado al montar: **55/110**.

## Método

1. `popover_show(kind=center)` abre la galería; se enumeran sus `section[data-group]` y `[data-picker-tile]`.
2. Las tarjetas no llevan id en el DOM. Su orden coincide 1:1 con `.widget_ids.json` (110 entradas, mismo grid); el nombre visible se lee del `section[aria-label]` de la vista previa y el verbo de `aria-label` (`Add …`/`Remove …`).
3. Cada tarjeta se captura sin puntero y con `Input.dispatchMouseEvent` encima.
4. Cada widget se abre con `popover_show(kind=widget:<id>)` al tamaño observado en el barrido en vivo del 2026-11-27 (`evidencia-ui/widget-sizes.json`); el contenido ocupa exactamente ese tamaño, con 14 px de padding del shell.
5. Los comandos se leen del cable (`http://ipc.localhost/<cmd>`) mientras el widget monta, más un hook de `invoke`. Los args se guardan truncados.
6. `state`: `blank` = sin texto visible; `empty` = copy de estado vacío reconocible (Connect/No…); `skeleton` = placeholder animado; `data` = texto de datos.

## Matriz

### System (22)

| # | id | Nombre | Estado | Tamaño | Comando(s) | Texto observado |
| :-: | :--- | :--- | :--- | :--- | :--- | :--- |
| 25 | `battery` | Battery | data | 200×173 | get_battery_status | 99 Charging |
| 26 | `batteryRing` | Battery | data | 200×173 | — | 99 Charging |
| 27 | `batteryCore` | Battery | data | 200×173 | — | 99 Charging |
| 28 | `batteryDots` | Battery | data | 200×173 | get_battery_status | 99 Charging |
| 29 | `batteryGauge` | Battery | data | 200×173 | — | 99 Charging |
| 30 | `deviceBatteries` | Device batteries | data | 200×173 | — | 99 Charging |
| 31 | `tray` | Tray | empty | 450×551 | tray_icons | No tray icons yet |
| 32 | `inputLanguage` | Language | data | 450×551 | input_language_state, input_language_watch | ESN Español (España, internacional) DEU Alemán (Alemania) A… |
| 33 | `toggles` | Quick Toggles | blank | 229×105 | get_extra_toggle_states, get_radio_states, input_language_watch | — |
| 34 | `brightness` | Brightness | data | 450×551 | get_brightness | Brightness 85% |
| 35 | `theme` | Theme | blank | 108×117 | get_theme_is_light | — |
| 36 | `showDesktop` | Show Desktop | blank | 450×551 | — | — |
| 37 | `notifications` | Notifications | data | 450×551 | — | Notification Center Open the Windows notification center an… |
| 38 | `keyboard` | Keyboard | data | 450×551 | — | On-screen keyboard Open the Windows touch keyboard. Open |
| 39 | `dnd` | Do Not Disturb | data | 450×551 | get_extra_toggle_states, get_radio_states | Do Not Disturb LumaBar notifications are allowed. This does… |
| 40 | `cpuChart` | CPU | data | 268×146 | get_system_stats | CPU 8% |
| 41 | `ramChart` | RAM | data | 268×146 | get_system_stats | RAM 76% |
| 42 | `topCpu` | Top CPU | data | 450×551 | top_processes | B brave.exe 32% B brave.exe 22% P python.exe 12% |
| 43 | `topRam` | Top RAM | data | 450×551 | top_processes | B brave.exe 879 MB L lumabar.exe 680 MB E explorer.exe 625 … |
| 44 | `temps` | Temperature | data | 450×551 | get_system_stats, system_temps | Temperature °C °F CPU – Normal Running at full speed The la… |
| 45 | `networkChart` | Network Chart | data | 288×142 | get_network_speed | 2 KB/s 249 B/s |
| 46 | `wallpaperGallery` | Wallpapers | data | 450×551 | unsplash_get_access_key, unsplash_get_auto, unsplash_search | Wallpapers Change key New Nature Landscape Cozy Dark Gradie… |

### Finance (16)

| # | id | Nombre | Estado | Tamaño | Comando(s) | Texto observado |
| :-: | :--- | :--- | :--- | :--- | :--- | :--- |
| 89 | `currency` | Currency | data | 450×551 | — | 457,16 USD EUR |
| 90 | `revenueTotal` | Total Revenue | empty | 450×511 | datafast_status, revenue_status, service_status | Σ Total Revenue Every payment provider you connect, added u… |
| 91 | `revenuePolar` | Polar | data | 450×274 | revenue_status | Polar Connect a Polar organisation access token (read-only)… |
| 92 | `revenuePolarChart` | Polar Chart | data | 450×274 | — | Polar Connect a Polar organisation access token (read-only)… |
| 93 | `revenueStripe` | Stripe | empty | 450×274 | — | Stripe Connect a Stripe RESTRICTED key with read access to … |
| 94 | `revenueStripeChart` | Stripe Chart | empty | 450×274 | — | Stripe Connect a Stripe RESTRICTED key with read access to … |
| 95 | `revenueDodo` | Dodo Payments | data | 450×274 | — | Dodo Payments Connect a READ-ONLY Dodo Payments API key and… |
| 96 | `revenueDodoChart` | Dodo Payments Chart | data | 450×274 | — | Dodo Payments Connect a READ-ONLY Dodo Payments API key and… |
| 97 | `revenueShopify` | Shopify | empty | 450×363 | — | Shopify Create an app in the Shopify Dev Dashboard with the… |
| 98 | `revenueShopifyChart` | Shopify Chart | empty | 450×364 | — | Shopify Create an app in the Shopify Dev Dashboard with the… |
| 99 | `revenueLemonSqueezy` | Lemon Squeezy | data | 450×274 | — | Lemon Squeezy Create an API key in Lemon Squeezy (Settings,… |
| 100 | `revenueLemonSqueezyChart` | Lemon Squeezy Chart | data | 450×274 | — | Lemon Squeezy Create an API key in Lemon Squeezy (Settings,… |
| 101 | `revenuePaddle` | Paddle | empty | 450×274 | — | Paddle Create an API key that may read transactions (Paddle… |
| 102 | `revenuePaddleChart` | Paddle Chart | empty | 450×274 | — | Paddle Create an API key that may read transactions (Paddle… |
| 103 | `revenueGumroad` | Gumroad | empty | 450×274 | — | Gumroad Create an application in Gumroad (Settings, Advance… |
| 104 | `revenueGumroadChart` | Gumroad Chart | empty | 450×274 | — | Gumroad Create an application in Gumroad (Settings, Advance… |

### Clocks (14)

| # | id | Nombre | Estado | Tamaño | Comando(s) | Texto observado |
| :-: | :--- | :--- | :--- | :--- | :--- | :--- |
| 1 | `clock` | Clock | data | 348×164 | — | 14:50 Monday 30 November |
| 2 | `flipClock` | Flip Clock | data | 450×551 | — | 14:50 Monday 30 November |
| 3 | `clocks` | World Clocks | data | 309×234 | — | 14:50:03 Tashkent 18:50:03 UTC 13:50:03 New York 08:50:03 |
| 4 | `weekStrip` | 7 Days | data | 330×143 | get_weather | November 17° Mon 30 Tue 1 Wed 2 Thu 3 Fri 4 Sat 5 Sun 6 |
| 5 | `worldTime` | World Time | data | 250×125 | — | 08:50 New York -6h |
| 6 | `today` | Today | data | 250×125 | — | Mon, Nov 30 14:50 21° |
| 7 | `date` | Date | data | 250×125 | — | Monday November 30 |
| 8 | `dayNumber` | Day Number | data | 188×125 | — | 30 Nov |
| 9 | `analogMinimal` | Analog Minimal | blank | 182×158 | — | — |
| 10 | `segmentClock` | Segment Clock | data | 348×164 | — | 14:50 Monday 30 November |
| 11 | `clockWeather` | Clock & Weather | data | 179×93 | get_weather | 17° |
| 12 | `dayProgress` | day | data | 450×157 | — | November 30 62% |
| 13 | `monthProgress` | month | data | 450×157 | — | November 2026 100% |
| 14 | `yearProgress` | year | data | 450×157 | — | 2026 92% |

### AI (11)

| # | id | Nombre | Estado | Tamaño | Comando(s) | Texto observado |
| :-: | :--- | :--- | :--- | :--- | :--- | :--- |
| 67 | `aiLimits` | AI Limits | empty | 428×551 | ai_usage, claude_get_session, claude_local_usage, opencode_usage | AI Limits Pin two to the dock ChatGPT On dock Claude Connec… |
| 68 | `claudeUsage` | Claude | empty | 391×330 | — | Claude Connect Claude Sign in with the claude CLI on this c… |
| 69 | `claudePlan` | Claude Plan Usage | data | 309×226 | — | Session 5 min 30% Weekly Reset Thu, 15 12% Fable Reset Thu,… |
| 70 | `chatgptUsage` | ChatGPT Usage | data | 391×330 | — | ChatGPT USAGE this provider does not expose usage data thro… |
| 71 | `geminiUsage` | Gemini Usage | empty | 450×551 | — | Gemini Gemini's limits from Antigravity. Open it signed in … |
| 72 | `grokUsage` | Grok Usage | empty | 450×551 | — | Grok Your SuperGrok credits for this billing period, and on… |
| 73 | `deepseekUsage` | DeepSeek Usage | data | 450×551 | — | DeepSeek Your DeepSeek balance and what you spend - today, … |
| 74 | `glmUsage` | GLM Usage | data | 450×551 | — | GLM Your GLM Coding Plan limits - the 5-hour window and MCP… |
| 75 | `opencodeUsage` | OpenCode | data | 309×226 | opencode_usage | Session last 5h 18.2K Weekly last 7d 1.4M Sonnet most used … |
| 76 | `opencodePlan` | OpenCode Plan Usage | data | 309×226 | — | Session last 5h 18.2K Weekly last 7d 1.4M Sonnet most used … |
| 77 | `cursorUsage` | Cursor Usage | empty | 450×551 | — | Cursor Your Cursor plan this billing cycle - Auto and API u… |

### Productivity (10)

| # | id | Nombre | Estado | Tamaño | Comando(s) | Texto observado |
| :-: | :--- | :--- | :--- | :--- | :--- | :--- |
| 15 | `dayTimeline` | Day Timeline | data | 450×551 | focus_stretches, screen_time_hours, signals_events | Today Monday 30 November 9 12 15 18 21 1h 5m on the PC Othe… |
| 16 | `screenTime` | Screen Time | data | 450×551 | focus_summary, screen_time_day | Today Week Today TOTAL 1h 5m 3h 41m less than yesterday 30m… |
| 17 | `pomodoro` | Pomodoro | data | 370×499 | — | Focus 25:00 5 min break · 15 min long · every 4 sessions Fo… |
| 18 | `timer` | Timer | data | 450×551 | — | Timer 00 hr : 05 min : 00 sec Rings once, then resets 1 min… |
| 19 | `stopwatch` | Stopwatch | data | 450×551 | — | Stopwatch 0:00.0 Lap |
| 20 | `todos` | Todos | empty | 391×508 | — | Todos Nothing to do No todos yet - add one below. New todo |
| 21 | `notes` | Notes | data | 391×499 | — | Notes 2 notes Meeting notes 2m ago Discuss launch timeline … |
| 22 | `calendar` | Calendar | data | 810×561 | calendar_feeds, signals_events | November 2026 Calendars Today MON TUE WED THU FRI SAT SUN 1… |
| 23 | `gmail` | Gmail | empty | 450×551 | gmail_get_config, gmail_get_session | Gmail Set up Gmail Google asks each app to bring its own OA… |
| 24 | `whatsapp` | WhatsApp | data | 450×551 | whatsapp_state | WhatsApp From Windows notifications · stays on this PC Open… |

### Developer (8)

| # | id | Nombre | Estado | Tamaño | Comando(s) | Texto observado |
| :-: | :--- | :--- | :--- | :--- | :--- | :--- |
| 59 | `githubActivity` | GitHub | data | 309×125 | github_get_session | 5 today 23 week 🔥 12 @you GitHub Click to connect |
| 60 | `githubUnread` | GitHub | empty | 229×140 | github_fetch_overview | - Unread - not signed in |
| 61 | `githubOverview` | GitHub Overview | data | 309×140 | github_fetch_overview | Unread - PRs - Stars - |
| 62 | `leetcodeStats` | LeetCode | data | 309×131 | leetcode_fetch_stats, leetcode_get_username | 0 solved @unit_test_settings 0 Easy 0 Med 0 Hard |
| 63 | `terminal` | Commands | data | 309×149 | — | Right-click this widget, choose Commands, pick an app and g… |
| 64 | `supabaseProject` | Supabase | empty | 450×318 | service_status | Supabase Create an access token in Supabase (Account, Acces… |
| 65 | `linearIssues` | Linear | empty | 450×274 | — | Linear Create a personal API key in Linear (Settings, Secur… |
| 66 | `resendEmails` | Resend | empty | 450×274 | — | Resend Create a full-access API key in Resend (API Keys). T… |

### Apps & Files (6)

| # | id | Nombre | Estado | Tamaño | Comando(s) | Texto observado |
| :-: | :--- | :--- | :--- | :--- | :--- | :--- |
| 47 | `apps` | Remove Apps | data | 345×229 | — | Explorer Notepad Calculator Paint Terminal Settings Folders… |
| 48 | `recent` | Recently Opened | data | 450×274 | — | Recently Opened Clear C:\Users\jhons\AppData\Local\lumabar … |
| 49 | `trash` | Recycle Bin | data | 450×551 | recycle_bin_drives, recycle_bin_info | Already empty The Recycle Bin is already empty. Empty Recyc… |
| 50 | `search` | Search | data | 450×551 | file_index_open, get_app_catalog, list_windows | Try 12*8.5 100 usd to eur time in tokyo weather notepad cor… |
| 51 | `storage` | Storage | data | 391×523 | history_series, list_drives, storage_scan_cached | Storage C: E: 960.8 MB free of 457.7 GB LARGEST FOLDERS Ope… |
| 52 | `screenshotCapture` | Screenshot Capture | blank | 268×146 | — | — |

### Media & Audio (6)

| # | id | Nombre | Estado | Tamaño | Comando(s) | Texto observado |
| :-: | :--- | :--- | :--- | :--- | :--- | :--- |
| 53 | `media` | Now Playing | empty | 330×205 | get_media_state | Now Playing Nothing playing - |
| 54 | `audio` | Audio Output | data | 268×93 | get_audio_state | 38% |
| 55 | `micControl` | Microphone | data | 450×551 | get_audio_state, mic_state | Microphone Mute or deafen the microphone. The state comes f… |
| 56 | `nowPlaying` | Now Playing | data | 330×167 | get_media_state | Song Title Artist Name |
| 57 | `nowPlayingMini` | Now Playing Mini | data | 197×149 | get_media_state | Song Title |
| 58 | `nowPlayingBar` | Now Playing Bar | data | 348×125 | get_media_state | Song Title Artist Name 0:00 0:00 |

### Weather (6)

| # | id | Nombre | Estado | Tamaño | Comando(s) | Texto observado |
| :-: | :--- | :--- | :--- | :--- | :--- | :--- |
| 105 | `weather` | Weather | data | 179×93 | get_weather | 17° |
| 106 | `weatherDetails` | Weather Details | data | 259×137 | get_weather | Alicante 8 km/h 0 mm 17° |
| 107 | `todayForecast` | Today & Forecast | data | 280×114 | get_weather, get_weather_forecast | 17° Today 18° 18° 18° |
| 108 | `weatherStatus` | Weather Status | data | 200×137 | get_weather | Overcast, 17° |
| 109 | `hourly` | Hourly | data | 360×128 | get_weather, get_weather_forecast | Now 17° 01:00 12° 02:00 12° 03:00 12° 04:00 11° 05:00 11° |
| 110 | `sun` | Sun | data | 250×164 | get_weather_forecast | 07:59 17:42 |

### Analytics (4)

| # | id | Nombre | Estado | Tamaño | Comando(s) | Texto observado |
| :-: | :--- | :--- | :--- | :--- | :--- | :--- |
| 78 | `searchConsole` | Search Console | empty | 450×551 | search_console_status | Search Console Connect Search Console Google asks each app … |
| 79 | `dataFastChart` | DataFast Chart | empty | 450×551 | datafast_status | DataFast Connect DataFast Paste a website API key and the w… |
| 80 | `plausibleStats` | Plausible | empty | 450×363 | service_status | Plausible Create a Stats API key in Plausible (Account sett… |
| 81 | `dubClicks` | Dub | empty | 450×274 | — | Dub Create an API key in your Dub workspace (Settings, API … |

### Social (4)

| # | id | Nombre | Estado | Tamaño | Comando(s) | Texto observado |
| :-: | :--- | :--- | :--- | :--- | :--- | :--- |
| 82 | `xProfile` | X | data | 250×111 | x_get_session | 12K followers X Connect your account Sign in |
| 83 | `socialTikTok` | TikTok | data | 250×111 | social_accounts | 12K followers TikTok Click to connect |
| 84 | `socialYouTube` | YouTube | data | 250×111 | social_accounts | 12K subscribers YouTube Click to connect |
| 85 | `socialInstagram` | Instagram | data | 250×111 | social_accounts | 12K followers Instagram Click to connect |

### Stocks (3)

| # | id | Nombre | Estado | Tamaño | Comando(s) | Texto observado |
| :-: | :--- | :--- | :--- | :--- | :--- | :--- |
| 86 | `crypto` | Crypto | data | 410×391 | crypto_tickers | Crypto 1/3 on the dock · Binance BTC USDT 59,324.40 −0.47% … |
| 87 | `stockChart` | Stock Chart | empty | 450×551 | stocks_status | Stocks Connect your quotes Paste a free Finnhub API key and… |
| 88 | `stockWatchlist` | Stock Watchlist | empty | 450×551 | — | Stocks Connect your quotes Paste a free Finnhub API key and… |

## Comandos más usados

- `get_weather` — 7 widgets
- `get_media_state` — 4 widgets
- `get_system_stats` — 3 widgets
- `service_status` — 3 widgets
- `social_accounts` — 3 widgets
- `get_weather_forecast` — 3 widgets
- `signals_events` — 2 widgets
- `get_battery_status` — 2 widgets
- `input_language_watch` — 2 widgets
- `get_extra_toggle_states` — 2 widgets
- `get_radio_states` — 2 widgets
- `top_processes` — 2 widgets
- `get_audio_state` — 2 widgets
- `github_fetch_overview` — 2 widgets
- `opencode_usage` — 2 widgets
- `datafast_status` — 2 widgets
- `revenue_status` — 2 widgets
- `focus_stretches` — 1 widgets
- `screen_time_hours` — 1 widgets
- `focus_summary` — 1 widgets

## Hallazgos

- Sin texto visible (`blank`): 5 — `analogMinimal`, `toggles`, `theme`, `showDesktop`, `screenshotCapture`.
- Estado vacío reconocible (`empty`): 28 — `todos`, `gmail`, `tray`, `media`, `githubUnread`, `supabaseProject`, `linearIssues`, `resendEmails`, `aiLimits`, `claudeUsage`, `geminiUsage`, `grokUsage`, `cursorUsage`, `searchConsole`, `dataFastChart`, `plausibleStats`, `dubClicks`, `stockChart`, `stockWatchlist`, `revenueTotal`, `revenueStripe`, `revenueStripeChart`, `revenueShopify`, `revenueShopifyChart`, `revenuePaddle`, `revenuePaddleChart`, `revenueGumroad`, `revenueGumroadChart`.
- Sin comando al montar: 55 widgets (estado local o puramente frontend; no se les atribuye un comando que no se observó).
- El hover de la tarjeta cambia píxeles en **105/110**; 5 no tienen estilo hover propio (captura idéntica, sin retocar): `analogMinimal`, `batteryDots`, `theme`, `grokUsage`, `opencodePlan`.

## Límites

- No se configuraron credenciales de terceros: Gmail, GitHub, Stripe, etc. muestran el estado vacío real de la app, no datos inventados.
- El tamaño de ventana de cada widget viene del barrido en vivo previo (misma versión del clon); el tamaño interior se midió de nuevo aquí.
- Las capturas viven en `E:/PROYECTS/lumabar/evidencia-ui/f5/`; el CSV guarda ruta y SHA-256. `python scripts/forensics/widgets_matrix.py --verify` las revalida.

## Evidencia

- `docs/forense/widgets-1.2.30.csv` — 110 filas.
- `evidencia-ui/f5/gallery/*.png` y `evidencia-ui/f5/popover/*.png` — 330 capturas.
- `evidencia-ui/f5/manifest.json` — 110 widgets, 110 esperados.

_Generado desde el CSV por `widgets_report.py`; sha256 del CSV: `27a2151b5f630817b3fec5293f39816da118c9c3c237e170e4395a981aee12b2`._
