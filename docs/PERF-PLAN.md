# План оптимизации производительности и ОЗУ Kvarts

Базовая точка (см. [PERF.md](PERF.md)):
- 5 процессов Quickshell: **~816.7 MiB PSS** (`wallpaper` 303.8, `panel` 242.2, `launcher` 139.5, `aux` 72.7, `polkit` 58.5)
- 10 Rust-демонов: **~116 MiB RSS** (`wmd` 37.3, `searchd` 15.2, `configd` 11.2, `filed` 9.7, `netd` 8.5, `notifyd` 8.2, `sessiond` 6.9, `shelld` 6.6, `authd` 5.7, `clipd` 3.8)
- Остаточные пробуждения на простое: `configd` 7/с, `netd` 6/с, `shelld` 5.2/с, `sessiond` 2.2/с, `wmd`/Quickshell 30–500/с

> Примечание: `panic = "unwind"` в `Cargo.toml` сохраняем намеренно (см. комментарий в `Cargo.toml`).

---

## Фаза 1 — Быстрые правки (максимальный эффект при минимальном риске)

### 1A. Rust-демоны, IPC и systemd
- [x] **Топология потоков Tokio и аллокатор glibc:**
  - Переведены `kvarts-authd`, `kvarts-clipd`, `kvarts-configd`, `kvarts-filed`, `kvarts-netd`, `kvarts-notifyd`, `kvarts-searchd`, `kvarts-sessiond`, `kvarts-shelld` на `current_thread`.
  - Переведён `kvarts-wmd` на `multi_thread` с `worker_threads = 2`.
  - Добавлены `MALLOC_ARENA_MAX=1`/`2` и `MALLOC_TRIM_THRESHOLD_=65536` во все юниты демонов (`authd`, `configd`, `netd`, `notifyd`, `sessiond`, `shelld`, `clipd`, `searchd`, `wmd`, `recordd`).
- [x] **`kvarts-ipc`: убрать `stat()` + глубокое клонирование `BTreeMap` в `grants::may()` и уважать `alive::probing()`:**
  - В `crates/kvarts-ipc/src/grants.rs` кешируется `Arc<Grants>` по mtime без клонирования `BTreeMap`. `stat()` остался на каждом вызове: с троттлингом 250 мс отозванное право действовало бы ещё четверть секунды.
  - В `kvarts-configd`, `kvarts-notifyd`, `kvarts-wmd`, `kvarts-clipd` в `snapshot()` добавлен быстрый путь `kvarts_ipc::alive::probing()`.
- [x] **Фоновые пробуждения и пики в `kvarts-wmd`:**
  - `lamp.rs`: не просыпается каждую 1 с, если все окна из `st.want` уже подтверждены в `st.sent`.
  - `reopen.rs`: питается от `config.sock` (`hide.rs`) и спит на `Notify` при `session.reopen == "off"`.
  - `hide.rs`: хранит `Arc<Lists>` вместо клонирования `Lists` на каждый `Upsert`, и не клонирует `CHOSEN` в `judge()`.
  - `portal.rs` + `thumbs.rs`: in-place `convert_owned` и `save_full_owned` в `spawn_blocking` + `malloc_trim(0)` после скриншотов.
  - `main.rs`: `rebrand_slot_window` кешируется по `pid` (до 128 записей).
- [x] **Фоновые пробуждения и лишний I/O в `kvarts-clipd`, `kvarts-shelld`, `kvarts-sessiond`, `kvarts-recordd`, `kvarts-spectrum`:**
  - `kvarts-clipd`: заменён вечный 250 мс цикл `try_wait()` на `tokio::process::Command` + `select!`; добавлен `pinned_dirty`; `put_on_clipboard`/`save_pinned`/`forget` вынесены в `spawn_blocking`; закреплённое не удаляется никогда, поэтому лимита на закреплённые изображения нет.
  - `kvarts-shelld`: использует `from.slot` вместо чтения `/proc/{pid}/cgroup` на каждый 2 с `Alive`; хранит только извлечённую таблицу слотов вместо всего JSON `configd`.
  - `kvarts-sessiond`: `tr()` кеширует `i18n.json` по mtime; `night_tick` спит, когда `mode != "custom"` или выключен; `--notify` остался на всех трёх записях `kwriteconfig6`: без него программы KDE не узнают о части ключей.
  - `kvarts-recordd`: убрано клонирование `Screens` (`HashMap`) на каждое оконное событие в `watch.rs`.
  - `kvarts-spectrum`: проверка тишины (`peak < 1e-4 && was_silent`) перенесена **до** FFT; кольцевой буфер + переиспользование `[f32; FFT]` без 90 аллокаций/с.

