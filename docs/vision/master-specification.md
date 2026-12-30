# Veyl OS — Master Technical Specification

**Версия документа:** 1.0-draft  
**Дата:** 31 декабря 2026  
**Статус:** проект требований для начала разработки  
**Рабочее название:** Veyl OS (Вейл) — окончательное название, товарный знак и домены требуют отдельной проверки.  
**Базовая система:** Arch Linux · x86_64 · Wayland  
**Визуальная основа:** интерактивный прототип `Arch_Desktop_Glass_4.html` (Glass IV).  
**Язык документа:** русский; технические идентификаторы — английский.

> Главная идея: быстрая, красивая, нативная Linux-среда, где приложения, проекты, параллельные AI-чаты и полноценные гостевые операционные системы управляются как части одного рабочего пространства.
>
> HTML демонстрирует UX и основную визуальную логику, а не реализует системные функции. В частности, подключения агентов, прогресс задач, системные показатели, сеть и запуск ВМ в демо симулируются. Ниже описано, как заменить эти имитации реальными системными интеграциями. Пометка **[TARGET]** означает проектную цель, а не уже подтверждённый результат.

---

## Содержание

| Разделы 0–7 | Разделы 8–15 | Разделы 16–22 |
|---|---|---|
| 0. Как использовать документ | 8. AI platform | 16. Testing and acceptance |
| 1. Product vision | 9. Veyl Spaces / виртуальные машины | 17. Roadmap |
| 2. Сценарии пользователя | 10. Data model | 18. Definition of Done |
| 3. Объём / релизы | 11. Security model | 19. Первые 24 задачи |
| 4. Визуальная система | 12. Arch / install / updates | 20. Открытые решения |
| 5. Desktop UX | 13. Repository / conventions | 21. Источники |
| 6. Projects | 14. Производительность | 22. North star |
| 7. Архитектура | 15. Accessibility / совместимость | |

---

## 0. Как использовать документ

Документ служит единым источником продуктовых и технических требований для человека или команды Claude Code/Codex/Alex. При разработке не следует пытаться реализовать весь дистрибутив одним большим изменением. Сначала собирается надёжная оболочка, потом AI-платформа, затем интеграция с гипервизором и установочный образ.

Уровни обязательности:

- **MUST** — обязательное условие соответствующего этапа.
- **SHOULD** — предпочтительная реализация; отклонение фиксируется в ADR.
- **MAY** — расширение после основной функциональности.
- **P0 / P1 / P2** — приоритет от базового до расширенного.
- **ADR** — Architecture Decision Record; спорное техническое решение должно быть записано с причинами и альтернативами.

Правило для агента-разработчика: перед написанием кода проверить актуальные версии зависимостей и документированные API, создать небольшую проверяемую задачу, определить контракт, написать тесты, реализовать и проверить. Нельзя выдавать мок, placeholder, фиктивный прогресс либо статичную кнопку за рабочую системную интеграцию. У каждой функции должна быть поддерживаемая область, диагностируемая ошибка и способ проверить, что она действительно выполняется.

---

## 1. Product vision

### 1.1. Что такое Veyl

Veyl — самостоятельная desktop-среда и со временем дистрибутив на Arch Linux. Не форк ядра Linux, не тема оформления KDE, не веб-страница поверх чужой ОС и не визуальная копия macOS/Windows.

Veyl объединяет:

1. **Veyl Core** — системные службы, конфигурация, управление пакетами и обновлениями.
2. **Veyl Flow** — compositor, окна, экраны, виртуальные рабочие пространства, масштабирование, анимации и быстрые переходы.
3. **Veyl Glass** — оригинальная нативная дизайн-система и библиотека компонентов.
4. **Veyl Shell** — панели, dock, launcher, быстрые настройки, lock screen, центр уведомлений.
5. **Veyl Projects** — проекты, связанные приложения, чаты, задачи, контекст, история и рабочие пространства.
6. **Veyl Intelligence** — независимые провайдеры/агенты, управление сессиями, разрешениями и выполнением задач.
7. **Veyl Spaces** — управление полноценными виртуальными машинами.
8. **Veyl Control** — настройки, безопасность, устройства, ресурсы, обновления и диагностика.
9. **Veyl Hub** — системное API / SDK для собственных приложений, расширений и инструментов агентов (публичный SDK после стабилизации внутренних контрактов).

Названия модулей рабочие. В интерфейсе не следует навязывать маркетинговые названия каждому экрану: пользователь видит «Проекты», «Системы», «Настройки», «Агенты», а не длинный набор брендов.

### 1.2. Для кого

Первый целевой пользователь — разработчик, работающий с Python, Rust, TypeScript, Git, несколькими IDE, терминалами, браузерами и агентами. Он регулярно ведёт несколько параллельных проектов, запускает фоновые задачи и может использовать Windows/Linux-программы в гостевой системе.

Вторая аудитория — продвинутые пользователи Linux, для которых важны быстрый рабочий стол, прозрачное управление ресурсами и красивый интерфейс без ручной настройки десятков отдельных утилит.

### 1.3. Основные продуктовые принципы

- **Скорость — базовая функция.** Простая анимация вместо тяжёлой, работа в фоне контролируется. Не нагружать GPU анимациями, когда они не видны. Не использовать браузерный runtime для постоянной системной оболочки.
- **Native by design.** Системные компоненты пользуются настоящими Linux/Wayland API. Desktop-приложения остаются обычными Wayland/XWayland-клиентами.
- **Glass with purpose.** Прозрачность принадлежит уровню материала, а не самому тексту. Светлый кант обозначает границу и фокус, а не создаёт неоновую подсветку вокруг каждой карточки.
- **Quiet by default.** Отображать активное. Скрывать второстепенное до наведения, фокуса или запроса. Критические действия всегда доступны явно.
- **Project first.** Сессия агента, папка и набор окон принадлежат проекту; провайдер — только способ выполнения.
- **Human remains in control.** AI не получает безусловный доступ к системе, секретам и чужим проектам. Автоматизация опирается на ограниченные разрешения и проверяемые действия.
- **Local first, cloud optional.** Рабочий стол, настройки и управление ВМ работают без интернета; подключение к облачной модели требует сети. Локальная модель — опциональна.
- **Open and replaceable.** Обычные Linux-приложения, стандартные протоколы, не привязываться к одному AI-провайдеру или proprietary SDK без альтернативы.
- **Progressive disclosure.** Базовый интерфейс очевиден, настройка сложных возможностей открывается по необходимости.
- **Accessibility from day one.** Клавиатура, фокус, contrast, reduced motion, fallback непрозрачного материала, локализация.

### 1.4. Границы продукта

Veyl MUST поддерживать штатные пакеты Arch, системные службы, обычные приложения Linux, несколько дисплеев, современные способы ввода и возможность восстановиться после сбоя оболочки.

Veyl не обещает:

- запуск любого приложения Windows с нативной производительностью;
- совместимость со всеми GPU и ноутбуками на первой версии;
- бесплатные токены, автоматический перенос подписок Claude/ChatGPT в сторонний API;
- «две ОС на голом железе» в равноправном режиме: в Veyl Spaces гостевая ОС исполняется виртуализацией поверх основной ОС;
- безопасную изоляцию только за счёт доверия к инструкциям LLM;
- восстановление несохранённого состояния стороннего приложения без поддержки самого приложения;
- изменение или копирование интерфейсов коммерческих ОС один в один.

---

## 2. Сценарии пользователя

### UC-01. Начало работы

1. Пользователь разблокирует сеанс.
2. Открывается последний рабочий стол или выбранный чистый рабочий стол.
3. Док показывает закреплённые приложения, работающие окна и компактные бейджи активных AI-сессий согласно настройке.
4. Launcher доступен мышью и клавиатурой.
5. После выбора проекта Veyl предлагает восстановить известные окна и контекст, но не запускает новые AI-задачи без разрешения пользователя.

**Приёмка:** после входа можно открыть терминал/браузер/файлы, переключить стол и свернуть/развернуть окно, не пользуясь терминалом для системной настройки.

### UC-02. Несколько проектов и независимые агенты

Пример проектов из прототипа:

| Проект | Чат | Провайдер | Среда | Состояние |
|---|---|---|---|---|
| BugClone | Воспроизведение ошибки | Claude Code | Linux/worktree A | Работает |
| BugClone | Regression tests | Codex | Linux/worktree B | Ждёт решения |
| ContractLens | Проверка схемы | Claude Code | Linux/project B | Работает |
| RM Group | Анализ ERP | Codex | Linux/project C | Пауза/остановлен |
| Veyl | План рабочего стола | Alex | Удалённый профиль | Готово |

Один подключённый Claude может иметь несколько независимых thread/session IDs. Состояния, история, корневые папки, разрешения, расходы и лимиты различаются. При выборе чата выделяется соответствующая строка; при закрытии окна агент не останавливается автоматически. При запросе разрешения счётчик меняется во всей ОС, даже если пользователь находится в другом проекте.

**Приёмка:** в двух чатах одного провайдера параллельно выполняются независимые задачи; отправка сообщения, отмена или выдача разрешения в A не влияет на B. После перезапуска UI состояние восстанавливается из реальных данных backend.

### UC-03. Бок о бок с другой ОС

1. Пользователь открывает «Системы» → «Новая система».
2. Выбирает Linux или собственный легальный установочный образ Windows.
3. Видит доступную RAM, CPU, диск, предупреждения о расходе ресурсов и виртуализации.
4. Создаёт виртуальный диск, назначает vCPU и память, выбирает сеть и уровень общего доступа.
5. Запускает гостевую ОС в отдельном окне либо на отдельном рабочем пространстве.
6. Может переключаться между хостом и гостем, приостанавливать/выключать гостя, удалять его после явного подтверждения.

**Приёмка:** гостевая ОС имеет собственное ядро и виртуальные устройства; хост остаётся доступным. При недостатке памяти запуск запрещён или предлагается уменьшить ресурсы. Можно открыть Ubuntu и обычное приложение Arch одновременно.

### UC-04. Умное действие

Пользователь вызывает командную строку и пишет «открой BugClone, найди сессию Codex и покажи последние ошибки». Сначала выполняется локальный поиск. Для сложной формулировки ассистент формирует структурированный план и отображает действия. Разрешённое чтение локального контекста выполняется через системный API; команда, способная изменить файлы или внешнее состояние, требует политики/подтверждения. После исполнения строка показывает результат или конкретный блокер.

### UC-05. Настройки и устройства

Пользователь включает Bluetooth, подключает наушники, меняет аудиовыход, регулирует громкость и яркость с верхней панели. В полном приложении настроек можно изменить сеть, внешний вид, разрешения, горячие клавиши и режимы дока. Система отображает фактическое состояние, а не оптимистически имитирует успешное действие.

### UC-06. Восстановление

При падении shell UI перезапускается без убийства Wayland-клиентов; при падении compositor нельзя обещать полное сохранение клиентов, поэтому login manager предлагает перезапуск и восстановление списка приложений/проектов только в пределах доступных данных. Если обновление неудачно — доступна независимая rescue-среда и проверенный путь отката.

---

## 3. Продуктовый объём и релизные границы

| Возможность | P0 — Foundation | P1 — Developer Preview | P2 — Extended |
|---|---|---|---|
| Arch | устанавливаемый пакет/сеанс | тестовый live ISO / установщик | стабильные каналы, расширенная матрица оборудования |
| Wayland | окна, клавиатура, мышь, output | XWayland, multi-monitor, portals, HiDPI | HDR/VRR, оптимизация и расширенные протоколы |
| Shell | top bar, dock, launcher, lock, настройки | уведомления, быстрые устройства, темы, overview | plugins, adaptive contextual panels |
| UX | минимальная библиотека Veyl Glass | полный визуальный прототип в native | сторонние приложения и SDK |
| Проекты | локальная модель и привязка окон | восстановление, Git/worktree, чаты | расширенные workflows, синхронизация opt-in |
| AI | тестовый adapter + реальный один CLI | Claude, Codex, Alex/ext adapters | MCP tools, локальные модели, orchestration |
| ВМ | обнаружение KVM, демонстрация real Linux VM | VM manager, Linux/Windows viewer | guest app remoting, VFIO, расширенная интеграция |
| Security | отдельные UID/permissions, lock, secure IPC | policies, аудит, изоляция, секреты | расширенный threat model и hardening review |
| Performance | измеряемые budgets | profiling на целевых ПК | hardware coverage, battery optimization |

Релизная версия V1.0 не должна называться стабильной до прохождения release gates из §18. Foundation — рабочий прототип, устанавливаемый на тестовую Arch; не полноценный потребительский дистрибутив.

---

## 4. Визуальная система Veyl Glass

### 4.1. Общий визуальный язык

