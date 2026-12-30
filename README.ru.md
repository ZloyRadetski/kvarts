<div align="center">
<img src="docs/media/readme/banner.ru.svg" alt="Kvarts: рабочий стол Wayland на KWin, Quickshell и Rust" width="100%">
<br><br>
<a href="#install"><b>Установка</b></a> &nbsp;·&nbsp; <a href="docs/CUSTOMIZING.md">Настройка</a> &nbsp;·&nbsp; <a href="docs/facet/README.md">Стиль</a> &nbsp;·&nbsp; <a href="CONTRIBUTING.md">Участие</a> &nbsp;·&nbsp; <a href="README.md">English</a>
</div>

<br>

**Kvarts** — рабочий стол для Linux: панель, лаунчер, виджеты, файловый менеджер, настройки, экраны входа и блокировки. Окнами управляет KWin, рисует Quickshell, а работу делают небольшие службы на Rust. Plasma не нужна.

> [!NOTE]
> Kvarts ещё молод. Им пользуются каждый день на Arch и CachyOS, на других системах он не проверен.

<a href="docs/media/shots/desktop.png"><img src="docs/media/shots/desktop.png" alt="Рабочий стол: луна из точек, часы, неделя, список дел и панель" width="100%"></a>

<h2><img src="docs/media/readme/principles.ru.svg" alt="I. Принципы" width="100%"></h2>

<table>
<tr>
<td width="33%" valign="top">
<h3>Кастомизация</h3>
<p>Панель, лаунчер, уведомления, рамки окон и даже экран входа — это пакеты. Вынь один, поставь свой.</p>
</td>
<td width="33%" valign="top">
<h3>Безопасность</h3>
<p>Сокеты открываешь только ты, пароли идут только в PAM и polkit. Пакет заранее говорит, что ему нужно.</p>
</td>
<td width="33%" valign="top">
<h3>Скорость</h3>
<p>Службы спят, пока ничего не происходит. Чего нет на экране, то не создаётся, а тяжёлая работа идёт вне оболочки.</p>
</td>
</tr>
</table>

<h2><img src="docs/media/readme/tour.ru.svg" alt="II. Что внутри" width="100%"></h2>

<table>
<tr>
<td width="50%" valign="top">
<a href="docs/media/shots/files.png"><img src="docs/media/shots/files.png" alt="Файловый менеджер: плитка картинок и панель сведений"></a>
<br><b>Файлы</b><br>Плитка, список или колонки, метки, быстрый просмотр, архивы как папки. Это же окно служит диалогом выбора файла.
</td>
<td width="50%" valign="top">
<a href="docs/media/shots/launcher.png"><img src="docs/media/shots/launcher.png" alt="Лаунчер поверх затемнённого стола"></a>
<br><b>Лаунчер</b><br>Программы, картинки, файлы и недавнее из одной строки.
</td>
</tr>
<tr>
<td width="50%" valign="top">
<a href="docs/media/shots/settings.png"><img src="docs/media/shots/settings.png" alt="Окно настроек на странице обоев"></a>
<br><b>Настройки</b><br>Одно окно на всё, с поиском. У каждого монитора и профиля могут быть свои значения.
</td>
<td width="50%" valign="top">
<a href="docs/media/shots/widget-editor.png"><img src="docs/media/shots/widget-editor.png" alt="Редактор виджетов рядом с уменьшенным столом"></a>
<br><b>Виджеты</b><br>Их тридцать восемь. Ставь перед картинкой или за человеком на ней.
</td>
</tr>
<tr>
<td width="50%" valign="top">
<a href="docs/media/shots/shortcuts.png"><img src="docs/media/shots/shortcuts.png" alt="Лист со всеми сочетаниями клавиш"></a>
<br><b>Сочетания клавиш</b><br><kbd>Super</kbd>+<kbd>.</kbd> показывает всё, что работает прямо сейчас. Поиск по действию или по клавише.
</td>
<td width="50%" valign="top">
<a href="docs/media/shots/shelf.png"><img src="docs/media/shots/shelf.png" alt="Полка у края экрана и уведомление"></a>
<br><b>Полка</b><br>Место, куда можно отложить файлы, ссылки и текст, пока несёшь их дальше.
</td>
</tr>
</table>

<h2><img src="docs/media/readme/parts.ru.svg" alt="III. Замени любую часть" width="100%"></h2>

Каждая часть стоит в своём **слоте**. Пакет для слота — это папка с <code>kvarts.toml</code> и <code>Main.qml</code>; его параметры сами появляются в Настройках.

<table>
<tr>
<td width="26%"><b>На столе</b></td>
<td>панели и их части, виджеты, обои, лаунчер, полка, обзор окон, уведомления, индикатор громкости и яркости</td>
</tr>
<tr>
<td width="26%"><b>Окна</b></td>
<td>рамки окон, переключатель <kbd>Alt</kbd>+<kbd>Tab</kbd>, контур прилипания, анимации</td>
</tr>
<tr>
<td width="26%"><b>Инструменты</b></td>
<td>файловый менеджер и диалог файлов, пипетка, история буфера, запись экрана, погода</td>
</tr>
<tr>
<td width="26%"><b>Вход и выход</b></td>
<td>заставка загрузки, экран входа, экран блокировки, запрос пароля, меню сеанса</td>
</tr>
</table>

