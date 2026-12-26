# Чего не хватает Kvarts: план работ

Статус: **в работе** (обновлено 20.12.2026). Отмечайте сделанное прямо здесь.
Цель ближайших этапов — **зависеть только от `kwin`** (убрать `libplasma`, `libkscreen`, `xdg-desktop-portal-kde` и `plasma-workspace`).
Шаги миграции и общая модель — в [ARCHITECTURE.md](ARCHITECTURE.md), §11.

Размер: **S** — один заход, **M** — несколько, **L** — сначала исследование или большой объём.
«Общее API» — то, что пригодится в нескольких местах: по CLAUDE.md его согласуют до реализации.

## Порядок

| Этап | Что | Размер | Зависит от |
|---|---|---|---|
| 1 | Питание и простой | M | — |
| 1а | Отвязка от `libplasma`, `libkscreen` и мелочи (`switcher`, Wayland-выходы/DPMS) | M | — |
| 2 | Скриншоты, запись экрана и свои XDG-порталы (без `xdg-desktop-portal-kde`) | M–L | — |
| 3 | Экран блокировки (без `plasma-workspace`) | L | 1 (служба простоя) |
| 4 | README, лицензия, CI | S | решение о лицензии |
| 5 | Пакет для установки | M | 1а, 2, 3, 4 |
| 6 | Обмен пакетами и профилями | L | 5 |
| 7 | Оставшиеся слоты | L | — |
| 8 | Надёжность и проверка на железе | M | идёт параллельно |

Этапы 1–3 нужны для повседневной работы без Plasma (только `kwin`), 4–6 — чтобы Kvarts мог поставить другой человек.
Если Kvarts пока только для себя, 4–6 можно отложить (кроме CI).

## 1. Питание и простой

Сейчас в сеансе Kvarts не запущен PowerDevil, своих настроек простоя и крышки нет.

- [x] 1.1 Что происходит сейчас (проверено 16.12.2026 на настольном ПК, без усыпления):
      * KWin даёт `ext-idle-notify-v1`, `zwp_idle_inhibit_manager_v1`, `org_kde_kwin_dpms_manager`.
      * logind: кнопка питания — выключение, крышка — сон, `IdleAction=ignore`, то есть по простою
        никто не усыпляет.
      * `org.freedesktop.ScreenSaver` держит KWin; `~/.config/kscreenlockerrc` не задаёт автоблокировку,
        поэтому действует умолчание kscreenlocker (**не проверено**, проверить в VM).
      * PowerDevil не запущен. Значит, `org.freedesktop.PowerManagement.Inhibit` никто не слушает —
        проверить, как тогда запрещают сон браузеры и плееры (учесть в 1.4).
      * Батареи и крышки на этом ПК нет: пункты про них проверить можно только на ноутбуке.
- [x] 1.2 За простоем следит `kvarts-sessiond`.
- [x] 1.3 `IdleWatch` и `KeepAwake` в `import Kvarts`, разрешение `idle.inhibit`.
- [x] 1.4 Запреты: Wayland (их учитывает KWin), `org.freedesktop.PowerManagement.Inhibit`, перед сном —
      `BlockInhibited` в logind. Не сделано: запрет через портал (`org.kde.Solid.PowerManagement.PolicyAgent`).
- [x] 1.5 Страница «Питание»: погасить, заблокировать, уснуть; отдельно от батареи.
- [ ] 1.5а Крышка и кнопка питания (сейчас решает logind), профиль производительности на этой странице.
      Нужен ноутбук для проверки.
- [x] 1.6 Значения по умолчанию в манифесте (экран 10 мин, блокировка 5 мин, сон — никогда; от батареи 5 и 15), переводы.
- [x] 1.7 Кнопка «не засыпать» на панели: часть `awake` (в раскладку добавляется вручную), общий `Session.stayAwake`.
      Блокировку экрана кнопка не задерживает: это делает KWin.

Проверено в VM 17.12.2026: гашение, умолчание автоблокировки KDE (5 мин), сон по простою и то, что его
держит `systemd-inhibit`. Не проверено: батарея, воспроизведение видео.