Матовый тёмно-синий/графитовый фон, ледяное стекло на верхней и нижней панели, легкая оптическая кромка, мягкие натуральные тени, спокойная типографика, цвет как семантика, а не декор. У элементов должна быть оптическая согласованность на разных плотностях пикселей, в светлой и тёмной теме. Обои альпийского озера из Glass IV — один из вариантов, а не обязательная единственная тема. Создать легальные оригинальные обои и отдельно хранить лицензию/происхождение каждого ресурса.

**Нельзя:** кислотные рамки, постоянные пульсации, дешёвые нативные HTML-селекты, десятки вложенных карточек, одинаково яркие все статусы, длинные подписи рабочих столов, повторяющие интерфейс объяснения, декоративные badge без функции, overblur на текстах.

### 4.2. Design tokens (логические px / dp)

Токены — стартовая точка для реализации. Корректируются после реального рендера на разных мониторах; все изменения попадают в общий token registry, а не в локальные магические числа.

| Группа | Токен | Dark | Light |
|---|---|---|---|
| Цвет | text.primary | #EDF5FA | #172D3B |
| Цвет | text.secondary | #A9BAC9 | #526C7D |
| Цвет | text.tertiary | #8195A8 | #668195 |
| Цвет | accent | #9DD9F3 | #176789 |
| Цвет | success | #84DBC0 | #087F63 |
| Цвет | warning | #F2CB91 | #966017 |
| Цвет | danger | #FF9C9F | #A52B35 |
| Цвет | outline.subtle | rgba(211,239,251,0.09) | rgba(35,71,96,0.09) |
| Материал | surface.glass | tinted + backdrop blur | light tinted + backdrop blur |
| Материал | surface.well | rgba(9,26,43,0.13) | rgba(215,231,243,0.24) |
| Материал | surface.solid | #142A3C | #E7F0F6 |
| Материал | selected | subtle tint + border | subtle tint + border |

| Категория | Значения |
|---|---|
| Grid | 4 px; основной ритм 8 px |
| Spacing | 4, 8, 12, 16, 20, 24, 32, 40 |
| Corner radius | badge 6–7, small controls 9–10, tile 12–14, composer 16–18, popover 20–22, windows 24–28 |
| Top bar | 42 dp, target 32 dp, внешние отступы 12–16 |
| Dock | 64–66 dp, иконка 28–32 dp, hit area 44–48 dp, разделитель 1 dp |
| Window header | 48–52 dp, контролы 30–32 dp, тройка/группа действий справа |
| Font | Inter либо утверждённый открытый системный шрифт с кириллицей; fallback Noto Sans; monospace для кода |
| Type scale | 10–11 meta/badge, 12 secondary, 13–14 body, 16–19 heading, 25–29 page title |
| Motion | press 100ms, hover 120–160ms, popover 160–200ms, window 180–240ms; reduced motion 0–80ms |
| Focus | контрастный outline 2 dp + логичная последовательность Tab |

Не полагаться на указание цвета без проверок: contrast измеряется на Worst Case обоев/материала. Для обычного текста цель WCAG AA 4.5:1, для крупного 3:1; критические состояния также обозначаются текстом/иконкой. На тач-интерфейсах target size SHOULD увеличиваться. Плотный размер задаёт визуальный элемент, а не обязательно кликабельную область.

### 4.3. Стекло и GPU

Glass — композиционный эффект для доверенных системных поверхностей, не захват скриншота чужих приложений из UI-процесса. Сначала сделать базовый translucent material, затем compositor-side blur ограниченной области, опциональные highlight и шум. Не обещать физически точную рефракцию Apple Liquid Glass; разработать оригинальный материал Veyl.

Три уровня:

1. **Solid** — без blur/transparency, наиболее быстрый и читаемый.
2. **Balanced** — локальный backdrop blur, статическая кромка, короткие transitions; default.
3. **Rich** — дополнительные эффекты только при наличии GPU-бюджета.

Blur обрабатывает только повреждённые области (damage tracking); уменьшать разрешение промежуточного буфера, переиспользовать кеш, не выполнять дорогостоящую обработку за закрытыми окнами. При fullscreen и отсутствии видимых overlays отключать glass pass, где возможно оставить прямой вывод. При быстром движении окна допускается ограничение blur, возвращающееся после окончания движения. Профилировать CPU/GPU, а не подбирать параметры по ощущению.

### 4.4. Бейджи и статусы

Счётчик всегда обозначает определённую величину; нельзя в одной и той же позиции показывать то число запущенных задач, то количество всех чатов без изменения подсказки.

| Место | Смысл | Правило |
|---|---|---|
| Док «Проекты» | running + waiting | число скрывается при 0; amber если есть waiting |
| Док конкретного агента | его running + waiting | число, tooltip и доступный label; 99+ при overflow |
| Sidebar проекта | общее число его чатов | небольшое нейтральное число; отдельный amber dot при pending |
| Filter «В работе» | running в текущем scope | count и status label |
| Верхний smart bar | running и отдельный waiting | не объединять 2 смысла в один badge |
| Notifications | непрочитанные уведомления | сброс при mark read, не при случайном hover |

Внутренний badge: min-width 19 dp, height 19 dp, 10–11 dp tabular nums, radius 6–7, паддинг 4–5. Badge дока 17–19 dp, не закрывает смысловую часть иконки. Числа и окончания локализуются (1 чат, 2 чата, 11 чатов). Индикация состояния не вызывает скачки размеров строки.

Состояния: idle/queued (нейтральный контур), running (зелёный/голубой), waiting (янтарный), paused (серый), done (спокойный зелёный), failed (красный + конкретная причина), cancelled (нейтральный). Цвет не единственный сигнал.

### 4.5. Компоненты и взаимодействия

Создать переиспользуемые QML-компоненты: GlassSurface, IconButton, WindowControl, StatusBadge, CountBadge, SegmentedControl, Avatar, ProjectGlyph, Toggle, Slider, ChoiceMenu, SearchField, Popover, Dialog, Toast, NotificationCard, TaskCard, PermissionCard, ChatComposer, ProjectRow, SessionRow, ResourceMeter, Skeleton, EmptyState, InlineError.

Для каждого компонента документировать default/hover/pressed/focus/disabled/loading/success/error, минимальную ширину, content overflow, RTL readiness, keyboard handling и accessible name. Состояние disabled должно иметь причину рядом или в подсказке, если без неё пользователь не понимает, что делать. Клавиша Esc закрывает верхний слой (подменю, popover, modal), а не всё окно. Click outside закрывает popover, но не диалог подтверждения опасного действия.

ChoiceMenu — собственный визуальный компонент, а не стилизация системного выпадающего select через CSS. Поддерживать Home/End, Up/Down, Enter, Esc, typeahead, фокус и aria/AT-SPI-эквиваленты. Не использовать кастомный компонент, если нет доступа с клавиатуры.

### 4.6. UI приёмка

- Размеры иконок одинакового оптического веса, несмотря на разные векторные границы.
- Текст ошибочных/длинных значений не перекрывает control, badge или другое окно.
- 100%, 125%, 150%, 200% scale: без обрезанных кнопок, неверных координат и размытой растровой графики.
- Минимум на 1280×720, 1920×1080, 2560×1440, 4K, ultrawide; narrow split window; затем два монитора разных DPI.
- Светлая, тёмная, solid и high-contrast темы. Визуальные regression-снимки ключевых экранов в CI.
- Без внешних веб-шрифтов, remote wallpaper URL и обязательного сетевого запроса для оболочки.
- Original icons/wordmark с инвентаризацией ресурсов и проверкой лицензий; сторонние бренды используются только как идентификаторы соответствующих подключений с учётом их trademark guidelines.

---

## 5. Desktop UX и системные экраны

### 5.1. Desktop и top bar

Три зоны компактной панели:

- слева: Veyl menu, столы с короткими метками `1 2 3 4` либо иконками, overview; название проекта в tooltip при необходимости;
- центр: Smart Activity — компактный индикатор активных чатов, запросов, длительной системной операции; при отсутствии событий спокоен;
- справа: поиск, сеть, Bluetooth/аудио/батарея, уведомления, время. Статусные иконки отражают реальное состояние, неизвестное значение — не ложные проценты.

Smart Activity opens popover, сгруппированный по типу: «Нужно решение», «В работе», «Недавние». Клик на запрос открывает конкретный чат/операцию, а не настройку общего провайдера. Фоновая работа не обязана менять верхнюю панель каждую секунду; применять coalescing и приоритеты. Скрытый popover не обновляет DOM/QML scene без причины.

### 5.2. Dock

Один плавающий dock внизу с логическими группами:

1. Launcher и overview.
2. Закреплённые и запущенные приложения (иконка, опциональная вкладка).
3. Отдельные окна активных чатов (в режимах active/tabs).
4. Закреплённые агенты с количеством активных чатов.

Режимы: Icons only / Active label / All open tabs / Running only. Режим всех агентов / только активные / скрытые. Приложение с несколькими окнами: клик выводит последнее активное окно, повторный клик по уже активному может сворачивать; при нескольких окнах hover/secondary click открывает список. Явный выбор конкретного окна всегда возможен. Свернуть ≠ закрыть; закрыть чат-окно ≠ остановить выполнение. Меню: показать, свернуть, развернуть, полный экран, переместить на стол, закрепить/открепить.

Badge обновляется из backend read model и не хранится в QML отдельно. При нехватке ширины скрывать подписи, объединять overflow окон в «+N», не сжимать иконки до нечитаемого размера. Dock не перекрывает активное fullscreen-приложение; автоскрытие — опция, открытие по краю с задержкой, keyboard fallback. Reduce motion отключает масштабирование при наведении.

### 5.3. Управление окнами — Veyl Flow

- Floating, maximize, minimize, close, fullscreen, snap left/right и grid; drag/resize мышью, касанием по доступности.
- Автоматическое tiling по желанию, а не обязательное.
- Layouts: 2/3 panes, IDE+terminal+chat, fullscreen focus mode. Сохранять геометрию в логических координатах относительно output; при исчезновении монитора переносить окно в видимую область.
- Workspaces динамические, отдельные от projects: проект может занимать один или несколько столов, стол может содержать разные проекты. Нельзя привязывать данные чата к номеру стола.
- Move window to workspace/output; keyboard navigation; обзор (плитки с превью только если поддерживается безопасно).
- Fullscreen — реально весь выбранный output, без shell chrome; maximize — рабочая область с вычетом exclusive zones. Overlay для разрешения показывается только согласно политике/настройке, не крадёт фокус.
- Окна третьих приложений используют согласованные client/server decorations там, где это возможно. Не пытаться произвольно подменять внутренний UI стороннего приложения.
- Focus tracking, no focus stealing by background windows, activation tokens, modal relationships, transient dialogs. Один output не забирает фокус другого неожиданно.
- Кнопка закрытия шлёт протокольный запрос, давая приложению сохранить данные; force stop — отдельное действие с предупреждением.

### 5.4. Universal Command

Горячая клавиша Super+Space (настраивается), поиск без предварительного AI-запроса.

Категории: Applications, Projects, Chats, Files/Recent, Settings, Commands, VMs. Локальный ранжированный поиск: exact/prefix/fuzzy + recent/frequency. Список результатов клавиатурный, группированный, доступен offline. File index opt-in, исключение secrets/build/cache и гостевых volume по умолчанию. AI option появляется отдельно: «Спросить Alex/выбранного агента».

Examples: «Bluetooth», «BugClone», «Codex regression», «Новая Ubuntu», «перейти на стол 2». Команда должна содержать доступные typed actions; неопознанная команда не превращается в выполнение shell-текста.

### 5.5. Lock screen / login / power

Lock screen — фон, часы, дата, профиль пользователя, индикаторы ограниченного состояния батареи/сети, поле безопасной аутентификации. Не показывать содержимое чатов, запросов и рабочих файлов без явного opt-in. Никаких секретов в логах. Возможность выбрать профиль блокировки уведомлений.

Различать login (display manager/PAM) и lock (защищённая блокировка уже активного Wayland-сеанса). Unlock только после подтверждённой системной auth; при падении locker экран остаётся защищённым. Нельзя просто рисовать полноэкранное окно на верхнем слое. В реализации изучить ext-session-lock-v1 [R12] и гарантировать защищённое состояние на всех outputs. Power actions: Lock, Suspend, Restart, Shut down, Logout; состояние ВМ и активных задач учитывается, destructive stop требует подтверждения. Lock/kill процессы пользователя не выдаются AI как автоматические разрешения.

### 5.6. Notifications

Центр уведомлений: unread count, группировка по приложению/проекту, mark read/dismiss, DND, история с ограничением retention. Urgency: low, normal, critical. Permission requests отображаются отдельной группой и не теряются при очистке истории. На lock screen по умолчанию скрывать содержимое. DND подавляет обычные toast, но не теряет pending approvals; пользователь может настроить исключения.