<a href="docs/media/shots/charcoal.png"><img src="docs/media/shots/charcoal.png" alt="Тот же стол в теме Charcoal" width="100%"></a>
<p align="center"><sub>Тот же стол в теме Charcoal: другие цвета, шрифты и углы, один щелчок.</sub></p>

<h2><img src="docs/media/readme/build.ru.svg" alt="IV. Как устроено" width="100%"></h2>

<img src="docs/media/readme/layers.ru.svg" alt="IV. Как устроено" width="100%">

Каждый слот работает в своём процессе, поэтому сломанный виджет не утянет за собой панель. Пакет перечисляет нужные ему разрешения, и службы отказывают в части того, чего он не назвал. Это открытость, а не песочница: [что защищено, а что нет](SECURITY.md).

<a id="install"></a>

<h2><img src="docs/media/readme/install.ru.svg" alt="V. Установка" width="100%"></h2>

Одна команда, для Arch, CachyOS и родственных систем:

```bash
curl -fsSL https://raw.githubusercontent.com/ZloyRadetski/kvarts/main/install.sh | bash
```

Она покажет недостающие пакеты и спросит, прежде чем их ставить; все они из официальных репозиториев. Потом скачает
последнюю версию, проверит её подпись и положит в домашнюю папку. Выйди из сеанса и выбери **Kvarts** на экране входа. Другие рабочие столы останутся как были.
**Чтобы обновиться, открой «Настройки → Обновления»** или запусти `kvarts-update apply`; [как устроены обновления](docs/UPDATES.md).

<details>
<summary><b>Вручную и подробности</b></summary>
<br>

**Сначала прочитать, потом запустить:**

```bash
git clone https://github.com/ZloyRadetski/kvarts.git
cd kvarts
./install.sh
```

- `./install.sh --check` только назовёт недостающие пакеты, `--yes` поставит их без вопроса
- список пакетов и что дают необязательные: [packaging/arch/packages.sh](packaging/arch/packages.sh)
- `./install.sh` собирает склонированные исходники; команда выше делает так с `| bash -s -- --source` или пока нет выпущенной версии
- раз в день Kvarts спрашивает у GitHub о новой версии и ничего о тебе не передаёт; отключает это `updates.check = false`
- исходники остаются в `~/.local/src/kvarts`; другую папку задаёт `KVARTS_SRC=…`
- сеть настраивается через NetworkManager, Bluetooth через BlueZ: скрипт их ставит, но не включает
- `KVARTS_NO_ROOT=1 ./session/install.sh` обновит только твои файлы, без пароля
- `./session/build.sh --tree ПАПКА` положит готовую сборку в новую папку; `ПАПКА/session/install.sh` поставит её, не собирая программы заново
- что изменилось между версиями: [CHANGELOG.ru.md](CHANGELOG.ru.md)

</details>

<h2><img src="docs/media/readme/develop.ru.svg" alt="VI. Разработка" width="100%"></h2>

```bash
cargo test --workspace        # тесты
scripts/kvarts-dev            # оболочка в отдельном сеансе
kvarts-lockscreen preview     # экран блокировки, для проверки
kvarts-greeter preview        # экран входа, в окне
```

Начни с [CONTRIBUTING.md](CONTRIBUTING.md) (на английском).

<h2><img src="docs/media/readme/docs.ru.svg" alt="VII. Документы и лицензия" width="100%"></h2>

<table>
<tr>
<td width="36%"><a href="docs/CUSTOMIZING.md"><b>Настройка</b></a></td>
<td>темы, профили, свои пакеты; на английском</td>
</tr>
<tr>
<td width="36%"><a href="packages/README.md"><b>Пакеты</b></a></td>
<td>из чего состоит пакет; на английском</td>
</tr>
<tr>
<td width="36%"><a href="docs/facet/README.md"><b>Стиль Facet</b></a></td>
<td>цвета, углы, шрифты, поведение; на английском</td>
</tr>
<tr>
<td width="36%"><a href="docs/LOCALIZATION.md"><b>Перевод</b></a></td>
<td>как перевести Kvarts; на английском</td>
</tr>
<tr>
<td width="36%"><a href="docs/WIDGET-API.md"><b>API виджетов</b></a></td>
<td>как написать свой виджет</td>
</tr>
<tr>
<td width="36%"><a href="docs/ARCHITECTURE.md"><b>Архитектура</b></a></td>
<td>из чего всё сделано и почему</td>
</tr>
<tr>
<td width="36%"><a href="docs/PLAN.md"><b>План</b></a></td>
<td>что готово и что дальше</td>
</tr>
</table>

Kvarts — свободная программа под [GPL-3.0-or-later](LICENSE): пользуйся, меняй, делись, а если делишься изменённой версией, оставляй её тоже открытой. Чужие шрифты, протоколы и картинки перечислены в [THIRD-PARTY.md](THIRD-PARTY.md). Для всех действует [кодекс поведения](CODE_OF_CONDUCT.md). Нашёл дыру? Смотри [SECURITY.md](SECURITY.md).

<img src="docs/media/readme/foot.svg" alt="" width="100%">
