# Скорость: что измерили и что исправили

Замер: `perf.sh` считает пробуждения потока в секунду (`/proc/<pid>/task/*/status`) на простое, 30 с.

| Служба | Было, пробуждений/с | Стало |
|---|---|---|
| authd | 8.2 | 0 |
| notifyd | 12.9 | 0 |
| searchd | 8.1 | 0 |
| sessiond | 9.9 | 2.2 |
| netd | 37.5 | 6 |
| configd | 19.5 | 7 |
| shelld | 25.7 | 5.2 |

`kvarts-wmd` и процессы Quickshell (панель, обои) замерить чисто не удалось: их пробуждения зависят от событий окон и видео и прыгают от 30 до 500 в секунду.

Что дало выигрыш:

* `kvarts-ipc`: клиент больше не опрашивает сокет каждые 250 мс, а ждёт чтения.
* `kvarts-wmd`: конфиг перечитывается, только если изменились файлы (отпечаток mtime и размеров), опрос раз в 2 с, сторож раз в 10 с.
* Панели: общий `Clock`, выровненный по минуте, вместо секундного таймера в каждой панели (секунды: `general.clock_seconds`).
* Виджеты: тень под виджетом отключается настройкой `desktop.widget_shadow`; маска круга в обоях рисуется только когда нужна.
* Превью задач обновляются раз в 2,5 с, таймер настроек 500 мс.
* `kvarts-filed`: 0 пробуждений на простое (только `epoll`/`inotify`, наблюдение за папкой снимается при закрытии диалога); миниатюры генерируются батчами только для видимого окна прокрутки (ограниченный пул 3 воркера с отменой при смене папки) и кешируются в `~/.cache/thumbnails/` по стандарту FreeDesktop.

Проверено и оказалось уже в порядке: параллакс по умолчанию выключен, старая картинка обоев освобождается, миниатюры лежат в tmpfs.

## Память на реальном железе (20.12.2026)

Измерено через `/proc/<pid>/smaps_rollup` (PSS — реальная доля с учётом общих библиотек Qt/glibc) и `ps` (RSS):

### Rust-демоны (суммарно ~116 MiB RSS на 10 служб)

| Служба | RSS, MiB |
|---|---:|
| `kvarts-wmd` | 37.3 |
| `kvarts-searchd` | 15.2 |
| `kvarts-configd` | 11.2 |
| `kvarts-filed` | 9.7 |
| `kvarts-netd` | 8.5 |
| `kvarts-notifyd` | 8.2 |
| `kvarts-sessiond` | 6.9 |
| `kvarts-shelld` | 6.6 |
| `kvarts-authd` | 5.7 |
| `kvarts-clipd` | 3.8 |

### Запись экрана (22.12.2026, RTX 4060, 2560×1440, 60 к/с, H.264 NVENC)

| Процесс | Когда | PSS, MiB | Собственная память, MiB | CPU, % одного ядра |
|---|---|---:|---:|---:|
| `kvarts-recordd` | всегда | 3.9 | 0.8 | ~0 |
| `kvarts-record-engine` | запись в файл | ~200 | ~80 | ~12 |
| `kvarts-record-engine` | буфер повторов | ~200 + буфер | ~80 + буфер | ~12 |

Движок — отдельный процесс: GStreamer и драйвер занимают память, только пока что-то пишется. Почти вся она — библиотеки
GL/CUDA. Буфер хранит сжатое видео: его потолок задают `record.replay_secs` и `record.replay_max_mb`. Измерено на рабочем
столе, не в игре.

### Слоты Quickshell (суммарно ~1 098 MiB PSS на 10 процессов)

| Слот | Рендерер | PSS, MiB | RSS, MiB |
|---|---|---:|---:|
| `kvarts-slot@wallpaper` | GL | 301.8 | 435.7 |
| `kvarts-slot@panel` | GL | 232.7 | 367.2 |
| `kvarts-slot@launcher` | GL | 136.0 | 260.8 |
| `kvarts-slot@notifications` | software | 80.7 | 150.9 |
| `kvarts-slot@osd` | GL | 78.4 | 189.0 |
| `kvarts-slot@session-menu` | GL | 72.8 | 184.3 |
| `kvarts-slot@polkit` | software | 55.9 | 110.3 |
| `kvarts-slot@clipboard` | software | 50.5 | 102.6 |
| `kvarts-slot@file-picker` | software | 45.1 | 92.5 |
| `kvarts-slot@file-manager` | software | 45.1 | 92.3 |

### Оптимизация памяти Quickshell (20.12.2026)

Что сделали:
* Объединили 7 редко открываемых слотов (`notifications`, `osd`, `session-menu`, `clipboard`, `overview`, `file-picker`, `file-manager`) в один общий software-процесс `kvarts-slot@aux.service` (изоляция `panel`, `wallpaper`, `launcher` и `polkit` сохранена).
* Добавили CPU-тинтование иконок через `Canvas` в `Icon.qml` при `QT_QUICK_BACKEND=software` (теперь `osd` и `session-menu` не требуют GL-контекста).
* Перевели `ShotEditorWindow` (78 KB QML) и `ScreenPickOverlay` (16 KB QML) внутри `wallpaper` на `LazyLoader` (0 байт в простое).
* Убрали лишнее подключение `Network.launchEnv` в слотах, которые не запускают приложения, добавили `gc()` через 3 с после закрытия попапов и `MALLOC_ARENA_MAX=1` + `MALLOC_TRIM_THRESHOLD_=65536`.

Результат (10 процессов → 5 процессов, с учётом добавленного `overview`):

| Слот | Было (PSS), MiB | Стало (PSS), MiB |
|---|---:|---:|
| `kvarts-slot@wallpaper` | 301.8 | 303.8 |
| `kvarts-slot@panel` | 232.7 | 242.2 |
| `kvarts-slot@launcher` | 136.0 | 139.5 |
| `kvarts-slot@polkit` | 55.9 | 58.5 |
| 7 слотов (`notifications`, `osd`, `session-menu`, `clipboard`, `overview`, `file-picker`, `file-manager`) | ~422+ (7 процессов) | **72.7** (`kvarts-slot@aux`, 1 процесс) |
| **Итого Quickshell** | **~1 148 MiB** | **816.7 MiB (−331 MiB PSS, −6 процессов)** |