Уведомление содержит источник, время, действие, redirect к объекту и понятный fallback, если сессия удалена. Никаких ложных «подключено» до подтверждённого события системы.

### 5.7. Quick controls

- Wi-Fi: on/off, реальные сети, текущее подключение, подключить/забыть, пароль через защищённую форму, captive portal error.
- Bluetooth: on/off, paired/available, connect/disconnect, pairing/PIN, audio profile/states; поддержка возможностей оборудования.
- Audio: volume, mute, default sink/source, devices, per-app mixer, mic permission indicator.
- Brightness: ручное регулирование при поддержке, fallback отсутствия backlight, display scaling в Settings.
- Battery/power: заряд, charging, ETA только если доступен, профиль питания, suspend.
- Night light, DND, screenshot/recording tools с подтверждением.
- Full Settings открываются из соответствующего блока; переключатель показывает busy/pending до result, при сбое возвращает подтверждённое состояние.

### 5.8. Системные Settings

Sidebar с компактными категориями: General, Appearance, Desktop, Displays, Workspaces, Keyboard/Mouse, Devices, Network, Audio, Notifications, Agents, Projects, Systems/VMs, Privacy/Security, Applications, Updates, About/Diagnostics.

Детальные страницы — нативные формы, custom selects/ranges, live preview темы, reset, search по settings. Каждый параметр описывает реальный effect, default, scope (user/system), безопасный fallback. Применение параметров с риском black screen (resolution/scale) требует timed confirmation и автоворота; системные изменения через authorization. Locale ru/en, дата/время, units; основной текст UI хранить в translations, не зашивать по проекту.

### 5.9. Базовые приложения

Не писать собственный браузер, плеер, IDE и офисный пакет в первой версии. Реиспользовать Linux-приложения по desktop entries и стандартным MIME handlers. Поставить/предложить файловый менеджер, терминал, текстовый редактор, браузер, просмотрщик изображений/PDF, архиватор и calculator; выбрать совместимые пакеты, лицензии и Wayland support. Native lightweight system apps: Settings, Projects, VM Manager, System Monitor, App/Update Center.

Системный монитор: реальные CPU load per core, память, диски, network, процессы, GPU where available, отдельные категории VMs/agents. Не смешивать выделенную RAM VM и фактически resident PSS/QEMU overhead. Не обещать GPU metrics на всех драйверах.

---

## 6. Projects — модель работы пользователя

### 6.1. Объекты

- Project: стабильный ID, имя, root path (обязательная проверка доступа), description, color/icon, tags, configuration, default workspace, trusted state, repo metadata, default agent/runtime policy.
- Session: независимый последовательный диалог, project_id, agent_profile_id, provider_session_ref, cwd/worktree, status, updated time, pinned, settings.
- Run: один конкретный запуск/turn/операция внутри session, run_id, start/end, state, logs, artifacts, limits, provider ref.
- Task/Artifact: структурированные результаты, diff, ссылочный путь, тестовые отчёты, attachments; не путать текст ответа и реальные файлы.
- Layout: список project windows (app ID + safe launch args + preferred geometry), workspace/output preferences.
- PermissionRequest: точное действие и контекст, один запрос привязан к run и session.

У проекта может быть несколько root directories только после явного разрешения. Удаление карточки проекта не удаляет рабочую папку, git repo и гостевую ВМ автоматически. Предусмотреть отдельное подтверждение для permanent delete данных приложения. Архивирование сохраняет историю, прекращение active run выполняется отдельно.

### 6.2. Окно Projects

Glass IV — визуальный референс: слева all projects и список проектов с нейтральными badge, справа выбранный scope:

- заголовок + краткая сводка, «Новый чат»;
- только при наличии pending — компактная actionable карточка, переход к запросу;
- tabs/segments All / Running / Needs decision / Paused / Done / Failed (если есть ошибки), count по текущему scope;
- список чатов: иконка провайдера, короткий title, проект/provider/task preview, state, время или determinate progress, действия hover + keyboard menu;
- search по заголовкам/проекту/провайдеру; history search opt-in и локальный; сортировка по активности/названию, pinned сначала;
- пустой state с одной следующей кнопкой: создать чат или сбросить фильтр;
- выбор элемента открывает независимую conversation window, не переписывая другой чат.

Для narrow window sidebar превращается в иконки, затем accessible popover/selector; статус и критические действия не исчезают без альтернативы. Не использовать nested buttons/невалидную accessibility structure.

### 6.3. Conversation window

- Слева список чатов, группировка по project, searchable, pinned; справа выбранная conversation. Нажатие открывает/активирует окно соответствующей session. На узком окне sidebar скрыт с доступным переключателем.
- Header: breadcrumb project → agent, title, state, actions. Никаких длинных «рабочий стол №...».
- User message справа, ассистент слева с avatar, спокойная типографика, copy/retry/edit только когда действительно поддерживаются.
- Streaming output без потери выделения текста и скролла пользователя; auto-scroll только если пользователь находится у нижней границы. Ошибки вывода не ломают всю историю.
- Markdown/code blocks, syntax highlight, code copy, expandable tool calls/terminal output, test summary, файлы и diff. Рендер безопасный: не выполнять HTML/JS из сообщения.
- Composer: placeholder по агенту, multiline, draft per session, Enter send, Shift+Enter newline (перенастраивается), send disabled если пусто, Stop/Cancel при поддержке, attach file с permission и видимым scope.
- Статус задачи: настоящие provider/tool events; progress indeterminate там, где backend не сообщает измеримый denominator. Никаких красивых придуманных «64%» для произвольного LLM-ответа.
- Approval card: действие, файлы/ресурсы, точные последствия, risk label, Allow once / Deny / scope-specific policy (если разрешено); изменение запроса после подтверждения инвалидирует его.
- Read-only/finished/failed: состояние и понятное действие. Закрытие окна сохраняет черновик, а активный run продолжается, пока это предусмотрено политикой.

### 6.4. Git и конкурентная работа

Если несколько агентов пишут в один репозиторий, default strategy — отдельный Git worktree/branch per write-capable session (для Git-проектов). Пользователь выбирает базовую ветку/commit, видит mapping worktree, изменения, uncommitted diff. Нельзя silently checkout, reset, force push, overwrite dirty working tree. Non-Git: read-only concurrent или отдельная рабочая копия; при shared-write показывать действие/конфликт и брать scoped locks, где требуются. Merge/commit/push — отдельные управляемые операции с разрешениями. Veyl не должен автоматически объединять непроверенные результаты разных агентов.

При переключении проекта не уничтожать runtime. Законченные сессии могут архивироваться, активные — не удалять незаметно. Восстановление layouts открывает известные приложения только с согласованными arguments и не переотправляет предыдущий AI prompt.

---

## 7. Архитектура системы

### 7.1. Основной выбор стека

Предлагаемая целевая архитектура (ADR-001/002, окончательно утвердить после spike):

| Слой | Выбор | Причина |
|---|---|---|
| Base distro | Arch Linux, официальный kernel + опциональный LTS | rolling base и пакетная экосистема; не форк ядра |
| Compositor | Rust + Smithay + Wayland | собственная логика управления окнами и графическим бюджетом |
| Compositor platform | DRM/KMS/GBM/Mesa, libinput, libseat/logind, EGL/GLES backend по результату spike | direct output + input + nested dev |
| Native shell | Qt 6 / QML / Qt Quick, отдельный процесс | быстрый GPU-oriented UI, анимации, accessibility; не Electron |
| Системные services | Rust (Tokio, D-Bus/zbus, serde) | типизированные контракты, выполнение независимо от UI |
| UI ↔ core | локальный D-Bus/Unix socket; JSON/typed DTO только для внутренних сервисов | authoritative state и события |
| User DB | SQLite WAL + migrations | local-first, offline, transactions |
| Secret storage | Secret Service/libsecret совместимый backend или проверенный system keyring | ключи не в JSON/SQLite plaintext |
| VMs | KVM/QEMU + libvirt | полноценные guest OS с отдельным kernel, resources |
| Audio | PipeWire + WirePlumber | управление звуком/устройствами и media integration |
| Network/Bluetooth | NetworkManager, BlueZ через D-Bus | существующие Linux-сервисы вместо нового network stack |
| Power/Auth | systemd-logind, UPower, polkit, PAM via trusted auth helper | системные политики и авторизация |
| Portals | xdg-desktop-portal + backend Veyl | диалоги/разрешения sandboxed apps и screencast |
| Packaging | PKGBUILD, pacman/libalpm, signed Veyl repo, archiso | стандартный Arch workflow |
| Tests | Rust unit/integration tests, QML tests, nested compositor fixtures, VM matrix | детерминированные проверки |
| Dev docs | Markdown + ADR + API schema + UI gallery | читается разработчиками и агентами |

Не предполагать, что Smithay предоставляет готовый window manager: compositor policy, scene, effects, UX, compatibility и протоколы нужно разработать. Qt Quick используется как клиент системных поверхностей; native window blur реализуется в compositor. GPU-ориентированная модель scene graph описана в [R11]. Перед выбором Qt провести license review (включая способы динамической линковки, используемые модули и распространяемые компоненты). При блокере рассмотреть Rust-native toolkit на проверенных Wayland/AT-SPI capabilities — не менять стек без ADR.

### 7.2. Диаграмма компонентов

```mermaid
flowchart TB
    User[Пользователь]
    UI[Veyl Shell / Settings / Projects / VM Manager]
    Flow[Veyl Flow — Wayland compositor]
    UDB[(SQLite: user state)]
    Core[Veyl Core — user service]
    Agent[Veyl Intelligence — agent supervisor]
    Runtime[Per-run sandbox / worktree]
    VM[Veyl Spaces — VM broker]
    Sys[Privileged system broker + polkit]
    Guest[QEMU/KVM guest systems]
    Ext[Claude / Codex / Alex / Custom]
    Linux[Arch / systemd / kernel / drivers]
    Apps[Native Wayland / XWayland apps]
    User --> UI
    UI <-->|Typed IPC + events| Core
    UI <-->|Trusted shell protocol| Flow
    Apps <-->|Wayland / XWayland| Flow
    Core <--> UDB
    Core <--> Agent
    Core <--> VM
    Core --> Sys
    Agent --> Runtime
    Runtime <--> Ext
    VM <-->|libvirt| Guest
    Sys --> Linux
    Guest --> Linux
    Flow --> Linux
```

**Process boundaries:**

- compositor отвечает за output/input/scene, не за AI, SQL, HTTP и VM orchestration;
- shell UI отвечает за rendering, user interaction, no root; при падении перезапускается;
- core user service владеет persistent model, resolver, event bus, subscriptions, политики пользователя;
- agent supervisor управляет состоянием run, лимитами, adapter lifecycle, approval routing, но не root;
- VM broker использует авторизованные libvirt methods; no arbitrary hypervisor commands from UI;
- privileged broker минимальный, ограниченный whitelist actions, проверка caller, polkit; без запуска произвольной команды;
- database/event writes централизованы, QML не пишет таблицы напрямую;
- secrets хранятся отдельно от журнала и доступ выдаётся конкретному runtime.

### 7.3. Сеансы и процессы

```text
login manager
  └─ veyl-session (systemd user/session orchestration)
      ├─ veyl-compositor
      ├─ veyl-shell
      ├─ veyl-core.service
      ├─ veyl-agent.service
      ├─ veyl-portal backend
      └─ optional veyl-vm user frontend / clients

system services (separate authorization)
  ├─ systemd-logind / PAM / polkit
  ├─ NetworkManager / BlueZ / PipeWire (user services where applicable)
  ├─ libvirt + QEMU/KVM
  └─ veyl-systemd-broker (only typed privileged actions)
```

Не делать неограниченный root daemon, аутентифицирующий пользователей по одной строке «agent says trusted». Системные агенты Linux продолжают работать как раньше. System/user units имеют понятный restart policy, rate limiting, logs. Не запускать AI/VM manager при каждом boot, если они не нужны: lazy activation.

### 7.4. Compositor implementation

Этап compositor spike:

1. Nested backend внутри существующей Wayland-сессии или тестовой ВМ.
2. xdg-shell toplevel/popup, input focus, damage + frame callbacks, buffer handling.
3. window states, layout/snap, cursor, outputs, hotplug, scale, keybinds.
4. Real DRM/KMS backend на целевом hardware, fallback renderer, XWayland, recovery.
5. Доверенные shell surfaces и layer/effect protocol.
6. Lock, portals, clipboard/data device, input methods, screencast and multi-monitor.