## 1а. Отвязка от `libplasma`, `libkscreen` и зачистка мелочей

Сейчас в коде есть прямые привязки к `libplasma` (Alt+Tab), `libkscreen` (`kscreen-doctor`) и следы опциональных пакетов KDE.

### Зачистка мелочей (S)
- [x] 1а.1 Декорация `Breeze`: показывать карточку в `crates/kvarts-config/src/source.rs` только если плагин `org.kde.breeze` найден на диске.
- [x] 1а.2 Образ VM (`vm/seed/user-data`): убрать `polkit-kde-agent` (уже есть `kvarts-authd` + слот `polkit`) и `kded`; проверить запуск чистой VM.
- [x] 1а.3 `scripts/kvarts-greeter`: проверять наличие `plasmalogin.service` перед `enable/disable`, не хардкодить.

### Слот `switcher` — Alt+Tab без `libplasma` (M, закрывает 7.3)
- [x] 1а.4 Переписать `kwin/tabbox/kvarts/contents/ui/main.qml` на чистый `QtQuick.Window` + `QtQuick.Controls` + `org.kde.kwin` (убрать `org.kde.plasma.core`, `org.kde.plasma.components`, `org.kde.ksvg`) → `packages/switchers/kvarts/Main.qml`.
- [x] 1а.5 Добавить слот `switcher` в `slots.toml` (`kind = "switchers"`, `resolve = false`, как `decoration`), переключение `kwinrc [TabBox] LayoutName` + `KWin.reconfigure` (`scripts/kvarts-switcher`) и выбор в Настройках (`settings/66-windows.toml`).

### Выходы, яркость и DPMS без `libkscreen` (M)
- [x] 1а.6 DPMS: заменить `kscreen-doctor --dpms` в `kvarts-sessiond` на Wayland-протокол `org_kde_kwin_dpms_manager`.
- [x] 1а.7 Мониторы и яркость: заменить `kscreen-doctor` в `crates/kvarts-wmd/src/outputs.rs` и `brightness.rs` на `kde_output_device_v2` + `kde_output_management_v2` (через уже подключённый `wayland-protocols-plasma`), сохранив контракт `wm.sock`.
- [x] 1а.8 Убрать прямой вызов `kscreen-doctor -j` из `crates/kvarts-config/src/source.rs` (брать список мониторов из `kvarts-wmd` по `wm.sock`).

Готово, когда: Alt+Tab, настройки мониторов, яркость и гашение экрана работают в VM без `libplasma` и `libkscreen`.

## 2. Скриншоты, запись экрана и свои XDG-порталы

Spectacle не используется; `xdg-desktop-portal-kde` пока нужен ради `ScreenCast`, `Screenshot` и `GlobalShortcuts` (`session/kvarts-portals.conf` + `portal-kde.conf`).
Решено 20.12.2026: **без отдельного `kvarts-portald`** — каждый существующий демон отдаёт свой `.portal`-файл, а `kvarts-portals.conf` маршрутизирует интерфейсы на них.

- [x] 2.2 Решено 17.12.2026: свой инструмент, не Spectacle.
      Перед кодом согласовать общее API (2.5).
- [x] 2.1 Портал `Settings` (`color-scheme`, `accent-color`) в `kvarts-configd` (`kvarts-settings.portal`).
- [x] 2.5 **Общее API** выбора области экрана, окна или монитора (`ScreenPick` в `import Kvarts`, хост в `kvarts-slot@wallpaper`, очередь в `kvarts-shelld`) — переиспользуется в инструменте скриншотов/записи, портале `Screenshot` и портале `ScreenCast`.
- [x] 2.6 Порталы `Screenshot` (поверх `org.kde.KWin.ScreenShot2`) и `ScreenCast` (поверх `zkde_screencast_unstable_v1` + PipeWire) в `kvarts-wmd` (`kvarts-screen.portal`) + перевод `kvarts-portals.conf` на `default=gtk` и удаление `session/systemd/portal-kde.conf`.
- [x] 2.3 Клавиши (область, окно, экран, запись) в `settings/75-shortcuts.toml` + инструмент `scripts/kvarts-shot` и `org.kvarts.Capture` в `kvarts-wmd`.
- [x] 2.7 Мгновенный повтор и запись в `kvarts-recordd` + `kvarts-record-engine`, оверлей `recorder` (Alt+R), страница `settings/77-recording.toml`. Запись убрана из `org.kvarts.Capture`, там остались снимки.
- [x] 2.4 Апплет записи на панели (`packages/panel-parts/record`): идёт запись, таймер и кнопка «стоп».