### 1B. Quickshell, QML и виджеты
- [x] **Убрать бесконечную 60–240 FPS перерисовку панели и обоев при воспроизведении музыки:**
  - `CoverArt.qml`: заменён двойной FBO (`layer.enabled` + `MultiEffect` + `Cut` mask) на zero-FBO `Picture.qml` (`picture.frag`; кеш картинок оставлен, иначе обложка мигает); анимация полосок проверяет `Window.visibility !== Window.Hidden`.
  - `Player.qml`: полоски в панели анимируются только при ховере (`bars: !root.vertical && cardArea.hovered`); скрытые `CoverArt` не грузят обложку.
  - `GlassPlate.qml`: кеширует последние `(x, y, w, h, r1..r8)` и не переписывает `Region` без изменений.
- [x] **Исправить `ShaderEffectSource` обоев (`live: false`):**
  - `shell/kvarts/modules/Wallpaper.qml`: `live` включается только на время перехода/параллакса, в статике `live: false` + `refreshGlass()`.
  - `PictureChange.qml` и `PaperPlane.qml`: добавлен `stillTo: true` для статичных обоев.
- [x] **Исправить перекрытие (`covered`) и холостой поллинг в виджетах:**
  - `packages/widgets/player/Main.qml`: добавлен `covered`, прокинут в `MediaWatch` и `CoverArt`.
  - `packages/widgets/system/Main.qml` и `traffic/Main.qml`: `SystemLoad.watch()`/`unwatch()` привязаны к `visible && !covered && !preview`.
  - `packages/widgets/soundbar/Main.qml`: `Connections` использует `enabled: !root.quiet`; переиспользуются scratch-массивы в `step()`/`push()`.
  - Виджеты `clock`, `timer`, `world`, `day`, `calendar`, `date`, `countdown`, `counter`, `habits`, `week`, `year`: добавлен `covered`, таймеры остановлены при перекрытии и не триггерят пересборку без смены отображаемой единицы (`habits.sample` не строится вне `preview`). У `clock` и `day` вместо таймера `SystemClock`, чтобы время не отставало.
- [x] **Убрать 110–660 MiB удержание VRAM в `overview` и жадную загрузку `aux`-попапов:**
  - `packages/overview/kvarts/Main.qml`: `items` возвращает `[]` при `!win.visible`; добавлены `sourceSize` и `cache: false`.
  - `packages/shortcuts/kvarts/Main.qml`: `laid` возвращает `[]` при `!win.visible` + бинарный поиск высоты колонок вместо линейного.
  - `packages/recorder/kvarts/Main.qml`: тело карточки обёрнуто в `Loader { active: win.visible }`.
  - `packages/clipboard/kvarts/Main.qml`: `shown` возвращает `[]` при `!win.visible`.
  - `packages/shelves/kvarts/Main.qml`: гейт картинок/модели на `win.visible`, `cache: false`, фиксированный `sourceSize` 64×64 для иконок, вынесенный `chosenItems`.
  - `packages/widgets/photo/Main.qml`: без изменений. Ограничение `sourceSize` по обеим осям увеличивало память на панорамах (около 64 МиБ вместо 4).

### 1C. KWin C++ и инъектируемый Qt/GTK-слой
- [x] **`kwin/glass/kvarts-glass.cpp`:** добавлен `if (d <= -0.5) discard;` в ветку тени; `unchanged()` перенесена **до** `blitFromRenderTarget`; `s.moved > since` учитывает, где окно было видно после снимка фона (история до 64 движений); `REACH` считается от реального размера пластин вместо `thickness(1000)`; `loadConfig()` проверяет mtime/size `glass.json`.
- [x] **`kwin/veil`, `kwin/mouse`:** добавлены `isActive()` override; в `kvarts-mouse.cpp` кешируется `m_lastDevice`. В `kwin/corners` override не нужен: на второй видеокарте срезанные углы рисовались бы неверно.
- [x] **`kwin/curtain/kvarts-curtain.cpp`:** проверка `if (m_dark)` выполняется **до** загрузки `.bmp` (минус 15–66 MiB дискового I/O на каждом логине).
- [x] **`qt/platformtheme/kvarts-theme.cpp` + `session/systemd/kvarts-slot@.service`:** возвращается `StubTheme` при `buildingPortal() == true` (минус второй `qt6ct` в каждом Qt6-приложении!). `kvarts-slot@.service` не тронут: пустая тема Qt лишала оболочку темы.
- [x] **`qt/style/kvarts-style.cpp`:** все ~45 ключей стиля парсятся один раз в `readShape()` в zero-alloc `unordered_map<string_view, ParsedVal>` + стековый буфер в `look()`.
- [x] **`qt/menu/kvarts-menu.cpp` и `gtk/module4/kvarts-menu.c`:** быстрый путь `QMainWindow` вместо рекурсивного `findChildren<QMenuBar *>()`, гард `!unseen.isEmpty()`, кеш `GType` для `GtkModelButton`.