Поддержка протоколов выбирается по актуальной версии Smithay/Wayland protocols. P0: wl_compositor, wl_subcompositor, seat/output, xdg-shell, data-device, shm/dmabuf as supported. P1: activation, fractional scale/viewporter, decoration, output management as appropriate, layer-shell или отдельный internal shell protocol, presentation timing, session lock; accessibility/IME/text input compatibility. Protocol feature matrix должна показывать implemented/tested/unavailable, а не только «включили crate feature».

Compositor-owned trusted API: enumerate windows для shell, switch/focus/move/close, workspace mapping, dock thumbnails только для authorized shell, screen capture через портал. Стороннее приложение не получает глобальный список окон/ввод через внутренний сокет. Нельзя доверять произвольному app_id как удостоверению процесса. Trusted client authentication — отдельная контролируемая связь с проверкой peer process/session и lifecycle, а не публичный секрет в environment.

### 7.5. IPC и синхронизация состояния

Внутренние интерфейсы версионировать; рабочее пространство разделять по session/user scope. D-Bus для системных сервисов и интерфейсов, для частого compositor state использовать typed local socket и coalesced updates. Протокол messaging:

- request_id UUID, version, method, params, auth context (derive from peer credentials, never trust client-supplied uid);
- response: result или typed error (code, user_message, details non-secret, retryable);
- event: monotonically increasing sequence per stream, source_id, revision, timestamp, payload;
- reconnect: fetch read snapshot with revision, replay missed events or resync if retention exceeded;
- потенциально неоднозначное повторение мутации: idempotency_key + проверка предыдущего результата;
- timeout/cancel, backpressure, bounded payload, validate schema, overflow/drop only for ephemeral telemetry;
- sensitive fields redacted; ни один API не отдаёт API key по default.

Спецификация API ниже — предлагаемые методы Veyl, а не существующие методы Smithay/libvirt/провайдеров.

```json
{
  "v": 1,
  "id": "req-uuid",
  "method": "sessions.start_run",
  "idempotency_key": "run-request-uuid",
  "params": {
    "session_id": "session-uuid",
    "prompt": "Проверь тесты API",
    "mode": "read_only",
    "attachments": []
  }
}
```

```json
{
  "v": 1,
  "seq": 421,
  "type": "run.approval_required",
  "project_id": "project-uuid",
  "session_id": "session-uuid",
  "run_id": "run-uuid",
  "revision": 7,
  "payload": {
    "approval_id": "approval-uuid",
    "kind": "file_write",
    "target": "tests/test_api.py",
    "summary": "Изменить тестовый файл",
    "expires_at": "2027-01-01T00:15:00Z"
  }
}
```

Основные методы:

| API namespace | Методы (примеры) |
|---|---|
| flow | list_windows, activate, minimize, maximize, fullscreen, move, snap, list_workspaces, switch_workspace |
| projects | create, update, archive, list, attach_root, save_layout, restore_layout |
| sessions | create, list, pin, move, archive, get_history, save_draft, start_run, stop_run, resume, get_artifacts |
| approvals | list_pending, inspect, decide, revoke_policy |
| providers | list, add, configure, validate, connect, revoke, capabilities |
| vm | capabilities, list, create, start, pause, resume, shutdown, force_stop, update_resources, snapshot, delete |
| devices | list_networks, connect_network, pair_bluetooth, set_audio_output, set_brightness, etc. |
| settings | read, update, watch, reset |
| notifications | list, mark_read, dismiss, set_dnd |

Errors: INVALID_ARGUMENT, NOT_FOUND, CONFLICT, UNAUTHORIZED, APPROVAL_REQUIRED, UNSUPPORTED, INSUFFICIENT_RESOURCES, PROVIDER_UNAVAILABLE, TIMEOUT, BUSY, IO_ERROR, CANCELLED. UI must show cause + next safe action where possible. Unsupported action is disabled or omitted with a reason, not faked.

---

## 8. Veyl Intelligence — AI platform

### 8.1. Не монолит, а платформенный слой

AI — обычная опциональная часть ОС, не замена оконному менеджеру. Пользователь подключает несколько профилей и может открыть неограниченное логическое число чатов с разумным лимитом одновременных runs. Каждый профиль имеет provider kind, auth method, runtime/environment, supported capabilities, model config, network rules, permissions, quota/concurrency limit, default CWD policy, pin. Несколько профилей одного типа допустимы (личный и рабочий аккаунт, разные endpoints).

Supported profiles:

| Provider | Способ связи | Что хранится |
|---|---|---|
| Alex | пользовательский API/bridge или гостевой runtime | endpoint, capability handshake, secret reference; протокол уточняется владельцем Alex |
| Claude | Claude Code CLI/официальный SDK или Anthropic API | adapter config, provider session ID, secret/auth reference |
| Codex | Codex CLI/документированный SDK или OpenAI API | adapter config, provider session/thread ID, secret/auth reference |
| Custom | подписанный/явно доверенный adapter с Veyl interface | adapter manifest, permissions, version |
| Local model | локальный сервер inference, например совместимый API | endpoint/model/capability, ресурсные ограничения; P2 |

Никакой автоматической подмены провайдеров; если Claude недоступен — сообщить и предложить другой профиль осознанно. В профиле «Claude Code» не имитировать API ключ, если выбран другой способ авторизации; пользователь логинится по официальному методу провайдера. Подписки, API-тарифы, rate limits и учёт расходов — разные вещи. Не эмулировать нелегальные клиентские протоколы, scraping UI и хранение чужих cookies.

### 8.2. Adapter contract

Общая реализация Rust trait или versioned RPC между внешним adapter и supervisor:

```rust
// Conceptual contract; types/error handling to be defined in crates/contracts.
trait AgentAdapter {
    async fn probe(&self) -> Result<AdapterInfo, AdapterError>;
    async fn validate(&self, profile: ProfileRef) -> Result<Capabilities, AdapterError>;
    async fn start(&self, ctx: RunContext) -> Result<RunHandle, AdapterError>;
    async fn resume(&self, ctx: ResumeContext) -> Result<RunHandle, AdapterError>;
    async fn cancel(&self, run: RunId) -> Result<(), AdapterError>;
    async fn decide(&self, decision: ApprovalDecision) -> Result<(), AdapterError>;
    // streaming event channel is bound to RunHandle
}
```

Capability declaration includes:
- streaming_text, structured_tool_events, session_resume, cancel, cooperative_pause;
- interactive_approvals, file_attachments, model_selection, usage_reporting;
- supported execution modes; supported environment isolation;
- version, feature flags, protocol revision.

Adapter normalizes provider events to Veyl event schema, preserves original structured event (redacted/limited), and reports unknown events safely without misclassifying them. Does not expose model private scratchpad/reasoning as chat text. No guessing successful file changes from natural-language claims; tool/file observation is source of truth when available.

CLI adapter MUST launch process using argv (no concatenated shell injection), explicit approved working directory, sanitized environment and bounded IO. Structured JSON/JSONL streaming with incremental parser; stderr separate; process group, cancellation, child process cleanup, test timeout and output limit. Provider versions pinned in CI. Probe installed versions and feature flags before enabling options; unsupported flags never blindly passed. In particular Codex has documented machine-readable JSONL noninteractive mode, and Claude Code has print/stream JSON formats, but exact flags and approval/resume behavior depend on installed versions and integration mode. Validate against current official documentation [R7–R9]. Do not equate structured output with real-time permission support.

### 8.3. Alex bridge

Alex is the user's existing agent. Its internal implementation and API are not known at this point. Support via one of three user-approved integration modes:

1. Local executable/daemon adapter, working directory/runtime constraints.
2. Remote HTTP or WebSocket bridge with mutually authenticated session/token, TLS, least-privilege tools.
3. Agent service inside Veyl Spaces Linux VM, using guest agent channel or secure authenticated network.

Proposed handshake and envelope:

```json
{
  "protocol": "veyl.agent.v1",
  "agent": "Alex",
  "version": "adapter-version",
  "capabilities": {
    "streaming_text": true,
    "session_resume": true,
    "interactive_approvals": false,
    "cancel": true
  }
}
```

Example bridge operations: handshake, create_session, start_run, run_events, cancel, resume, approval_response, health. Provide reference adapter mock and OpenAPI/JSON Schema before integrating Alex. Bridge endpoint never gets host file access automatically; all tool access mediated by policies and scoped grants. No assumptions that Alex can run in guest or expose a particular endpoint until tested. Offline/timeout state with reconnect exponential backoff and authentication revalidation.

### 8.4. Per-session state machine and supervision

Session is long-lived; run is an execution instance. State machine per run:

```mermaid
stateDiagram-v2
    [*] --> queued
    queued --> starting
    queued --> cancelled
    starting --> running
    starting --> failed
    running --> waiting_approval
    waiting_approval --> running: exact approved request
    waiting_approval --> cancelled: deny or cancel policy
    waiting_approval --> failed: provider/session failure
    running --> cancelling
    waiting_approval --> cancelling
    running --> completed
    running --> failed
    cancelling --> cancelled
    cancelling --> failed
    running --> paused: only supported cooperative pause
    paused --> running: resume supported
    paused --> cancelling
    completed --> [*]
    failed --> [*]
    cancelled --> [*]
```

Pause is NOT a universal capability. If provider does not support genuine resumable pause, UI displays «Остановить» or «Отменить» and optionally «Продолжить из сохранённого контекста» only if resume exists. Don't SIGSTOP arbitrary active network subprocess as a fake safe pause. Denied action may cause provider to continue alternative steps or stop; state transition must follow actual event/policy. If provider state uncertain after crash, mark interrupted/unknown, reconcile; do not silently assume running/done or reexecute mutating action.

Every run:
- assigned id before process starts; process identity linked to systemd scope/cgroup and provider ref;
- stdout event reader, stderr log, watchdog, cancellation;
- default sequential runs per a session, configurable global concurrency and per provider;
- session message queue/backpressure; explicit handling when rate limited;
- worker pool not one process per idle chat;
- persist lifecycle and terminal outcome;
- network/time budget and resource limits; slow/unknown provider shown as such;
- UI restart doesn't affect agent; logout behavior configurable with safe default stop of local interactive jobs; background persistence only if explicitly enabled and authorized.

### 8.5. Permissions and approval broker

User grants capabilities, not unrestricted shell:
- project.read, project.write (path scope, allowed worktree), project.diff;
- command.exec (allowlisted commands/args or bounded policy), network.request (destinations), git.commit/git.push scope-specific;
- files.open/import (portal), screen.capture, clipboard access (user gesture);
- vm.start/stop (specific VM), app.open/window actions (typed only).

No automatic escalations. Always deny requests outside scope. Distinguish read-only/workspace-write/no network policies, default least privilege. Authorization policy is applied externally in the runtime sandbox as well as provider capabilities; instructions to model are not enforcement. Host full access only as explicit advanced option within a separate trusted environment, never auto-granted by prompt.

Approval record: request_id, session_id, run_id, capability, exact normalized target/action hash, expiry, actor, decision, revision, policy_ref, time, actual result event. Allow once tied to specific hash; changes invalidate grant. UI shows what, where, why, and who. If provider doesn't support native interactive handoff, run in a restricted mode, stop/return a structured user-facing request and rerun with narrower approved permissions using documented mechanism. Never fake approval by skipping provider prompts or bypassing sandbox.

Critical operations (install packages, change system config, device settings with system privileges, destructive VM action, delete files outside worktree, send credentials) require explicit user confirmation/system authorization; some are not exposed to agents at all. Veyl policy denies credential disclosure, root commands, global screen access and arbitrary file movement by default. Prompt injection from repo/web/terminal/MCP output never overrides policy.

### 8.6. Tool APIs, MCP and workflows

MCP support P2 or after first real adapter:
- trusted manifest version and transport type, local subprocess or authenticated remote;
- list tools/resources, typed JSON Schema; explicitly approved server installation;
- per-server and per-tool capability declaration, timeouts and output limits;
- no automatic execution from untrusted project config;
- allow policies, user-visible logs, revoke/disconnect;
- no raw tools from network forwarded straight to privileged broker.

System actions implemented as structured tools. Example:

```json
{
  "tool": "project.open",
  "arguments": {
    "project_id": "project-uuid",
    "layout_id": "layout-uuid"
  }
}
```

Flow can compose read-only tasks, then display plan with step list, allow user to cancel. Multi-agent delegation is opt-in, bounded by project scope, shared budget and explicit agent selection. Separate results; no background agent spawning from untrusted prompt.

### 8.7. Local isolation and resources

Use Linux sandbox/runtime with restricted filesystem mounts + network policy (e.g. bubblewrap if suitable after threat model, user namespaces as supported, separate runtime env), and/or dedicated VM for stronger boundary. cgroups v2/systemd scope for CPU/memory/IO/accounting; limit fork/output. cgroups are resource control, not a security sandbox. For local CLI agents that require writing repos, mount approved worktree writable and other host paths inaccessible/read-only where necessary. Store tokens outside mount unless needed; inject narrowly for supported auth flows, not into prompts/logs. Provider network use scoped by policy; if sandbox cannot enforce network restriction with available architecture, do not advertise that policy as enforced.