Готово, когда: снимок, запись экрана, шаринг экрана в браузере и автопереключение тёмной темы работают в чистой VM без `xdg-desktop-portal-kde` и Plasma.

## 3. Экран блокировки

Сейчас используется блокировка KDE (`loginctl lock-session`). Сам `kscreenlocker` — зависимость `kwin`, но его стандартная тема живёт в `plasma-workspace` (без него `kscreenlocker_greet` падает и оставляет чёрный экран).

- [x] 3.1 Проверить в текущей версии KWin наличие `ext-session-lock-v1` (`wayland-info`).
      * Проверено на KWin 6.8.4: `ext-session-lock-v1` нет, используется `libKScreenLocker.so.6`.
      * Реализован тонкий чисто-QtQuick хост `shell/lockscreen` (`Plasma/Shell` KPackage `org.kvarts.lockscreen`, выбирается через `PLASMA_DEFAULT_SHELL=org.kvarts.lockscreen` в `kvarts-kwin.service` без правки `plasmashellrc`), с нулём импортов `org.kde.plasma.*` и `Quickshell`.
      * Хост грузит пакет слота `lockscreen` из `state.js` (пишется `kvarts-configd` только из публичных полей), с fallback на встроенный `kvarts` и встроенной аварийной формой разблокировки.
- [ ] 3.2 Прототип в VM. Обязательное условие: при падении оболочки или пакета экран остаётся заблокированным.
      * Локально проверено через `kscreenlocker_greet --testing --shell org.kvarts.lockscreen` (штатная загрузка `packages/lockscreen/kvarts`, fallback при сломанном пакете, аварийный UI при отсутствии обоих). Осталось прогнать в чистой VM без `plasma-workspace`.
- [x] 3.3 Слот `lockscreen` в `slots.toml`, стандартный пакет `packages/lockscreen/kvarts` (общий вид с greeter), выбор на странице «Загрузка и вход» (`settings/73-boot.toml`), предпросмотр `kvarts-lockscreen preview`.
- [x] 3.4 Проверка пароля через `authenticator` (`kscreenlocker` `PamAuthenticators`) внутри доверенного хоста; пакет получает только узкий фасад `lock` (`lock.submit(password)`) и никогда не видит `authenticator`.
- [x] 3.5 Блокировка перед сном: переключатель `power.lock_on_sleep` (по умолчанию включён) в `settings/74-power.toml` -> `scripts/kvarts-lockopt` -> `kscreenlockerrc [Daemon] LockOnResume`.

Готово, когда: блокировка работает без `plasma-workspace`, экран кастомизируется пакетами слота `lockscreen`, а убийство любого процесса Kvarts не открывает рабочий стол.

## 4. README, лицензия, CI

- [ ] 4.1 Выбрать лицензию (решение автора). Проверить, что можно распространять обои, шрифты и значки из репозитория.
- [x] 4.2 README: что это, снимки экрана, установка, удаление, ссылки на `docs/` и `packages/README.md`.
- [x] 4.3 CI: `cargo build`, `cargo test`, `cargo clippy`, проверка переводов и манифестов пакетов.
- [ ] 4.4 Убрать или вынести то, что относится только к этой машине (Fortnite/EAC, старые
      `kvarts-*-helper` в `install.sh`).

Готово, когда: новый человек по README понимает, что это и как поставить, а CI зелёный.

## 5. Пакет для установки