---

## Фаза 2 — Глубокие оптимизации CPU/GPU, старта сессии и ОЗУ Quickshell

### 2A. KWin горячие пути
- [x] **`kwin/glass/liquid.h` + `kvarts-glass.cpp` + `kwin/motion/drag-glass.h` + `backs.h` + `kvarts-jelly.cpp`:**
  - Финальный проход Kawase upsample запечён в отдельную текстуру `blurred` (`offset = 0.0` в шейдере → `seen()` делает **1 выборку вместо 8**, `bent()` **3 вместо 24**!).
  - В `drag-glass.h` размер `around` квантуется шагом 64 px с high-water mark (убрано пересоздание 5 текстур+FBO на каждом кадре перетаскивания); захват фона сжат со 192 до 96 px (4× быстрее `glReadPixels`); в `backs.h` `unordered_map` заменён на переиспользуемый плоский массив (0 аллокаций).
  - В `kvarts-jelly.cpp` `readMaterial()` кешируется по mtime/size.
- [x] **`kwin/scripts/kvarts-wm/contents/code/main.js`:**
  - `cursorPosChanged` подключается только при >1 мониторе; вынесено замыкание `inside`; `Remove` отправляется только для известных окон (`sentInfo.delete(w)`); дедупликация `windowActivated`; 60 мс троттлинг `frameGeometryChanged` только во время перемещения и изменения размера.
- [ ] **Осталось (следующая итерация):** async PBO + `glFenceSync` для `drag-glass.h::colours()`, dirty-rect вместо `addRepaintFull()` в `kvarts-jelly.cpp`, пре-размытие QML `glass.frag` (синхронно с тестом `one_look`), троттлинг `kwin/snow/kvarts-snow.cpp` и контекстный кеш в `kwin/corners/cut-shader.h`.

### 2B. Изоляция синглтонов и снижение PSS Quickshell
- [x] **Разорвать цепочку `Windows → Apps → Network` для `polkit` и не-запускающих слотов:**
  - Убрано жадное `Apps.launchEnv: Network.launchEnv`; `Windows.qml` в слоте `polkit` не обращается к `Apps`/`Shortcuts`/`Icons`/`Brightness`.
  - В `Windows.qml`: `ownIcons` обновляется только при реальном изменении (убирает инвалидацию всех `AppIcon` при движении окон); `sameWindow()` вместо двойного `JSON.stringify`.
- [x] **Ленивая загрузка тяжёлых UI-элементов и убирание штормов:**
  - `Style.qml`: не запускает 25 КБ `JSON.stringify` при смене посторонних ключей `Config`.
  - `Icon.qml`: `MultiEffect` и `Canvas` обёрнуты в `Loader`, `cache: false` для inline SVG, убрана зависимость от `FilePick` (убирает лишний `PickCalls` сокет); адрес файла строит общий `Controls/fileurl.js`.
  - `Widgets.qml`: рамка редактирования, тулбар `bar` и 309-строчный `WidgetOptions` переведены в `Loader { active: desk.editing ... }`.
  - `Depth.qml`: не запускает `kvarts-cutout status` при старте, пока `depth`/`parallax` выключены.
  - `AppMenus.qml`: ленивые `PanelWindow` только при открытом меню приложения.
  - `TaskTip.qml`: `Loader { active: root.visible }`.
  - `Launcher.qml`: ленивый `FolderListModel`, выгрузка шапки `1280px` при закрытии, часы шапки на `SystemClock` (раз в минуту вне режима таймера).
  - `packages/panel-parts/notifications/Popup.qml`: точки таймлайна переведены с `Grain` (2 `Canvas` + `ShaderEffect`) на лёгкий `Rectangle`.
- [ ] **Осталось (следующая итерация):** 1 общий `BarTip` на панель вместо 15–20 `PopupWindow`, ленивый `BarEditor` `PanelWindow`, on-demand запуск `kvarts-slot@polkit` из `kvarts-authd`, перенос `overview` в GL-процесс `launcher`, переработка O(N²) `layoutRev` в `Taskbar.qml`, разделение `Config.qml` на секционные ревизии.