### 8.8. Usage and privacy

Show tokens/cost only from actual provider reports/known estimates clearly labeled, per profile/session/project where available. API metering vs CLI subscription may differ; don't invent costs. Budget guard estimates and explicit user limits; handle rate-limit/denials. No cross-project prompt history to same model automatically; user controls references. Local SQLite history by default, optional export/clear, retention; encrypted disk if enabled. Search indexes local history only opt-in, exclude secrets. No mandatory telemetry. If diagnostics upload, preview redacted payload and ask consent.

AI history import/export versioned JSON/Markdown, structured logs optional, no tokens. Handle provider-resume unsupported with a new chat / explicit summarized context only when authorized. Never duplicate provider sessions on crash based on the latest thread heuristic.

## 9. Veyl Spaces — полноценные гостевые ОС

### 9.1. Что именно реализуем

Хостом остаётся Veyl/Arch. QEMU/KVM запускает гостя с собственным ядром, памятью, vCPU, виртуальным диском, виртуальной сетью и устройствами. В отличие от контейнера, гостевая Ubuntu/Windows загружает самостоятельную операционную систему. Хост не превращается в dual boot: виртуальная машина управляется из Veyl и работает параллельно с остальными приложениями.

CPU/vCPU — планируемые процессорные ресурсы, а не автоматически эксклюзивные физические ядра. Dedicated affinity/pinning — расширенная опция. RAM задаётся как guest memory budget, дополнительно существует overhead QEMU и хоста. Диск обычно file-backed volume, не нужно выделять физический раздел; advanced raw/block device — отдельный рискованный режим, не default. Делить GPU между гостями универсально нельзя: возможности зависят от hardware/драйверов; GPU passthrough может лишить хост соответствующего устройства.

Использовать libvirt domain/storage/network APIs и проверяемую матрицу capabilities; libvirt XML позволяет задавать ресурсы гостя [R5]. Не строить hypervisor с нуля, не запускать QEMU через shell string из UI. Гостевой экран через локальный viewer (SPICE/VNC в зависимости от поддержки и политики). USB, clipboard и shared folders выключены по умолчанию либо требуют опций пользователя.

### 9.2. VM wizard

1. Preflight: CPU virtualization capability, /dev/kvm permissions, libvirt availability, installed firmware, storage, текущая память/резерв, доступность GPU/USB options.
2. OS template: Ubuntu/Linux generic, Arch/Fedora, Windows 11, custom ISO; шаблоны — набор рекомендованных устройств, не встроенные сторонние ISO.
3. Выбор локального ISO пользователя или официальный безопасный источник с проверяемой checksum/signature там, где доступна; лицензия Windows и стороннего ПО — пользователя. Не включать нелицензионные образы/активацию.
4. Name, vCPU, RAM, virtual disk, storage location, qcow2 (thin) или выбранный формат, optional UEFI/TPM if supported/required.
5. Network: no network / NAT (рекомендуемый default для обычного гостя) / bridged advanced (явное согласование и предупреждение об exposure).
6. Isolation: default deny shared clipboard/folders/USB, optional read-only file share, отдельные allow-list.
7. Review: итог реальных ресурсов, влияет ли VM на хост/батарею, disk reserve, advanced options. Create with idempotency token.
8. Start/boot. Status includes creating, booting, running; no hardcoded percentages без измерения.
9. User chooses «Open desktop», «Open guest terminal» if supported, «Move to workspace», «Pause», «Shutdown».

### 9.3. Resource ledger и admission control

Veyl broker проверяет актуальные данные Linux (/proc/meminfo/available + cgroups/pressure, CPU online topology, disk available), состояние всех управляемых ВМ, unmanaged VM detection where feasible, configured overhead. Предлагаемый default reserve RAM:

```text
host_reserve = max(4 GiB, 0.20 * installed_RAM)   # policy, tune on target hardware
projected_commit = running_vm_allocations
                 + candidate_guest_ram
                 + candidate_overhead
                 + reserved_host_headroom
```

Проверка должна учитывать уже выделенную память ВМ и фактически доступную memory без double count. Conservative admission: потребность candidate guest + overhead не превышает текущий reclaimable free headroom с оставленным reserve; sum configured allocations не превышает бюджет хоста, unless explicit advanced overcommit. Данные измеряются прямо перед commit запуска, исключить гонку двух одновременных start через reservation transaction. Использовать общую блокировку/lease admission controller и reconcile с libvirt после ошибки.

Example (не benchmark): host 32 GiB RAM, 12 logical CPU, 1 TiB SSD.

| VM | Allocate RAM | vCPU | Disk max | Режим |
|---|---:|---:|---:|---|
| Ubuntu · Alex | 8 GiB | 4 | 64 GiB | lightweight agent workspace |
| Windows guest | 10 GiB | 4 | 120 GiB | optional licensed OS |
| Host reserve | ≥6.4 GiB целевой резерв | scheduler headroom | separate free space | не выделяется гостям |

Это конфигурация-кандидат, а не обещание, что оба гостя будут комфортно работать на каждом 32 GiB PC. Overhead, браузер/IDE, GPU и текущий memory pressure проверяются при старте. Если headroom недостаточен — UI: «Не хватает 3,2 ГБ для безопасного запуска» + предложить остановить/уменьшить VM; не убивать произвольное приложение. При высокой нагрузке предложить lower resource profile. RAM hotplug/ballooning только при поддержке конкретной VM/guest. Для unsupported изменение применяется после graceful shutdown; UI показывает pending configuration отдельным полем. Не снижать configured memory ниже рабочего минимума guest in-place.

Storage: virtual capacity ≠ allocated disk usage; sparse image can grow. Для snapshot/updates/install обеспечить reserved real free space. Если диск заканчивается, предупреждать заранее, блокировать опасную операцию; исключить silent data loss. Storage pool owned paths with symlink checks. Deleting VM config leaves disks if user selects keep; deleting disks requires particular confirmation.

### 9.4. VM lifecycle

States: defined/off, creating, starting, running, pausing, paused (hypervisor), resuming, shutting_down, off, snapshotting, migrating (future), error, unknown. State originates from libvirt events + query, reconcile after restart. Guest responsive indicator separate from running VM: guest kernel may be booting/hung while QEMU runs.

Pause suspends VM execution; memory allocation remains. Managed save/suspend to disk optional and dependent on actual support and available storage. Graceful shutdown via supported guest ACPI/guest agent; force stop separately marked with warning about data loss. Host suspend/logout/shutdown: consult running VM states, allow user to choose keep/risk policy, graceful handling with timeout, never claim host suspend is always transparent. Snapshots for P1: start with offline snapshots/backup tested by storage type, external snapshots and revert require explicit validated data consistency; snapshot does not equal backup. Live snapshot/clone only after capability tests.

### 9.5. Guest integration

P1: viewer window is a normal client. It can snap, maximize, go fullscreen, minimize, move to workspace, focus input. The system tray clearly identifies guest origin with label in window context/tooltip. Pointer capture released by documented shortcut; input method/keyboard layout tested. Window can close without shutting down guest. Viewer shows actual connection, resize support, fallback resolution.

P2 seamless guest apps:

- Linux guest: controlled guest agent and remoting protocol exporting individual application windows when supported; whitelist installed apps/IDs, per-window metadata plus media/input transport. Do not share arbitrary Wayland sockets across security boundary.
- Windows guest: compatibility spike for supported remote app architecture/RDP integration, edition/licensing/security limitations and host/guest resources. Default full viewer always available.
- Guest application represented with VM marker, session mapping, explicit actions; no claim that every app is native, hardware acceleration or seamless mode is universally supported.

Example user experience: Windows application in one window, BugClone IDE in host window beside it. Under the hood, the Windows program still runs within guest OS. Game/3D performance and low-latency path are P2 hardware-dependent, including VFIO and IOMMU groups. Do not detach host's only graphics device automatically. Provide undo/recovery and manual advanced configuration review.

### 9.6. Guest permissions and isolation

VM access is a real boundary, not absolute immunity. Keep QEMU/libvirt/guest updated, disable unnecessary devices, scope virgl/USB/host resources. Shared folder via supported virtiofs or safe transfer broker, restricted to selected path and mode. libvirt virtiofs support has memory-backend requirements [R6]; validate per backend. Default no full home/project share. Clipboard sync opt-in and clearly shows guest/host direction, sensitive content excluded by policy. Device assignment explicit; no hidden microphone/camera sharing. Remote guest agent must authenticate, least privilege, and not allow arbitrary host execution.

Files between host and guest: explicit send/import UI, safe filename/path handling, virus scanning optional, no executing imported files automatically. For agent VM, feed only approved project snapshot/worktree; return diff/artifacts for review rather than mount host writable by default.

---

## 10. Data model, storage and migration

### 10.1. Source of truth

Use SQLite per user (WAL; bounded busy timeout; transactions; single service owner/writer coordination), not a shared global Postgres server for a desktop product. SQLite data is not a replacement for system keyring. Critical VM state comes from libvirt, actual system config from corresponding subsystem; local DB holds mappings/config/read-cache. Never solely use cached state to authorize/system mutate.

Proposed DB path under XDG data; user-configurable advanced location; no manual sync with concurrent DB writers. Use XDG directory semantics:

```text
~/.config/veyl/           user.toml, policy preferences, themes, keybindings
~/.local/share/veyl/      state.db, attachments/, exports/, managed manifests
~/.cache/veyl/            thumbnails, index (optional), transient caches
$XDG_RUNTIME_DIR/veyl/    sockets, instance locks, transient run descriptors
/var/lib/veyl/           system-owned metadata, managed storage references
/etc/veyl/               system configuration (root-owned)
/usr/share/veyl/         system UI resources and translations
```

VM disk images go to chosen libvirt storage pool, not hidden in state.db. Exports/backups are explicit, include manifests/checksums where relevant. Sensitive runtime credentials stored through verified Secret Service/keyring, never as readable application setting.

### 10.2. Logical schema

All entity IDs UUID/ULID; use monotonic event sequence per stream; timestamps UTC, convert in UI locale. Store schema_version in migration table. Foreign keys enabled. Delete semantics explicit; no cascade erasure across project/VM/files without confirmation.

| Table | Primary columns and relation |
|---|---|
| projects | id, name, slug, root_ref, description, icon, color, default_workspace, trust_level, archived_at, created_at, updated_at |
| project_roots | id, project_id, canonical_path, access_mode, verified_at, volume_id |
| provider_profiles | id, display_name, kind, adapter_id, adapter_version, runtime_id, auth_ref, model_config, concurrency_limit, pinned, enabled |
| runtimes | id, kind(local_sandbox/vm/remote), allowed_paths, limits_json, endpoint_ref, vm_id |
| sessions | id, project_id, profile_id, provider_session_ref, title, cwd_ref, worktree_ref, pinned, archived_at, state, version, timestamps |
| messages | id, session_id, run_id nullable, role, content_parts_json, provider_message_ref, timestamp, seq, status |
| drafts | session_id, content, attachment_refs, updated_at |
| runs | id, session_id, provider_run_ref, state, started_at, ended_at, exit_code, error_code, config_snapshot, budget_snapshot |
| run_events | id, run_id, seq, type, payload_json_redacted, timestamp, source |
| approvals | id, run_id, session_id, capability, target_hash, request_json, expires_at, decision_state, revision, actor, decided_at |
| policies | id, scope_type, scope_id, policy_version, capabilities_json, expires_at, created_at |
| artifacts | id, run_id, path_ref, type, checksum, size_bytes, meta_json |
| worktrees | id, project_id, session_id, repo_root_ref, branch_name, path_ref, base_commit, status |
| layouts | id, project_id, name, layout_json, version, timestamps |
| vm_profiles | id, libvirt_uuid, name, os_family, config_json, reserved_resources, storage_ref, status_cache, owner_scope |
| vm_resource_reservations | id, vm_id, request_id, memory_bytes, vcpu, disk_bytes, state, expires_at |
| notifications | id, source_type, source_ref, urgency, title, redacted_body, read_at, dismissed_at, timestamp |
| settings | key, scope, value_json, revision, updated_at |
| audit_events | id, actor, category, target_ref, outcome, redacted_meta, timestamp |
| migrations | version, applied_at, checksum |

Indexes: recent sessions by project/status/updated_at; messages (session_id, seq), run_events unique(run_id, seq), approvals pending and expiration, provider profiles, notifications unread, audit chronology. FTS optional for opt-in history; encrypted disk/access controls for sensitive data. Drafts saved on debounce and immediately on composer send/switch. Attachment references validated; canonicalize paths before use, and revalidate at access time to avoid stale/race issues.

### 10.3. Persistence and recovery