- [ ] 5.1 Список зависимостей (только `kwin` без `plasma-workspace`, `libplasma`, `libkscreen` и `xdg-desktop-portal-kde` — описан в `packaging/arch/PKGBUILD`); осталось проверить его установкой в чистой VM.
- [x] 5.2 `PKGBUILD`: системные пути вместо `~/.local` (`packaging/arch/PKGBUILD`); `install.sh` остаётся для разработки.
- [x] 5.3 Quickshell и свои плагины KWin после обновления Qt/KWin: pacman ALPM-хук `packaging/arch/kvarts-kwin-rebuild.hook` + `packaging/arch/rebuild-plugins` пересобирает C++-плагины и проверяет совместимость `quickshell`.
- [x] 5.4 Удаление без следов и без поломки Plasma (`packaging/arch/kvarts.install`, Plasma-конфиги и сеансы не затрагиваются).

Готово, когда: в чистой VM одна команда ставит Kvarts, и он переживает обновление Qt.

## 6. Обмен пакетами и профилями

Шаг 10 из ARCHITECTURE.md, §10.

- [x] 6.1 Установка пакета из git по `source`, обновление и откат (`crates/kvarts-config/src/exchange.rs`, `kvarts-ctl pkg install|update|rollback`).
- [x] 6.2 Показ разрешений при установке и при их расширении после обновления (проверка `FETCH_HEAD:kvarts.toml` до `reset`, отказ с `NeedsConsent` без `--yes`).
- [x] 6.3 `packages.lock`: id, kind, версия, источник, коммит, `prev_commit`, разрешения (`~/.config/kvarts/packages.lock`).
- [x] 6.4 Экспорт и импорт профиля с докачкой пакетов (`kvarts-ctl profile export|import`).
- [x] 6.5 Каталог в Настройках из git-репозитория с `index.toml` (`settings/85-catalog.toml`, `kvarts-settings` с просмотром карточек, синхронизацией и окном подтверждения разрешений, плюс CLI `kvarts-ctl pkg catalog sync|list`).

Готово, когда: профиль, вывезенный с одной машины, даёт тот же рабочий стол на чистой.

## 7. Оставшиеся слоты

- [x] 7.1 `snap` — слот предпросмотра прилипания окон у краёв (`packages/snap/kvarts` и `packages/snap/minimal`, `scripts/kvarts-snap`, выбор в `settings/66-windows.toml`).
- [x] 7.2 `overview` — обзор окон как popup-слот (`packages/overview/kvarts`, живые превью через `Windows.requestThumbnails`, поиск, клавиатурная навигация, закрытие, хоткей `kvarts/overview`).
- [x] 7.3 `switcher` — сделано в этапе 1а (пункты 1а.4–1а.5).
- [ ] 7.4 Обои и анимации окон как слоты-пакеты.

## 8. Надёжность и проверка на железе

- [x] 8.1 Ошибки внутри работающего пакета: читать журнал слота и показывать их в Настройках.
- [ ] 8.2 Проверить вход с верным паролем в окне `polkit`.
- [ ] 8.3 Заряд и яркость на ноутбуке; RGB-подсветка.
- [x] 8.4 Замерить память и время запуска на реальном железе, записать в `PERF.md`; решить,
      объединять ли стандартные пакеты в один процесс.
- [x] 8.5 Расписание ночного света по своим часам.

## Решения, которые за автором

1. Для себя или для других (определяет место этапов 4–6).
2. Лицензия.
3. ~~Скриншоты: Spectacle или свой инструмент~~ — свой инструмент (17.12.2026).
4. ~~Отвязка от Plasma~~ — зависеть только от `kwin`: чистый QtQuick `switcher` (1а.4–1а.5), Wayland-протоколы вместо `kscreen-doctor` (1а.6–1а.8), отдельные `.portal` на существующих демонах вместо `xdg-desktop-portal-kde` (2.1–2.6), экран блокировки через `ext-session-lock-v1` (если есть в KWin) или тонкий QtQuick-хост для `kscreenlocker` со слотом `lockscreen` (3.1–3.5) (20.12.2026).