### 2C. Устранение фонового поллинга в Rust и ускорение старта сессии
- [x] **`kvarts-configd`:** добавлен кеш `cached_values` в `Core`; фоновый fallback-поллинг снижен с 2 с / 5 с до 15 с / 30 с (при мгновенном пробуждении по `inotify`).
- [x] **`kvarts-netd` (`nm.rs`):** рейт-лимит пробуждения от `snapshot()` (≥5 с, убирает D-Bus-шторм от `kvarts-taskmgr`) и увеличение idle-интервала с 5 с до 10 с.
- [x] **Ускорение логина:** убрана задержка 0.3 с и сокращена 0.7 с → 0.2 с в `kvarts-desktop-ready.service` (−800 мс на каждом логине). `kvarts-greeter-screens.service` остаётся в `kvarts-late.target`: без этого он не запускался при входе.
- [ ] **Осталось (следующая итерация):** полный перевод `kvarts-netd` (`nm.rs`, `bt.rs`) на D-Bus-сигналы + общее `zbus`-соединение; пре-сериализация широковещательных событий в `Arc<[u8]>` в `kvarts-ipc`; единый быстрый штамп в `kvarts-kwin.service` `ExecStartPre` + батч `MouseBindings`; `kvarts-ctl wait-wayland` (`inotify`) вместо 20 мс цикла; устранение `rice::folders()`-мультипликации в `kvarts-config` и `busctl`/`kwriteconfig6` в `input.rs`/`kvarts-look`.

---

## Фаза 3 — Защита от пиков ОЗУ и утечек на длинных сессиях

- [x] **`kvarts-filed`:** `archive::INDEXES` ограничен TTL 5 мин и бюджетом `100 000` записей (вместо `6 × 500 000` навсегда); текст на полке (`shelf.rs`) ограничен 128 KiB.
- [x] **`kvarts-searchd`:** предвычислена длина `char_len` в `Query`; `select_nth_unstable_by` вместо полного `sort_by` на 150k файлах; при равном счёте порядок по имени; TTL перескана остался 60 с (с 10 мин новые файлы долго не находились); переиспользуется `ix.lang` вместо синхронного `Lang::load()`.
- [x] **`kvarts-notifyd`:** уменьшен буфер `broadcast::channel` с 256 до 32.
- [x] **`kvarts-taskmgr`:** заменена O(N²) сортировка в `render_procs` на `HashMap` O(N log N).
- [x] **Устранение утечек памяти в QML, KWin и Slint:**
  - `LooksHost.qml`: очистка `pictures.held` (`QQuickItemGrabResult`) при закрытии `LooksWindow`.
  - `PopupMenu.qml`: сброс `used = false` при закрытии.
  - `TaskMenu.qml`: очистка `key` и пропуск сборки `rows` при закрытии.
  - `glide.js`: очистка `last[slot]` при уничтожении окна.
  - `packages/file-pickers/kvarts/FileArt.qml`: ограничена высота `sourceSize`.
  - `kwin/frame/kvarts-frame.cpp`: `std::weak_ptr<Theme>` + пин только текущей темы + пропуск `cutCorners` вне углов `repaintArea`.
  - `crates/kvarts-settings/src/main.rs`: ограничение кеша `self.images` до 96 элементов.
- [ ] **Осталось (следующая итерация):** потоковый парсинг `bsdtar`/`7z` + LRU для tmpfs-кеша шифрованных архивов и байтовый семафор миниатюр в `kvarts-filed`; компактная строковая арена путей в `kvarts-searchd`; дебаунс `history.save()` + дельта-события в `kvarts-notifyd`; кеширование `/sys/block`, `/run/udev` и NVML `dlsym` в `kvarts-taskmgr`; замена 150–250 мс поллинга в `kvarts-settings/src/net.rs` на `Condvar`/`poll`; устранение 256 XHR в `packages/greeter/kvarts/Scene.qml`.

---

## Проверка выполненного
- `cargo test --workspace --no-fail-fast`: 1341 тест, падений нет.
- `kwin/glass` и `kwin/corners` собраны после ревью.
- `qmllint` по изменённым `.qml` и `node --check` по `kwin/scripts/kvarts-wm/contents/code/main.js`: ошибок нет.
- Все сцены `tests/look/shoot.sh` и виджеты `clock` и `day` отрисованы в скрытой сессии, ошибок QML в логах нет.
- Выигрыш по памяти и процессору после правок не измерялся.