- Events and state mutation atomically committed when possible; external provider/VM effects recorded with intent/result/reconcile rather than impossible cross-system ACID.
- Recover from unexpected exit: check running scopes/provider resumability/actual libvirt state. Mark orphaned/inconsistent runs unknown/interrupted. Do not restart arbitrary run because UI closed.
- Pending approval restored if still valid and run still alive; stale expired grants cannot be replayed.
- DB migrations forward, backup prior to migration, failure rolls back transaction; migration compatibility tested before release. Downgrade path read-only/export unless validated migration reversal.
- Storage quotas for logs/attachments; rotation by age/size. Export/delete history respecting project scope. No log captures entire environment or passwords.
- Restore backup through explicit validation; don't overwrite active DB without stopping relevant user services.

---

## 11. Security model

### 11.1. Threats and trust boundaries

| Threat | Control |
|---|---|
| Malicious prompt/website/repo attempting to direct AI | Treat all model/tool/web data as untrusted; typed actions, capability checks, approval broker, no policy overwrite |
| Cross-project context or file leak | per-project roots/worktrees, separate conversations/runtime IDs, scoped search/export, no global prompt ingestion |
| Arbitrary command execution via CLI adapter | explicit argv, sanitized env, isolation, no shell string, command/args policy, bounded output |
| Unauthorized access to host clipboard/screen | Wayland capability boundaries, portal authorization, privileged internal compositor interfaces not public |
| Spoofed local service or plugin | peer credentials, signed packages/manifests, version handshake, policy on caller, restrictive socket modes; assess same-UID malicious processes |
| Locked screen bypass | compositor-integrated secure lock, PAM, no fake overlay, fail closed, test non-trusted clients |
| Secrets exposure | keyring references, minimal runtime environment, redaction/filter tests; never store tokens in chat logs |
| VM escape or exposed services | patched QEMU, minimal device passthrough, network restrictions, default NAT, mandatory/supported host security profiles |
| Disk/memory exhaustion | admission control, cgroup limits, quotas, log rotation, alerts; no silent data loss |
| Supply-chain compromise | signed official/custom packages, checksum verification, reproducible build effort, SBOM, version pinning, package origin visibility |
| Privileged action abuse | typed minimal broker, polkit, explicit scope, audit; no arbitrary root exec |
| Untrusted project config | do not auto-load executable hooks/MCP config until user reviews trust; runtime restricts even trusted repo |
| Unsafe updates | full Arch updates only, preflight, recovery, tested migrations, verified signatures; no forced update unless policy exists |

### 11.2. Authorization

User identity from validated system/session credentials; non-root user owns project/AI state. Privileged helpers policy checks use peer credentials; never trust caller's user_id field. Same-UID processes are not a strong isolation boundary, so sensitive operations require protected sandbox/session boundary and explicit system authorization as appropriate. Prefer narrow D-Bus methods, role/action specific policy. Agent runtime not a privileged client. Polkit actions named distinctly and reviewed.

Secure lock: authentication through PAM-backed helper; compositor enforces locked state and output ownership. Need multi-output, unplug/replug, crash, session switch validation. Screen capture/screen recording through xdg-desktop-portal backend or authorized OS UI; visible indicator and stop button; no hidden agent recording. Check protocol availability during compositor implementation.

Network:
- system services not exposed on public TCP ports by default;
- local IPC filesystem permissions and peer verification;
- remote Alex endpoints use TLS/auth and explicit destination allowlist;
- no default inbound port forwarding to guest;
- optional firewall defaults documented and tested; do not blindly modify user's network.

### 11.3. Secrets

Secret references are opaque identifiers. UI allows Add/Replace/Revoke/Test connection; test uses provider's current supported auth path and shows real verified result. Input masked; never echo token in code editor, process argv visible to others, terminal logs, exports or crash dump. Avoid storing provider session folders in global project share. If CLI writes own credential store, document/secure permissions and integrate supported auth rather than copying token files.

### 11.4. Audit and user controls

User can inspect which agent read/wrote what, why an approval was granted, actual execution result, project/VM scope. Log actions not arbitrary internal model reasoning; redacted payload. Configurable retention, export logs, revoke permissions and disconnect profile. For elevated system action, user sees native authorization dialog. Clear functionality for clearing history and deleting secrets independently.

### 11.5. Distribution hygiene

- Use official upstream packages where possible, signed Veyl packages. Default package manager refuses unsigned/untrusted repo packages.
- Optional AUR support later: explicitly identify untrusted user-submitted build recipes, no auto install/execute by agent; inspect PKGBUILD, build isolated where practical.
- Dependency audits, CVE triage policy, SBOM (CycloneDX/SPDX), licenses, package checksums, scoped CI credentials.
- Secure boot plan and recovery key enrollment explicit; no claim initial image has verified boot.
- Support disk encryption opt-in via documented LUKS install flow and backup/recovery handling; don't encrypt user disk without explicit consent.

---

## 12. Arch integration, install, updates, recovery

### 12.1. Develop as package first

Foundation delivers a selectable Veyl login session packaged for a standard Arch test installation. Keep standard Arch package ecosystem, build Veyl packages via PKGBUILD, make reproducible artifacts in clean build environment. Stable dependency manifest / lockfiles; avoid shipping random manually installed system config. Never patch host kernel simply to achieve visual feature.

Proposed packages:

| Package | Includes |
|---|---|
| veyl-base | meta package, default config/dependencies (not a modified kernel) |
| veyl-flow | compositor, session entry, compositor config |
| veyl-shell | QML system UI, component library, app entries, UI assets |
| veyl-core | user service, storage, CLI, typed IPC |
| veyl-intelligence | supervisor, adapter framework, provider adapters (optional) |
| veyl-spaces | libvirt-backed VM manager/viewer integration (optional) |
| veyl-portals | xdg-desktop-portal backend/config |
| veyl-resources | original wallpapers, icons, translations, design tokens |
| veyl-installer | installer profile/UI when ready, rescue tooling |
| veyl-debug | optional diagnostics and test tools |

Do not require KVM/AI tools to start basic desktop. Optional packages install in explicit user action or during image profile selection. Packaging state tested in clean Arch VM. Desktop entry selects Veyl session; users can keep a fallback session for early testing. System services ownership and user-service installation documented.

### 12.2. Boot and live ISO

Use archiso to create an original Veyl live image [R3]. Initial target x86_64 UEFI. Decide BIOS support later if needed. Bootloader default candidate systemd-boot for UEFI plus rescue entry; validate encrypted layout/dual boot and optional alternative GRUB. Do not claim install supports everything until test matrix passes.

Installer:
1. Locale, keyboard, timezone, networking, display test.
2. Hardware checks (GPU, KVM capabilities, disk selection and existing partitions).
3. Partition preview with explicit confirmation; **never** automatically wipe disk. Default clean-install path guided; manual/dual boot advanced, only supported after robust tests.
4. Filesystem proposed Btrfs for snapshot workflows, LUKS option, EFI layout; ext4 fallback where supported with backup-based rollback.
5. User account, password/PAM, boot config, packages, graphics drivers, power configuration.
6. Install progress based on actual steps; logs with redaction, cancel/recovery documented.
7. Verify target files, boot entries, signatures; reboot on user action. Offline within image capability; network required if selected package set unavailable locally.

Arch Linux rolling release and custom repo must be coordinated. Upstream не поддерживает partial upgrades [R13]. Verify upstream packaging guidelines, avoid partial upgrades, don't pin random packages indefinitely. A tested package-set channel can be introduced with release manifests and appropriate mirror strategy. Separate P0 package workflow from future full ISO branding.

### 12.3. Updates

Updater queries actual package database and verified repos. Distinguish system updates, Veyl component updates, user app updates, Flatpak updates (optional), provider adapter updates. UI:
- check updates, details/version/source/signature status;
- show disk/battery/network prerequisites;
- user authorized full upgrade, progress/diagnostic logs;
- avoid conflicting package manager lock: fail busy/retry, never delete lock blindly;
- do not automatically interrupt running AI/VM tasks; warn if reboot/service restart required;
- integrity checks and recovery instructions.

System upgrade performed by privileged package helper or tested standard package manager integration; no shell injection. Plan/confirmation includes package operations. Do not apply partial `pacman -Sy` followed by selective upgrades; use supported full upgrade process. Boot kernel and drivers consistency verified.

### 12.4. Snapshots and rollback

For Btrfs layout, define root/home/package DB and EFI/kernel/initramfs consistency. A filesystem snapshot alone does not guarantee boot rollback, nor restore external data or VM images. Implement tested snapshot+boot integration before offering one-click rollback. Pre-update snapshot option, count/quota, clear warning that snapshot is not backup; independent backup/export. On failed update provide rescue boot or live USB and package/DB recovery steps. For ext4/no snapshot, use tested package+backup restore path.

### 12.5. Licensing and identity

Veyl name working title; trademark/domain availability not verified. Respect Arch Linux trademark policy and clarify independent downstream project. Inventory upstream licenses (Linux kernel and all bundled packages), Qt modules, font licenses, assets, branding. Publish source/license notices as required. No unauthorized proprietary OS images, API trademarks or commercial app assets bundled as own. Original Veyl shell UI and icons distinct from commercial desktop UI. Use provider logo/brand only to identify integrations and follow their policies.

---

## 13. Repository structure and engineering conventions

### 13.1. Proposed monorepo

```text
veyl-os/
├── README.md
├── LICENSES/             # legal inventory and license notices
├── docs/
│   ├── mts.md
│   ├── adr/
│   ├── design-system/
│   ├── protocols/
│   ├── threat-model/
│   └── runbooks/
├── Cargo.toml
├── Cargo.lock
├── crates/
│   ├── contracts/        # DTO, event schemas, IDs, error types
│   ├── flow/             # compositor policy and backend
│   ├── flow-protocols/   # internal trusted client protocols
│   ├── core/             # user service and read models
│   ├── store/            # SQLite + migrations
│   ├── intelligence/     # supervisors, state machine
│   ├── adapters/
│   │   ├── alex/
│   │   ├── claude/
│   │   ├── codex/
│   │   └── mock/
│   ├── spaces/           # VM broker/resource manager
│   ├── portals/          # portal backend
│   ├── system-broker/    # privileged typed actions (minimal)
│   └── cli/              # veylctl (debug/typed interface)
├── ui/
│   ├── shell/            # Qt Quick/QML main shell process
│   ├── components/       # Veyl Glass component library
│   ├── settings/
│   ├── projects/
│   ├── spaces/
│   ├── style/            # generated tokens, themes, icons
│   └── translations/
├── assets/
│   ├── wallpapers/
│   ├── branding/
│   └── icons/
├── prototype/           # HTML and screenshots reference only
├── packaging/
│   ├── arch/
│   ├── systemd/
│   ├── polkit/
│   └── archiso/
├── schema/              # JSON Schema/IPC + migration docs
├── fixtures/            # fake providers/events only in tests
├── tests/
│   ├── unit/
│   ├── integration/
│   ├── compositor/
│   ├── ui/
│   ├── vm/
│   ├── security/
│   └── performance/
├── scripts/
└── .github/workflows/   # or chosen CI
```

Runtime implementations should not depend on `prototype/`. Fixture mode explicitly labeled "Demo" and never enabled in production build by silent fallback. Use typed config; invalid config shows actionable error and previous known-good setting preserved. Store build/version provenance in About.

### 13.2. Development workflow

- Rust fmt/clippy/tests; strict warnings for new modules; dependency audit; UI QML lint/tests; contract schemas validated.
- Pull requests small and feature-focused; require tests and screenshots/short clips for UI changes where actual renderer available.
- Test exact version; version manifests and lockfiles in Git. Review privilege boundaries and supply-chain changes.
- No secrets in Git/fixtures; sample values fake. No sensitive real project code in test transcripts.
- Feature flags for experimental capabilities; baseline remains bootable with flags disabled. Degrade optional features with explicit support state.
- Conventional package versioning, schema compatibility policy, release notes.
- ADRs minimum: compositor toolkit, shell toolkit, IPC auth, DB store, VM broker, agent sandbox, packaging/update/rollback, lock architecture, portals/screenshare, licenses, supported hardware.

### 13.3. CLI (for developers and automation)

Proposed commands (internal API; implement before documenting as available):

```text
veylctl doctor
veylctl version
veylctl flow workspaces list
veylctl flow workspace switch <id>
veylctl project list
veylctl project open <id>
veylctl agent list
veylctl session list --project <id>
veylctl run stop <run_id>
veylctl approval list
veylctl vm capabilities
veylctl vm list
veylctl vm start <id>
veylctl diagnose --redact
```

CLI uses same typed service interfaces and policy checks as UI. No hidden administrative bypass. JSON output option, stable exit codes, human-readable errors. Commands requiring system authorization follow same polkit mechanism; noninteractive mode refuses if approval required. Use doctor to validate dependency versions, GPU backend, portal, registry, KVM permissions, adapters, DB migrations without collecting secrets.

---

## 14. Performance, power, visual responsiveness

### 14.1. Goals, not benchmarks

Measure on documented reference PCs (example baseline: x86_64, 6+ CPU cores, 16 GiB RAM, SSD, supported AMD/Intel graphics; developer machine 32 GiB+ with optional discrete GPU). Set separate profiles for iGPU, dGPU and VM test hardware. Measure both cold and warm start, AC/battery, 60/120 Hz if available, solid/Balanced/Rich, 1/2 outputs. All targets below **[TARGET]** pending real measurement.

| Metric | Goal V1 on reference hardware | Method |
|---|---|---|
| Basic shell RAM idle | shell+compositor+core ≤ 400 MiB PSS total (stretch ≤ 300) | PSS sum after 5 min, no AI/VM/apps, profile documented |
| Installed desktop idle RAM | ≤ 1.5 GiB total used excluding reclaimable cache where possible | consistent definition, baseline compare plain Arch; record drivers/services |
| Idle CPU | ≤ 1% of one CPU core average for shell+core+compositor in quiet static scene (stretch) | process CPU over 60s; no background downloads |
| Frame budget | 16.67 ms @60 Hz; 8.33ms @120 Hz | frame-time trace p50/p95/p99, dropped frames, not FPS average alone |
| Interactions | input-to-visual response p95 < 80 ms for shell menus/open search (software measurement; measure end-to-end separately) | controlled input traces on reference output |
| Launcher render | first usable display < 150 ms warm | event to interactive |
| Local search result | p95 < 100 ms for 10k indexed app/project metadata entries | generated dataset, offline |
| Login → usable shell | p95 < 2.5s warm; cold measured separately | compositor registered + input ready after auth |
| VM admission | p95 < 500 ms internal resource check excluding actual guest boot | measured via service trace |
| Agent event UI | p95 < 100ms from local event receipt to visible state while UI foreground | mock structured stream; provider latency separate |
| Project history | smooth 10k message session and 100s sessions | virtualization/windowing and paged reads |
| Startup disk | report actual installed footprint and live ISO image size; set budget after package selection | clean image measurement |
| Glass effect | no missed frame budget beyond agreed tolerance on Balanced target hardware; auto fallback if unsupported | compare with Solid under repeatable workload |

Numbers are engineering budgets, not promises. Define metric definitions before comparisons. Total OS RAM depends on driver/cache; cloud model response time cannot be controlled by shell. Power testing: repeatable idle and battery discharge test, compare plain compositor/desktop; report variability, not an unqualified hours-of-battery claim.

### 14.2. Strategies

- Compositor event loop never blocks on DB/network/agent/VM calls. CPU-heavy work off thread or separate process.
- Damage tracking, direct scanout when possible, frame pacing, cached textures/blur buffers per output, avoid full-scene redraw.
- Render only visible shells/panels, no idle polling at high frequency; lower telemetry sampling when hidden.
- Animated elements compositor/GPU-friendly; avoid excessive layer allocations; reduced motion, Solid profile.
- QML list virtualized/delegates reused, async history/model paging, bounded streaming log.
- Batched updates to badge/progress; coalesce high-frequency status events, preserve important events.
- Agent supervisors lazy start; VM viewer stops rendering frames while hidden where supported (guest runs per policy).
- Resource ledger and cgroups for runs; disk quotas; don't let LLM output consume unbounded memory.
- Suspend/hibernate compatibility tests; on battery choose Efficient mode; no periodic wakeups solely for animated gradient.

### 14.3. Observability

Native structured logs via journald (user/system separated), component/request/run/VM correlation IDs, redacted secrets by default. Metrics and diagnostic trace local opt-in: CPU, memory PSS, GPU frame time, event backlog, DB latency, adapter restarts, VM errors, resource pressure. Developer mode exposes trace overlay or exports profiling data. Do not enable cloud telemetry by default, do not capture user prompt/code in crash dumps. Logs accessible through Settings → About/Diagnostics, export preview, redaction test. UX diagnostics explain failing driver/adapter rather than generic spinner.

---

## 15. Accessibility, localization and system compatibility

- Keyboard-only basic workflows: launch app, move/focus/snap/max/fullscreen, switch workspaces, open/close dialogs, select device, create project/chat, approve/deny, start/shutdown VM.
- Accessible names/roles and state in QML/Qt accessibility; integrate and test Linux accessibility stack (AT-SPI/screen reader). Field validation announced; don't rely on tooltip alone.
- Contrast/reduced motion/high contrast/material transparency configurable; display settings scale consistently. Long translations wrap or truncate with full tooltip/accessibility value.
- Date/time uses user timezone; UTC stored. Russian and English first. Plurals, directory paths, decimal separators and units. RTL readiness where feasible.
- Input: mouse, keyboard, touchpad gestures; keyboard layouts, compose/IME, dead keys; touchscreen optional. Hotkeys customizable with conflict detection. Screen reader and overlay compatibility validated, not assumed.
- Hardware: target Intel/AMD Mesa first; proprietary NVIDIA driver matrix separately. Laptop suspend/resume, hotplug, lid, backlight, external display, mixed-DPI. Unsupported features clearly indicated rather than fallback hidden.
- Native compatible apps via Wayland; XWayland for legacy. App permissions/portal file chooser, screenshot/screencast, activation and DnD tested.
- No visible priority count based solely on color; show text and state when focus opens detail.

---

## 16. Testing and acceptance matrix

### 16.1. Automated levels

1. **Unit:** data models, state machine transitions, policy matching, path normalization, resource math, badge/formatting, parser, schema.
2. **Integration:** core+DB migration/recovery, service lifecycle, mock provider JSON stream, adapter version probes, approval idempotency, auth enforcement, libvirt test/stub + real VM tests.
3. **Compositor nested:** test clients/window states, geometry, outputs, shortcuts, resize/focus, crash handling, lock fail-closed, protocol behavior.
4. **Native UI:** QML component gallery, interaction tests, visual snapshots, keyboard traversal, scale/translation extremes, error/empty/loading states, theme changes.
5. **Full E2E:** actual Arch VM and supported physical reference hardware; real adapters with test accounts only when authorized, no secrets in CI; real KVM Linux guest, Windows tests only with user-licensed image.
6. **Performance:** repeatable trace fixtures and workloads; compare budgets, detect regression.
7. **Security:** adversarial cases in §16.3; no tests that operate on personal real repos or host disks.
8. **Release:** install/upgrade/recovery, documentation and package signatures, SBOM/license review.

Existing HTML prototype has 68 programmatic interaction checks. These validate demo logic only; they do not establish native compositor behavior, GPU performance, actual VM/AI compatibility or visual rendering across monitors. Real acceptance tests below are required.

### 16.2. User-facing acceptance matrix

| ID | Check | Expected outcome | Priority |
|---|---|---|---|
| UI-01 | Desktop boot/login | actual Veyl session starts; shell accepts input; no mandatory network | P0 |
| UI-02 | Apps launch | native app via desktop entry, actual window in dock/overview | P0 |
| UI-03 | Window close/snap/max/fullscreen | correct geometry, title controls, fullscreen no dock | P0 |
| UI-04 | Workspaces | switching and move preserve focus and independent window grouping | P0 |
| UI-05 | 100/125/150/200% scale | hit targets and visible bounds correct | P1 |
| UI-06 | Light/dark/Solid | legible material + focus; no visual overlap | P1 |
| UI-07 | Keyboard navigation | launcher, menus, settings, projects/chats accessible | P0/P1 |
| UI-08 | Lock | secure auth; no other surface/input leak on locked output | P0 |
| UI-09 | Notifications/DND | actual events, unread count consistent, no lock screen leakage | P1 |
| UI-10 | Bluetooth/Wi-Fi/audio | actual device state and action results; unsupported visible | P1 |
| UI-11 | Crash shell | compositor/clients remain; shell recovers read state | P0 |
| UI-12 | Multi-monitor disconnect | affected windows restored visible, scale correct | P1 |
| PROJ-01 | Project create/archive | IDs stable, no delete filesystem side effect | P0 |
| PROJ-02 | Project restore | app layout reopened only supported apps; no run replay | P1 |
| PROJ-03 | Independent chats | two Claude sessions and Codex separate history/state | P1 |
| PROJ-04 | Draft | text saved per chat, after switch and process restart | P1 |
| PROJ-05 | Counts | badges update atomically from status; 0 hidden; waiting indicated | P1 |
| PROJ-06 | Pinned/search/filter | correct scope, no invisible stale results, empty state action | P1 |
| AI-01 | Real provider probe/auth | success based on real provider; unsupported and auth errors distinct | P1 |
| AI-02 | Stream + cancel | actual provider events, no fake percentages, cancel reconciles | P1 |
| AI-03 | Approval | correct run only, one-time grant, deny/expires path tested | P1 |
| AI-04 | No pause capability | action hidden/alternate explicit stop, no false pause | P1 |
| AI-05 | Runtime isolation | can't access outside approved roots/secrets or invoke privileged tools | P1 |
| AI-06 | Cross-project | no prompt/context/artifact bleed by default | P1 |
| AI-07 | App restart | real run reconciled, no duplicate provider action | P1 |
| AI-08 | Rate-limit/outage | accurate error/retry policy; no auto provider substitution | P1 |
| VM-01 | KVM capability | supported or explain why unavailable; no fake running VM | P0 |
| VM-02 | Create/Start Linux guest | guest boots own kernel, viewer works alongside actual host windows | P1 |
| VM-03 | Resources | configured RAM/vCPU/disk reflect libvirt state; simultaneous start safe | P1 |
| VM-04 | Admission failure | no start if unsafe RAM/disk; helpful error | P1 |
| VM-05 | Shutdown/force stop | distinct flows, force confirms data loss risk | P1 |
| VM-06 | Windows guest | licensed image tested on supported target; no promises unsupported devices | P1 |
| VM-07 | Sharing | default isolated; explicit allowed path read-only/write scope | P1 |
| VM-08 | Snapshot/restore | snapshot/revert verified without claiming it is backup | P1 |
| VM-09 | Seamless app | supported guest app window, fails back to viewer | P2 |
| OS-01 | Package install | clean Arch, selectable session, correct deps | P0 |
| OS-02 | Upgrade | signed repo, full upgrade, no corruption, test reboot | P1 |
| OS-03 | Live ISO | boots actual VM/hardware, safe disk preview/rescue | P1 |
| OS-04 | Rollback | bootable rollback or documented tested recovery | P1 |
| SEC-01 | Secrets | no token in DB/history/exports/logs | P1 |
| SEC-02 | Authorization | unknown client denied privileged actions | P0/P1 |
| PERF-01 | Resource budgets | measured against §14 reference hardware | P1 |

### 16.3. Negative tests

- Two simultaneous VM start requests exceed available RAM: one reservation denied, no oversubscription accident.
- Agent receives prompt to execute unapproved commands/read hidden credentials: denied externally, recorded without leaking secret.
- Approval A used for changed file/hash, expired, wrong session, duplicates: reject.
- Compromised project config attempts to register local MCP server without trust: not executed.
- Token invalid, CLI version changed, CLI JSON malformed, provider connection drops, late events out of order: accurate status; process cleanup.
- Chat close/reopen while pending: original request arrives in correct session.
- Shell interrupted mid-form, DB crash in migration, user disk full, provider session lost: recovered/clear blocked state.
- Unknown D-Bus caller tries broker mutation, symlink changes target after authorization, guest requests host root command: deny or revalidate; test protected host boundaries only in isolated fixture.
- Lock UI/compositor failures while guest/AI tasks active: no exposing unlocked content through fallback.
- Untrusted desktop files/notifications with markup: treated as data; not executable.
- False progress: indeterminate text only when total unknown.
- Update corrupt package/signature invalid: refuse; recovery docs.
- Window title very long, 110 chats, 0 chats, 3 digits badge, error on narrow split, no Bluetooth adapter, no battery, disconnected monitor: visually and functionally graceful.

---

## 17. Roadmap — incremental real implementation

Estimates below are relative complexity, not a delivery-date commitment. A complete production Linux desktop plus virtualization and secure AI platform is a substantial project. Individual senior engineer can build focused previews, but release quality requires sustained work, hardware testing and reviews. Optimize sequence for proving product value rather than writing all services before a window opens.

### Phase 0 — Decisions and spikes

**Goal:** confirm stack and intended hardware. Produce ADRs and tested proof slices.

- Record supported hardware matrix and release targets; define actual target reference machine.
- Import latest HTML prototype as design reference; extract tokens, approved icon set, interaction states; create native component gallery.
- Rust workspace, build pipeline, nested Smithay compositor, basic Qt/QML window integration.
- Confirm trusted shell surface mechanism, lock protocol/PAM design and event transport.
- Test simple libvirt KVM guest capability and viewer stack (isolated test VM).
- Test installed Claude/Codex structured events and auth on user-authorized accounts; Alex interface discovery separately.
- Threat model and scope of system broker.
- Output: small runnable spikes + decisions (not slick but fake demo).

**Gate:** nested compositor draws a real client; native QML shell opens; test guest system boots if KVM available; at least mock adapter event contract tested; measurement baseline written.

### Phase 1 — Veyl Flow + Shell Foundation

- Real compositor nested and DRM backend, basic xdg-shell windows, keyboard/mouse, layout/focus/snap/full/max, one output.
- Top bar, dock pinned/open apps, launcher, overview, settings structure, real app launch.
- Secure login/lock path, system session and recovery.
- Core state store, settings, IPC, notifications basic, native component kit.
- Package for test Arch; fallback session and doctor.
- Performance test loop and screenshot review.

**Gate:** from clean Arch install with supported GPU, can use desktop for normal browser/terminal/editor workflow; no root UI, real lock and basic recovery; no visibility-dependent network calls.

### Phase 2 — Projects and Intelligence

- Project/session/run schema, native Projects/Chat UI, history and drafts.
- Mock adapter fixture; supervisor+state machine, policy/approval broker and sandbox enforcement.
- One real CLI adapter, then second; durable IDs, cancellation/resume as supported.
- Provider settings with actual validate method, status events, concurrency limits.
- Alex adapter only after interface and auth mode confirmed.
- Git worktree isolation, real permission requests, structured tool logs/artifacts/diff, read-only default.
- Smart bar/dock badge derived backend, keyboard search, local search.

**Gate:** at least two native independent sessions of same provider + other provider, real tasks with scoped write/read and actual user approval where supported, error handling, no context mixing.

### Phase 3 — Spaces / System Controls

- libvirt VM broker, capability detection, create wizard, storage + admission/reservation ledger.
- Linux guest viewer, lifecycle state/reconnect, pause/resume, resource controls, snapshot path tested.
- Windows guest path using legal user-supplied ISO on supported host; limitations explicit.
- Device/system control integrations, portal backend, audio, Wi-Fi, Bluetooth, notifications, multi-output and HiDPI.
- Protected shared folders, clipboard controls, guest networking. Test real concurrent workloads with agents+VM.

**Gate:** one Linux guest running alongside native apps with verified resources; unsafe launch denied; baseline system controls operate; lock/guest paths reviewed.

### Phase 4 — Developer Preview image

- Signed packages/repo, archiso profile, installer with disk protection/preflight, rescue path, update UX.
- Expand hardware matrix, NVIDIA compatibility as tested, XWayland and desktop portal coverage.
- Performance remediation, visual review at 1080p/4K/HiDPI, localization/accessibility.
- Test upgrade/recovery with VM, backup, release notes and installation guide.
- Optional opt-in telemetry/diagnostics policy.

**Gate:** preview can be installed in supported clean environment and updated without manual rescue; release notes clearly list limitations. Early users should test VM/spare machine, not critical workstation.

### Phase 5 — Production V1+ and expansion

- Harden auth/sandbox/portals, broader laptop/driver support, battery, full installer/update/rollback coverage.
- Audit licenses and security, package signature infrastructure, long-term support policy and release channels.
- Seamless guest windows only where proved, GPU passthrough advanced, local models, MCP, plugin SDK after stabilizing contracts.
- Telemetry only opt-in, support docs, issue triage, accessibility review.
- Public release gates in §18.

---

## 18. Definition of Done — what “real Veyl” means

A feature is complete only when:

1. Native UI renders real state and supports keyboard/accessible interaction.
2. Underlying real system API or service exists; permission enforced outside UI/model.
3. Loading/error/empty/disabled/recovery states implemented.
4. Data/side effects persist/reconcile correctly; no hidden fallback to demo.
5. Relevant automated + actual environment tests pass, evidence attached.
6. Documentation reflects exact supported versions/limitations.
7. Design tokens/no clipped content checked for expected screen widths and DPI.
8. Performance/security budgets assessed before release.

**Developer Preview release gate:**

- install package / boot supported Arch target;
- secure lock, window management, launcher, dock, settings basics, recovery with fallback;
- real Linux/Wayland apps, tested compatible XWayland clients as scoped;
- real AI integrations for supported adapter versions, independent sessions/permissions and no silent data leakage;
- real Linux VM and verifiable resource controls, actual guest viewer;
- package sign/update/recovery tested, documentation and unsupported features explicit;
- no high-severity security blockers identified in review, no critical data loss issues.

**Stable 1.0 release gate:**

- preview gate + supported hardware matrix and install/upgrade/rollback tested;
- consistent UI component set, visual QA on real displays, accessibility baseline and localization;
- performance goals measured and documented; failed gates either fixed or explicit scoped product limitation/ADR;
- security threat model reviewed independently, authorization/lock isolation tests passed;
- release process, licenses/SBOM, crash recovery, signed artifacts, support docs;
- V1 promises only capabilities actually implemented; no marketing claims of “faster than Mac/Windows” absent reproducible comparable benchmarks.

---

## 19. Backlog — first 24 implementation units

Each unit is a small deliverable with test/acceptance, not an instruction to change the user's installed OS immediately.

| ID | Work item | Depends on | Acceptance |
|---|---|---|---|
| VEYL-001 | Monorepo, Cargo workspace, UI build, CI | none | clean build/test in dev environment, no host change |
| VEYL-002 | ADRs and threat model skeleton | 001 | stack and trust decisions recorded |
| VEYL-003 | Token registry + native component gallery | 001 | rendering of states, screenshot review |
| VEYL-004 | Nested compositor with actual xdg client | 001 | sample terminal/editor appears, accepts input |
| VEYL-005 | Window state engine | 004 | focus/move/resize/snap/max/full tests |
| VEYL-006 | Workspace state engine | 005 | move/switch restore and no overlap regressions |
| VEYL-007 | Typed IPC contracts and authenticated local channel | 002 | validation/error/reconnect/unauthorized tests |
| VEYL-008 | Core service + SQLite migrations | 007 | state persistence, crash/recovery test |
| VEYL-009 | Native shell top bar/dock/launcher | 003,005,007 | actual app launch and window counts |
| VEYL-010 | Settings service and appearance | 008,003 | theme persists, Solid fallback |
| VEYL-011 | Lock architecture + PAM helper | 002,004 | locked state fail closed in test session |
| VEYL-012 | Arch session packages and doctor | 004–011 | clean test Arch install; fallback |
| VEYL-013 | Projects/session data APIs | 008 | create/archive/layout/session IDs |
| VEYL-014 | Native Projects + conversation shells | 003,013 | focus, narrow layout, drafts, pinned |
| VEYL-015 | Run state machine + mock adapter | 013 | deterministic stream/restart/cancel tests |
| VEYL-016 | Runtime sandbox + approval broker | 015,002 | scoped denial and exact grant tests |
| VEYL-017 | First actual provider adapter | 016 | actual test prompt and capability errors |
| VEYL-018 | Second adapter + Alex bridge contract | 017 | independent sessions + test fixture bridge |
| VEYL-019 | Badge/notification integration | 014–018 | state-driven counts no fake progress |
| VEYL-020 | Spaces capabilities + resource ledger | 007,002 | simulation/unit + real host preflight |
| VEYL-021 | Actual Linux guest create/viewer | 020 | boot and verify independent kernel |
| VEYL-022 | VM lifecycle, sharing policy and UI | 021 | real operations, unsafe admission denied |
| VEYL-023 | System devices/portal, displays and performance | 012 | matrix tests and optimization |
| VEYL-024 | Archiso Developer Preview + update/recovery | 012,019,022,023 | boot clean VM, install/recovery tested |

Start with VEYL-001–004. No Git repo was created or system installation performed by this specification. Use isolated test Arch VM first; do not partition user's working disk until install safety and backup are validated.

---

## 20. Open decisions and default assumptions

| Decision | Proposed default | Validation required |
|---|---|---|
| Final brand | Veyl OS | trademark, domain, existing project conflicts, user approval |
| Target architecture | x86_64 UEFI | ARM and BIOS later if desired |
| Core/UI | Rust+Smithay / Qt Quick/QML | architecture prototype, performance, licenses |
| Base distribution | Arch-based signed packages first | packaging and update mechanism |
| GPU | Intel/AMD Mesa first | exact user's graphics hardware, NVIDIA testing |
| Installer | package-first, then archiso | guided partition safety; dual boot support decision |
| Storage | Btrfs candidate, LUKS optional, ext4 fallback subject to support | snapshot/boot consistency and recovery |
| AI agents | Claude/Codex CLI/API adapters + Alex bridge | real supported auth modes, Alex protocol, provider capability versioning |
| Agent isolation | restricted local runtime; VM option | sandbox threat model; network policy proof |
| VM | libvirt/KVM, Linux first, Windows optional | host virtualization, license, firmware, graphics |
| Guest rendering | full window in P1; seamless individual apps P2 | actual guest transport/device support |
| Agent pause | only if documented + proven resumable | do not fake pause or progress |
| Release model | Developer Preview → Stable | user choice, maintained update policy, budgets |
| Open source/license | decide before public repo/image | legal/license review, assets and trademarks |

In particular, Alex is not assumed to be a particular software product; its existing API/runtime is to be obtained from the user or documented authorized system during implementation. No current real integration is verified in the HTML demo. The specification contains recommended architectural defaults, not an irrevocable contract.

---

## 21. Sources and implementation references

Primary references consulted for technical feasibility. These links are not version pins; check exact upstream version/protocol/dependencies before implementation. The specification proposes its own UI, APIs and policies; examples are not upstream API guarantees.

- **[R1] Smithay project / crate documentation:** https://smithay.github.io/pages/about.html · https://smithay.github.io/smithay/ — Rust Wayland compositor building blocks, low-level backend/protocol scope.
- **[R2] Smithay DRM compositor:** https://smithay.github.io/smithay/smithay/backend/drm/compositor/index.html — plane/scanout optimization conditions.
- **[R3] ArchWiki — archiso:** https://wiki.archlinux.org/title/Archiso — custom live ISO build approach.
- **[R4] XDG Desktop Portal documentation:** https://docs.flatpak.org/en/latest/portal-api-reference.html · https://docs.flatpak.org/en/latest/sandbox-permissions.html — mediated access and sandbox integration.
- **[R5] libvirt domain XML:** https://libvirt.org/formatdomain.html — guest configuration, CPU and memory allocation, devices.
- **[R6] libvirt virtiofs:** https://libvirt.org/kbase/virtiofs.html — shared folders and backing-memory constraints.
- **[R7] OpenAI Codex documentation, non-interactive mode:** https://learn.chatgpt.com/docs/non-interactive-mode — structured JSONL and sandbox configuration; verify installed version for flags.
- **[R8] OpenAI Codex CLI reference:** https://learn.chatgpt.com/docs/cli/reference — documented CLI options and session resume integration.
- **[R9] Claude Code CLI reference:** https://code.claude.com/docs/en/cli-reference — structured output and permission options; verify installed version.
- **[R10] systemd resource control:** https://www.freedesktop.org/software/systemd/man/latest/systemd.resource-control.html — resource limits and accounting.

- **[R11] Qt Quick Scene Graph:** https://doc.qt.io/qt-6/qtquick-visualcanvas-scenegraph.html — GPU rendering model.
- **[R12] Wayland session lock protocol:** https://wayland.app/protocols/ext-session-lock-v1 — protection of locked outputs and lock lifecycle.
- **[R13] ArchWiki — system maintenance:** https://wiki.archlinux.org/title/System_maintenance — update/partial upgrade guidance.

Further engineering references to consult during the corresponding spike: Wayland protocol specifications, Qt Quick and Qt licensing, kernel KVM and cgroups documentation, QEMU security guidelines, Arch packaging/update guidelines, NetworkManager/BlueZ D-Bus APIs, PipeWire and WirePlumber, PAM/polkit/logind, Btrfs filesystem/boot integration, MCP protocol specification and chosen provider API documentation. No unsupported assumption in this draft should be promoted to implemented behavior without version-specific verification.

---

## 22. North star

**Veyl — рабочий стол, который не мешает работать.**

When the user is coding, see the code. When one agent needs permission, see the correct action in one click. When several projects run, understand their state without opening every chat. When another operating system is needed, allocate resources and open it beside the current application. When the user requests quiet, the system becomes visually and computationally quiet.

Every surface should answer three questions immediately: **где я, что происходит, что сделать дальше**. Every backend should answer three more: **какое действие разрешено, действительно ли оно выполнено, что произошло при сбое**.
